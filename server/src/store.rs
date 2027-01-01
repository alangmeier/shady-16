//! Edit sidecars: one small JSON file per edited photo, in Shady 16's data directory.
//!
//! Layout: `<data_dir>/edits/<library-id>/<sha256(asset-id)>.json`. Hashing keeps file names
//! short and filesystem-safe for any asset id; the id itself is stored inside the file.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::recipe_dto::RecipeDto;

pub const FORMAT: &str = "shady-edit";
pub const VERSION: u32 = 1;

/// The on-disk sidecar. See docs/edit-format.md.
#[derive(Debug, Serialize, Deserialize)]
pub struct EditFile {
    pub format: String,
    pub version: u32,
    pub library: String,
    pub asset: String,
    /// Original file name, for humans reading the sidecar.
    pub name: String,
    /// Unix seconds.
    pub updated_at: u64,
    pub recipe: RecipeDto,
}

/// The part of an [`EditFile`] that says whether this version can read the rest.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

impl EditFile {
    /// Names what this edit looks like: the same recipe gives the same version. The server's own
    /// version is part of it, because a new release may render differently. Not stored.
    pub fn edit_version(&self) -> String {
        let recipe = serde_json::to_string(&self.recipe.sanitized()).expect("a recipe is JSON");
        let mut hash = hex_sha256(&format!("{} {recipe}", env!("CARGO_PKG_VERSION")));
        hash.truncate(16);
        hash
    }
}

pub struct EditStore {
    root: PathBuf,
}

impl EditStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join("edits"),
        }
    }

    pub async fn get(&self, library: &str, asset: &str) -> AppResult<Option<EditFile>> {
        let path = self.path(library, asset);
        let text = match tokio::fs::read_to_string(&path).await {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                let problem = "The saved edit of this photo can't be read.";
                let detail = format!("{}: {e}", path.display());
                return Err(AppError::storage(problem, detail));
            }
        };
        let corrupt = |e| {
            let problem = "The saved edit of this photo is damaged and can't be read.";
            AppError::storage(problem, format!("{}: {e}", path.display()))
        };
        // First, because a newer version may have changed the rest.
        let header: Header = serde_json::from_str(&text).map_err(corrupt)?;
        if header.format != FORMAT || header.version > VERSION {
            return Err(AppError::NewerEdit(format!(
                "{} has format {} v{}; this Shady 16 reads {FORMAT} up to v{VERSION}",
                path.display(),
                header.format,
                header.version
            )));
        }
        Ok(Some(serde_json::from_str(&text).map_err(corrupt)?))
    }

    /// Saves atomically (write to a temp file, then rename), so a crash never leaves half a file.
    pub async fn put(
        &self,
        library: &str,
        asset: &str,
        name: &str,
        recipe: &RecipeDto,
    ) -> AppResult<EditFile> {
        let file = EditFile {
            format: FORMAT.into(),
            version: VERSION,
            library: library.into(),
            asset: asset.into(),
            name: name.into(),
            updated_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            recipe: recipe.sanitized(),
        };
        let path = self.path(library, asset);
        let dir = path.parent().expect("edit path has a parent");
        let failed = |e| cannot_write(&path, &e);
        tokio::fs::create_dir_all(dir).await.map_err(failed)?;
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_vec_pretty(&file).map_err(anyhow::Error::from)?;
        tokio::fs::write(&tmp, json).await.map_err(failed)?;
        tokio::fs::rename(&tmp, &path).await.map_err(failed)?;
        Ok(file)
    }

    pub async fn delete(&self, library: &str, asset: &str) -> AppResult<()> {
        let path = self.path(library, asset);
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(cannot_write(&path, &e)),
        }
    }

    fn path(&self, library: &str, asset: &str) -> PathBuf {
        self.root
            .join(library)
            .join(format!("{}.json", hex_sha256(asset)))
    }
}

fn cannot_write(path: &Path, e: &std::io::Error) -> AppError {
    let problem = match e.kind() {
        ErrorKind::StorageFull => "The server's disk is full.",
        _ => "The server can't write to its data directory.",
    };
    AppError::storage(problem, format!("{}: {e}", path.display()))
}

pub fn hex_sha256(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saves_loads_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let store = EditStore::new(dir.path());
        assert!(store.get("lib", "a/b.jpg").await.unwrap().is_none());

        let mut recipe = RecipeDto::default();
        recipe.light.exposure = 9.0;
        store.put("lib", "a/b.jpg", "b.jpg", &recipe).await.unwrap();

        let loaded = store.get("lib", "a/b.jpg").await.unwrap().unwrap();
        assert_eq!(loaded.asset, "a/b.jpg");
        assert_eq!(loaded.recipe.light.exposure, 5.0, "stored sanitized");

        store.delete("lib", "a/b.jpg").await.unwrap();
        assert!(store.get("lib", "a/b.jpg").await.unwrap().is_none());
        store.delete("lib", "a/b.jpg").await.unwrap();
    }

    #[tokio::test]
    async fn refuses_files_from_a_newer_format() {
        let dir = tempfile::tempdir().unwrap();
        let store = EditStore::new(dir.path());
        store
            .put("lib", "x", "x.jpg", &RecipeDto::default())
            .await
            .unwrap();
        let path = store.path("lib", "x");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\"version\": 1", "\"version\": 99");
        std::fs::write(&path, text).unwrap();
        let result = store.get("lib", "x").await;
        assert!(matches!(result, Err(AppError::NewerEdit(_))));
    }
}
