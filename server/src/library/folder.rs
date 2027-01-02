//! A directory of photos on the Shady 16 host. Read-only.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

use super::{AssetInfo, AssetPage, Blob};
use crate::error::{AppError, AppResult};

/// Extensions Shady 16 can decode, lower case.
const SUPPORTED: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "tif", "tiff", // Camera RAW, decoded by `rawler`.
    "3fr", "ari", "arw", "cr2", "cr3", "crw", "dcr", "dng", "erf", "fff", "iiq", "kdc", "mef",
    "mos", "mrw", "nef", "nrw", "orf", "pef", "raf", "raw", "rw2", "rwl", "srw", "x3f",
];
/// How long a directory scan is reused before rescanning.
const SCAN_TTL: Duration = Duration::from_secs(30);

pub struct FolderLibrary {
    pub id: String,
    pub name: String,
    root: PathBuf,
    scan: Mutex<Option<(Instant, Arc<Vec<String>>)>>,
}

impl FolderLibrary {
    pub fn new(id: String, name: String, root: PathBuf) -> Self {
        Self {
            id,
            name,
            root,
            scan: Mutex::new(None),
        }
    }

    pub async fn list(&self, cursor: Option<&str>, limit: usize) -> AppResult<AssetPage> {
        let files = self.files().await?;
        let offset = match cursor {
            None => 0,
            Some(c) => c
                .parse::<usize>()
                .map_err(|_| AppError::BadRequest("invalid cursor".into()))?,
        };
        let end = (offset + limit).min(files.len());
        let assets = files
            .get(offset..end)
            .unwrap_or_default()
            .iter()
            .map(|rel| AssetInfo {
                id: encode_id(rel),
                name: rel.clone(),
                date: None,
            })
            .collect();
        Ok(AssetPage {
            assets,
            next_cursor: (end < files.len()).then(|| end.to_string()),
        })
    }

    pub async fn original(&self, asset: &str) -> AppResult<(Blob, String)> {
        let path = self.resolve(asset)?;
        let bytes = tokio::fs::read(&path)
            .await
            .map_err(|e| not_found_or(e, asset))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "photo".into());
        let content_type = content_type_for(&path);
        Ok((
            Blob {
                bytes,
                content_type,
            },
            name,
        ))
    }

    pub async fn version(&self, asset: &str) -> AppResult<String> {
        let path = self.resolve(asset)?;
        let meta = tokio::fs::metadata(&path)
            .await
            .map_err(|e| not_found_or(e, asset))?;
        if !meta.is_file() {
            return Err(AppError::NotFound(format!("asset {asset}")));
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        Ok(format!("{asset}:{}:{modified}", meta.len()))
    }

    /// Sorted relative paths of every supported file, cached for `SCAN_TTL`.
    async fn files(&self) -> AppResult<Arc<Vec<String>>> {
        // Clone out of the lock so no guard is held across an await.
        let cached = self.scan.lock().unwrap().clone();
        if let Some((at, files)) = cached {
            if at.elapsed() < SCAN_TTL {
                return Ok(files);
            }
        }
        let root = self.root.clone();
        let files = tokio::task::spawn_blocking(move || scan(&root))
            .await
            .map_err(|e| AppError::Internal(e.into()))?
            .map_err(|e| {
                AppError::Upstream(format!("cannot read folder {}: {e}", self.root.display()))
            })?;
        let files = Arc::new(files);
        *self.scan.lock().unwrap() = Some((Instant::now(), files.clone()));
        Ok(files)
    }

    /// Maps an asset id back to a file inside the root, refusing anything that escapes it.
    fn resolve(&self, asset: &str) -> AppResult<PathBuf> {
        let not_found = || AppError::NotFound(format!("asset {asset}"));
        let path = self.root.join(relative_path(asset)?);
        // Symlinks must not lead outside the library.
        let root = self.root.canonicalize().map_err(|e| self.unavailable(&e))?;
        let real = path.canonicalize().map_err(|e| match e.kind() {
            ErrorKind::NotFound
            | ErrorKind::NotADirectory
            | ErrorKind::InvalidInput
            | ErrorKind::InvalidFilename => not_found(),
            _ => self.unavailable(&e),
        })?;
        if !real.starts_with(&root) {
            return Err(not_found());
        }
        Ok(path)
    }

    /// Not the same as a missing photo: the folder may be back in a moment.
    fn unavailable(&self, e: &std::io::Error) -> AppError {
        tracing::error!("cannot read folder {}: {e}", self.root.display());
        AppError::Upstream(format!("cannot read the photos of {}", self.name))
    }
}

/// The path inside the library that an asset id stands for. Refuses ids that the list of photos can't
/// contain, without looking at the disk.
pub fn relative_path(asset: &str) -> AppResult<String> {
    let not_found = || AppError::NotFound(format!("asset {asset}"));
    let rel = URL_SAFE_NO_PAD
        .decode(asset)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .ok_or_else(not_found)?;
    let rel_path = Path::new(&rel);
    // Also refuses other spellings of a listed path, such as `a//b.jpg`: every photo has one
    // id, so it can only have one edit file.
    let parts: Option<Vec<&str>> = rel_path
        .components()
        .map(|c| match c {
            Component::Normal(part) => part.to_str().filter(|name| !is_hidden(name)),
            _ => None,
        })
        .collect();
    if parts.is_none_or(|p| p.join("/") != rel) || !is_supported(rel_path) {
        return Err(not_found());
    }
    Ok(rel)
}

