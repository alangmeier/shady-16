//! Thumbnails on disk, in `<data_dir>/thumbnails/<library-id>/`:
//! - originals: `<sha256(version)>.jpg`
//! - edited photos: `<sha256(asset-id)>.edited`, the version's hash followed by the JPEG. A photo
//!   has only one, so a new edit replaces the thumbnail of the one before.
//!
//! A cache, so every file may be deleted at any time. Its size is limited; the thumbnails that
//! were not looked at for the longest time go first. The modification time says when that was.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use tokio::sync::Mutex;

use crate::store::hex_sha256;

pub struct ThumbCache {
    dir: PathBuf,
    /// 0 turns the cache off.
    max_bytes: u64,
    /// Total size of the files, once they have been counted.
    size: Mutex<Option<u64>>,
    writes: AtomicU64,
}

/// Where a thumbnail is, and what its file must start with to be the one asked for.
pub struct ThumbKey {
    library: String,
    file: String,
    stamp: String,
}

impl ThumbKey {
    pub fn original(library: &str, version: &str) -> Self {
        Self {
            library: library.into(),
            file: format!("{}.jpg", hex_sha256(version)),
            stamp: String::new(),
        }
    }

    /// `version` must change with the photo and with its edit.
    pub fn edited(library: &str, asset: &str, version: &str) -> Self {
        Self {
            library: library.into(),
            file: edited_file(asset),
            stamp: hex_sha256(version),
        }
    }
}

fn edited_file(asset: &str) -> String {
    format!("{}.edited", hex_sha256(asset))
}

impl ThumbCache {
    pub fn new(data_dir: &Path, max_megabytes: u32) -> Self {
        Self {
            dir: data_dir.join("thumbnails"),
            max_bytes: u64::from(max_megabytes) * 1024 * 1024,
            size: Mutex::new(None),
            writes: AtomicU64::new(0),
        }
    }

    pub async fn get(&self, key: &ThumbKey) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut bytes = tokio::fs::read(&path).await.ok()?;
        if !bytes.starts_with(key.stamp.as_bytes()) {
            return None;
        }
        bytes.drain(..key.stamp.len());
        // Mark it as used. On failure it only gets removed earlier than it should.
        let _ = tokio::task::spawn_blocking(move || {
            std::fs::File::options()
                .write(true)
                .open(path)?
                .set_modified(SystemTime::now())
        })
        .await;
        Some(bytes)
    }

    /// Best effort: a failed write only costs a re-render next time.
    pub async fn put(&self, key: &ThumbKey, bytes: &[u8]) {
        if self.max_bytes == 0 {
            return;
        }
        let bytes = [key.stamp.as_bytes(), bytes].concat();
        if let Err(e) = self.write(&self.path(key), &bytes).await {
            tracing::warn!("cannot save a thumbnail: {e}");
            return;
        }
        let mut size = self.size.lock().await;
        // Too high when this replaced a file. That only makes the next count come earlier.
        *size = size.map(|s| s + bytes.len() as u64);
        if size.is_none_or(|s| s > self.max_bytes) {
            *size = self.remove_oldest().await;
        }
    }

    /// Removes the edited thumbnail of a photo, if there is one.
    pub async fn remove_edited(&self, library: &str, asset: &str) {
        let path = self.dir.join(library).join(edited_file(asset));
        if let Err(e) = tokio::fs::remove_file(path).await {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("cannot remove a thumbnail: {e}");
            }
        }
    }

    /// Applies the limit to what earlier runs left behind.
    pub async fn prune(&self) {
        let mut size = self.size.lock().await;
        *size = self.remove_oldest().await;
    }

    /// Writes to a temporary file first, so a reader never sees half a thumbnail.
    async fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            tokio::fs::create_dir_all(dir).await?;
        }
        let n = self.writes.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_extension(format!("{n}.tmp"));
        tokio::fs::write(&tmp, bytes).await?;
        tokio::fs::rename(&tmp, path).await
    }

    /// Returns the size that remains, or `None` when it could not be counted.
    async fn remove_oldest(&self) -> Option<u64> {
        let (dir, max_bytes) = (self.dir.clone(), self.max_bytes);
        tokio::task::spawn_blocking(move || remove_oldest(&dir, max_bytes))
            .await
            .ok()
    }

    fn path(&self, key: &ThumbKey) -> PathBuf {
        self.dir.join(&key.library).join(&key.file)
    }
}

