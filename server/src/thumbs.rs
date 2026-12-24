//! Thumbnails on disk: `<data_dir>/thumbnails/<library-id>/<sha256(version)>.jpg`.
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

impl ThumbCache {
    pub fn new(data_dir: &Path, max_megabytes: u32) -> Self {
        Self {
            dir: data_dir.join("thumbnails"),
            max_bytes: u64::from(max_megabytes) * 1024 * 1024,
            size: Mutex::new(None),
            writes: AtomicU64::new(0),
        }
    }

    pub async fn get(&self, library: &str, version: &str) -> Option<Vec<u8>> {
        let path = self.path(library, version);
        let bytes = tokio::fs::read(&path).await.ok()?;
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
    pub async fn put(&self, library: &str, version: &str, bytes: &[u8]) {
        if self.max_bytes == 0 {
            return;
        }
        if let Err(e) = self.write(&self.path(library, version), bytes).await {
            tracing::warn!("cannot save a thumbnail: {e}");
            return;
        }
        let mut size = self.size.lock().await;
        *size = size.map(|s| s + bytes.len() as u64);
        if size.is_none_or(|s| s > self.max_bytes) {
            *size = self.remove_oldest().await;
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

    fn path(&self, library: &str, version: &str) -> PathBuf {
        self.dir
            .join(library)
            .join(format!("{}.jpg", hex_sha256(version)))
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

    fn age(cache: &ThumbCache, version: &str, seconds: u64) {
        std::fs::File::options()
            .write(true)
            .open(cache.path("lib", version))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .unwrap();
    }

    fn exists(cache: &ThumbCache, version: &str) -> bool {
        cache.path("lib", version).exists()
    }

    #[tokio::test]
    async fn stays_under_the_limit_and_keeps_what_was_used_last() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ThumbCache::new(dir.path(), 3);
        for (version, seconds) in [("a", 300), ("b", 200), ("c", 100)] {
            cache.put("lib", version, &vec![0; MB]).await;
            age(&cache, version, seconds);
        }
        assert!(exists(&cache, "a"), "exactly at the limit is fine");

        assert!(cache.get("lib", "a").await.is_some());
        cache.put("lib", "d", &vec![0; MB]).await;
        assert!(!exists(&cache, "b") && !exists(&cache, "c"));
        assert!(exists(&cache, "a") && exists(&cache, "d"));
    }

    #[tokio::test]
    async fn counts_what_earlier_runs_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        let before = ThumbCache::new(dir.path(), 10);
        for (version, seconds) in [("a", 300), ("b", 200), ("c", 100)] {
            before.put("lib", version, &vec![0; MB]).await;
            age(&before, version, seconds);
        }
        let cache = ThumbCache::new(dir.path(), 2);
        cache.prune().await;
        assert!(!exists(&cache, "a") && !exists(&cache, "b"));
        assert_eq!(cache.get("lib", "c").await.unwrap().len(), MB);
    }

    #[tokio::test]
    async fn zero_turns_it_off() {
        let dir = tempfile::tempdir().unwrap();
        ThumbCache::new(dir.path(), 1).put("lib", "a", b"x").await;
        let cache = ThumbCache::new(dir.path(), 0);
        cache.prune().await;
        assert!(cache.get("lib", "a").await.is_none());
        cache.put("lib", "b", b"x").await;
        assert!(cache.get("lib", "b").await.is_none());
    }
}