fn scan(root: &Path) -> std::io::Result<Vec<String>> {
    let mut files = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        let entries = match std::fs::read_dir(root.join(&rel_dir)) {
            Ok(entries) => entries,
            // The root itself must be readable; unreadable subfolders are skipped.
            Err(e) if rel_dir.as_os_str().is_empty() => return Err(e),
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if is_hidden(name) {
                continue;
            }
            // file_type does not follow symlinks, so symlinked directories cannot loop.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let rel = rel_dir.join(name);
            if kind.is_dir() {
                stack.push(rel);
            } else if is_supported(&rel) {
                if let Some(s) = rel.to_str() {
                    files.push(s.replace('\\', "/"));
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Hidden files, and everything in hidden folders, aren't part of the library.
fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SUPPORTED.contains(&e.to_ascii_lowercase().as_str()))
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("tif" | "tiff") => "image/tiff",
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "application/octet-stream",
    }
}

fn encode_id(rel: &str) -> String {
    URL_SAFE_NO_PAD.encode(rel.as_bytes())
}

fn not_found_or(e: std::io::Error, asset: &str) -> AppError {
    if e.kind() == std::io::ErrorKind::NotFound {
        AppError::NotFound(format!("asset {asset}"))
    } else {
        AppError::Internal(e.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library_with(files: &[&str]) -> (tempfile::TempDir, FolderLibrary) {
        let dir = tempfile::tempdir().unwrap();
        for f in files {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let lib = FolderLibrary::new("t".into(), "T".into(), dir.path().to_path_buf());
        (dir, lib)
    }

    #[tokio::test]
    async fn lists_supported_files_recursively_and_sorted() {
        let (_dir, lib) =
            library_with(&["b.JPG", "a/c.png", "notes.txt", ".hidden/d.jpg", "e.webp"]);
        let page = lib.list(None, 10).await.unwrap();
        let names: Vec<_> = page.assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["a/c.png", "b.JPG", "e.webp"]);
        assert!(page.next_cursor.is_none());
    }

    #[tokio::test]
    async fn paginates() {
        let (_dir, lib) = library_with(&["1.jpg", "2.jpg", "3.jpg"]);
        let first = lib.list(None, 2).await.unwrap();
        assert_eq!(first.assets.len(), 2);
        let second = lib.list(first.next_cursor.as_deref(), 2).await.unwrap();
        assert_eq!(second.assets.len(), 1);
        assert!(second.next_cursor.is_none());
    }

    #[tokio::test]
    async fn reads_an_original_by_id() {
        let (_dir, lib) = library_with(&["sub/x.jpg"]);
        let id = lib.list(None, 1).await.unwrap().assets[0].id.clone();
        let (blob, name) = lib.original(&id).await.unwrap();
        assert_eq!(blob.bytes, b"x");
        assert_eq!(name, "x.jpg");
    }

    #[test]
    fn refuses_paths_outside_the_root() {
        let (_dir, lib) = library_with(&["x.jpg"]);
        for evil in ["../etc/passwd.jpg", "/etc/x.jpg", "a/../../x.jpg"] {
            assert!(lib.resolve(&encode_id(evil)).is_err(), "{evil}");
        }
        for other_spelling in ["./x.jpg", "x.jpg/", "x.jpg/."] {
            assert!(
                lib.resolve(&encode_id(other_spelling)).is_err(),
                "{other_spelling}"
            );
        }
        assert!(lib.resolve(&encode_id("")).is_err());
        assert!(lib.resolve("not base64 !").is_err());
        assert!(lib.resolve(&encode_id("x.jpg")).is_ok());
    }

    #[test]
    fn refuses_hidden_files_and_folders() {
        let hidden = [".x.jpg", ".a/x.jpg", "a/.x.jpg", "a/.b/c/x.jpg"];
        let (_dir, lib) = library_with(&hidden);
        for rel in hidden {
            let result = lib.resolve(&encode_id(rel));
            assert!(matches!(result, Err(AppError::NotFound(_))), "{rel}");
        }
    }

    #[tokio::test]
    async fn tells_a_missing_photo_from_an_unavailable_folder() {
        let (dir, lib) = library_with(&["x.jpg", "folder.jpg/y.jpg"]);
        assert!(lib.version(&encode_id("x.jpg")).await.is_ok());
        for missing in ["z.jpg", "x.jpg/z.jpg", "folder.jpg"] {
            let result = lib.version(&encode_id(missing)).await;
            assert!(matches!(result, Err(AppError::NotFound(_))), "{missing}");
        }
        drop(dir);
        let result = lib.version(&encode_id("x.jpg")).await;
        assert!(matches!(result, Err(AppError::Upstream(_))));
    }
}