/// When the files take more than `max_bytes`, removes the oldest until a tenth of that is free,
/// so the next few thumbnails don't each trigger another scan.
fn remove_oldest(dir: &Path, max_bytes: u64) -> u64 {
    let mut files = Vec::new();
    for library in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let entries = std::fs::read_dir(library.path()).into_iter().flatten();
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_file() {
                let used = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                files.push((used, meta.len(), entry.path()));
            }
        }
    }
    let mut size: u64 = files.iter().map(|(_, len, _)| len).sum();
    if size <= max_bytes {
        return size;
    }
    files.sort();
    for (_, len, path) in files {
        if size <= max_bytes - max_bytes / 10 {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            size -= len;
        }
    }
    size
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const MB: usize = 1024 * 1024;

    fn key(version: &str) -> ThumbKey {
        ThumbKey::original("lib", version)
    }

    fn age(cache: &ThumbCache, version: &str, seconds: u64) {
        std::fs::File::options()
            .write(true)
            .open(cache.path(&key(version)))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .unwrap();
    }

    fn exists(cache: &ThumbCache, version: &str) -> bool {
        cache.path(&key(version)).exists()
    }

    #[tokio::test]
    async fn stays_under_the_limit_and_keeps_what_was_used_last() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ThumbCache::new(dir.path(), 3);
        for (version, seconds) in [("a", 300), ("b", 200), ("c", 100)] {
            cache.put(&key(version), &vec![0; MB]).await;
            age(&cache, version, seconds);
        }
        assert!(exists(&cache, "a"), "exactly at the limit is fine");

        assert!(cache.get(&key("a")).await.is_some());
        cache.put(&key("d"), &vec![0; MB]).await;
        assert!(!exists(&cache, "b") && !exists(&cache, "c"));
        assert!(exists(&cache, "a") && exists(&cache, "d"));
    }

    #[tokio::test]
    async fn counts_what_earlier_runs_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        let before = ThumbCache::new(dir.path(), 10);
        for (version, seconds) in [("a", 300), ("b", 200), ("c", 100)] {
            before.put(&key(version), &vec![0; MB]).await;
            age(&before, version, seconds);
        }
        let cache = ThumbCache::new(dir.path(), 2);
        cache.prune().await;
        assert!(!exists(&cache, "a") && !exists(&cache, "b"));
        assert_eq!(cache.get(&key("c")).await.unwrap().len(), MB);
    }

    #[tokio::test]
    async fn keeps_only_the_latest_edited_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ThumbCache::new(dir.path(), 1);
        let edited = |version| ThumbKey::edited("lib", "a", version);
        let files = || std::fs::read_dir(dir.path().join("thumbnails/lib")).unwrap();

        cache.put(&key("a"), b"original").await;
        cache.put(&edited("1"), b"first").await;
        cache.put(&edited("2"), b"second").await;
        assert_eq!(files().count(), 2);
        assert!(cache.get(&edited("1")).await.is_none());
        assert_eq!(cache.get(&edited("2")).await.unwrap(), b"second");

        cache.remove_edited("lib", "a").await;
        assert!(cache.get(&edited("2")).await.is_none());
        assert_eq!(cache.get(&key("a")).await.unwrap(), b"original");
        cache.remove_edited("lib", "a").await;
    }

    #[tokio::test]
    async fn zero_turns_it_off() {
        let dir = tempfile::tempdir().unwrap();
        ThumbCache::new(dir.path(), 1).put(&key("a"), b"x").await;
        let cache = ThumbCache::new(dir.path(), 0);
        cache.prune().await;
        assert!(cache.get(&key("a")).await.is_none());
        cache.put(&key("b"), b"x").await;
        assert!(cache.get(&key("b")).await.is_none());
    }
}
