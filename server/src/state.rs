//! Shared server state and the work behind the API: loading sources, caching, thumbnails.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use shady_core::{render, resize_to_fit, Image, Recipe, RenderOptions};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::auth::Access;
use crate::config::{Config, MAX_RENDER_THREADS};
use crate::error::{AppError, AppResult};
use crate::imaging::{self, DecodeError, Format};
use crate::library::{Blob, Library};
use crate::metadata::Metadata;
use crate::store::{EditFile, EditStore};
use crate::thumbs::{ThumbCache, ThumbKey};

/// Decoded working copies kept in memory for fast previews.
const SOURCE_CACHE_ENTRIES: usize = 4;
const THUMBNAIL_SIZE: u32 = 512;
/// Requests that may wait for a slot. A gallery page asks for a screenful of thumbnails at once.
const MAX_WAITING: usize = 256;

pub struct AppState {
    pub libraries: Vec<Library>,
    pub store: EditStore,
    pub access: Arc<Access>,
    pub thumbs: ThumbCache,
    /// Threads one render may use, at least 1.
    pub render_threads: usize,
    preview_source_size: u32,
    max_megapixels: u32,
    sources: Mutex<VecDeque<(String, Arc<Image>)>>,
    slots: Slots,
}

/// Bounds concurrent decodes and renders, which are memory-heavy, and how many wait for one.
struct Slots {
    running: Arc<Semaphore>,
    /// Counts the running ones too.
    admitted: Arc<Semaphore>,
}

/// The right to do memory-heavy work, until it is dropped.
struct Slot {
    _running: OwnedSemaphorePermit,
    _admitted: OwnedSemaphorePermit,
}

impl Slots {
    fn new(running: usize, waiting: usize) -> Self {
        Self {
            running: Arc::new(Semaphore::new(running)),
            admitted: Arc::new(Semaphore::new(running + waiting)),
        }
    }

    async fn take(&self) -> AppResult<Slot> {
        let admitted = self.admitted.clone().try_acquire_owned();
        let _admitted = admitted.map_err(|_| AppError::Busy)?;
        let running = self.running.clone().acquire_owned().await;
        let _running = running.map_err(|e| AppError::Internal(e.into()))?;
        Ok(Slot {
            _running,
            _admitted,
        })
    }
}

impl Slot {
    /// Runs `work` on the blocking pool. The slot goes along: when the client disconnects, the
    /// work still runs to its end, and only then frees the slot.
    async fn run<T: Send + 'static>(
        self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> AppResult<(Self, T)> {
        tokio::task::spawn_blocking(move || {
            let out = work();
            (self, out)
        })
        .await
        .map_err(|e| AppError::Internal(e.into()))
    }
}

impl AppState {
    pub fn new(config: &Config) -> anyhow::Result<Self> {
        let libraries = config
            .libraries
            .iter()
            .map(Library::from_config)
            .collect::<anyhow::Result<Vec<_>>>()?;
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let render_threads = match config.server.render_threads {
            0 => cores.min(MAX_RENDER_THREADS),
            n => n,
        };
        Ok(Self {
            libraries,
            store: EditStore::new(&config.server.data_dir),
            access: Arc::new(Access::from_config(&config.server)),
            thumbs: ThumbCache::new(&config.server.data_dir, config.server.thumbnail_cache_mb),
            render_threads,
            preview_source_size: config.server.preview_source_size,
            max_megapixels: config.server.max_megapixels,
            sources: Mutex::new(VecDeque::new()),
            slots: Slots::new(cores.min(4), MAX_WAITING),
        })
    }

    pub fn library(&self, id: &str) -> AppResult<&Library> {
        self.libraries
            .iter()
            .find(|l| l.id() == id)
            .ok_or_else(|| AppError::NotFound(format!("library {id}")))
    }

    /// The library and the photo's id in its one canonical spelling. Every request for a photo goes
    /// through here, so that edits and caches have one key per photo.
    pub fn photo(&self, library: &str, asset: &str) -> AppResult<(&Library, String)> {
        let library = self.library(library)?;
        Ok((library, library.canonical_id(asset)))
    }

    /// A downscaled copy of the photo for previews, cached in memory.
    pub async fn working_copy(&self, library: &Library, asset: &str) -> AppResult<Arc<Image>> {
        let key = source_key(library, &library.version(asset).await?);
        if let Some(img) = self.cached_source(&key) {
            return Ok(img);
        }
        let slot = self.slots.take().await?;
        // Another request may have made it in the meantime.
        if let Some(img) = self.cached_source(&key) {
            return Ok(img);
        }
        let (size, threads) = (self.preview_source_size, self.render_threads);
        let resize = move |full: Image, _| resize_to_fit(&full, size, threads);
        let (working, _) = self
            .with_original_in(slot, library, asset, |_| None, resize)
            .await?;
        let working = Arc::new(working);

        let mut cache = self.sources.lock().unwrap();
        cache.retain(|(k, _)| k != &key);
        cache.push_front((key, working.clone()));
        cache.truncate(SOURCE_CACHE_ENTRIES);
        Ok(working)
    }

    /// Runs `work` on the photo in full resolution and its metadata. Also returns its file name.
    pub async fn with_original<T: Send + 'static>(
        &self,
        library: &Library,
        asset: &str,
        work: impl FnOnce(Image, Metadata) -> T + Send + 'static,
    ) -> AppResult<(T, String)> {
        let slot = self.slots.take().await?;
        self.with_original_in(slot, library, asset, Metadata::read, work)
            .await
    }

    /// A thumbnail of the original, or of the photo with `edit` applied. Uses the library's own
    /// thumbnail of the original when there is one, otherwise renders one and caches it on disk.
    pub async fn thumbnail(
        &self,
        library: &Library,
        asset: &str,
        edit: Option<&EditFile>,
    ) -> AppResult<Blob> {
        if edit.is_none() {
            if let Some(blob) = library.thumbnail(asset).await? {
                return Ok(blob);
            }
        }
        let version = library.version(asset).await?;
        let key = match edit {
            Some(edit) => {
                let version = format!("{} {version}", edit.edit_version());
                ThumbKey::edited(library.id(), asset, &version)
            }
            None => ThumbKey::original(library.id(), &version),
        };
        if let Some(bytes) = self.thumbs.get(&key).await {
            return Ok(jpeg(bytes));
        }

        let slot = self.slots.take().await?;
        // Another request may have made it in the meantime.
        if let Some(bytes) = self.thumbs.get(&key).await {
            return Ok(jpeg(bytes));
        }
        let recipe = edit.map(|e| Recipe::from(&e.recipe));
        // Right after editing, the working copy is still there and saves decoding the original.
        let working = edit.and_then(|_| self.cached_source(&source_key(library, &version)));
        let threads = self.render_threads;
        let make = move |source: &Image| {
            let options = RenderOptions {
                max_size: Some(THUMBNAIL_SIZE),
                threads,
            };
            let small = match recipe {
                Some(recipe) => render(source, &recipe, &options),
                None => resize_to_fit(source, THUMBNAIL_SIZE, threads),
            };
            imaging::encode(&small, Format::Jpeg, 80)
        };
        let bytes = match working {
            Some(working) => slot.run(move || make(&working)).await?.1?,
            None => {
                let work = move |full: Image, _| make(&full);
                self.with_original_in(slot, library, asset, |_| None, work)
                    .await?
                    .0?
            }
        };
        self.thumbs.put(&key, &bytes).await;
        Ok(jpeg(bytes))
    }

    /// Runs CPU-heavy work on the blocking pool, bounded by the slots.
    pub async fn heavy<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> AppResult<T> {
        let slot = self.slots.take().await?;
        slot.run(work).await.map(|(_, out)| out)
    }

    fn cached_source(&self, key: &str) -> Option<Arc<Image>> {
        let mut cache = self.sources.lock().unwrap();
        let index = cache.iter().position(|(k, _)| k == key)?;
        let entry = cache.remove(index)?;
        let img = entry.1.clone();
        cache.push_front(entry);
        Some(img)
    }

    /// Fetches, decodes and uses the original within one slot, so that neither the file nor the
    /// decoded photo is in memory without one. Falls back to the library's rendition when the
    /// original's format is not supported (for example HEIC in Immich). `read` gets the metadata
    /// from the original file, or from the rendition if there is none.
    async fn with_original_in<T: Send + 'static>(
        &self,
        slot: Slot,
        library: &Library,
        asset: &str,
        read: fn(&[u8]) -> Option<Metadata>,
        work: impl FnOnce(Image, Metadata) -> T + Send + 'static,
    ) -> AppResult<(T, String)> {
        let max = self.max_megapixels;
        let (original, name) = library.original(asset).await?;
        let decode = move |blob: Blob| match imaging::decode(&blob.bytes, max) {
            Err(e @ DecodeError::TooLarge { .. }) => (Err(e), None),
            decoded => (decoded, read(&blob.bytes)),
        };
        let (mut slot, (mut decoded, mut metadata)) = slot.run(move || decode(original)).await?;
        if let Err(error @ DecodeError::Unsupported(_)) = &decoded {
            if let Some(fallback) = library.fallback_source(asset).await? {
                tracing::info!("{name}: original not decodable ({error}); using library rendition");
                let second;
                (slot, second) = slot.run(move || decode(fallback)).await?;
                decoded = second.0.or(decoded);
                metadata = metadata.or(second.1);
            }
        }
        let img = decoded.map_err(|e| AppError::UnsupportedImage(format!("{name}: {e}")))?;
        let (_, out) = slot
            .run(move || work(img, metadata.unwrap_or_default()))
            .await?;
        Ok((out, name))
    }
}

/// Names a photo's working copy in memory.
fn source_key(library: &Library, version: &str) -> String {
    format!("{}/{version}", library.id())
}

fn jpeg(bytes: Vec<u8>) -> Blob {
    Blob {
        bytes,
        content_type: "image/jpeg",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{LibraryConfig, ServerConfig};
    use crate::recipe_dto::RecipeDto;

    /// A state with one folder library, `p`, holding `a.png` of 1500 x 1000 pixels.
    fn state(server: ServerConfig) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let photo = Image::new(1500, 1000, vec![[0.2, 0.4, 0.6]; 1_500_000]);
        let png = imaging::encode(&photo, Format::Png, 100).unwrap();
        std::fs::write(dir.path().join("a.png"), png).unwrap();
        let config = Config {
            server: ServerConfig {
                data_dir: dir.path().join("data"),
                ..server
            },
            libraries: vec![LibraryConfig::Folder {
                id: "p".into(),
                name: None,
                path: dir.path().into(),
            }],
        };
        let state = AppState::new(&config).unwrap();
        (dir, state)
    }

    async fn first_id(library: &Library) -> String {
        library.list(None, 1).await.unwrap().assets[0].id.clone()
    }

    #[tokio::test]
    async fn refuses_work_when_the_queue_is_full() {
        let slots = Slots::new(1, 1);
        let running = slots.take().await.unwrap();
        let mut waiting = Box::pin(slots.take());
        assert!(is_pending(&mut waiting).await);
        assert!(matches!(slots.take().await, Err(AppError::Busy)));

        drop(running);
        let running = waiting.await.unwrap();
        drop(running);
        assert!(slots.take().await.is_ok());
    }

    async fn is_pending<T>(future: &mut (impl std::future::Future<Output = T> + Unpin)) -> bool {
        tokio::time::timeout(std::time::Duration::from_millis(20), future)
            .await
            .is_err()
    }

    #[tokio::test]
    async fn abandoned_work_keeps_its_slot_until_it_ends() {
        let slots = Slots::new(1, 1);
        let slot = slots.take().await.unwrap();
        let (finish, wait) = std::sync::mpsc::channel::<()>();
        let mut work = Box::pin(slot.run(move || wait.recv()));
        assert!(is_pending(&mut work).await);
        drop(work);

        let mut next = Box::pin(slots.take());
        assert!(is_pending(&mut next).await);
        finish.send(()).unwrap();
        assert!(next.await.is_ok());
    }

    #[tokio::test]
    async fn render_threads_default_to_one_per_core() {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        for (configured, expected) in [(0, cores.min(MAX_RENDER_THREADS)), (1, 1), (3, 3)] {
            let (_dir, state) = state(ServerConfig {
                render_threads: configured,
                ..ServerConfig::default()
            });
            assert_eq!(state.render_threads, expected);
        }
    }

    #[tokio::test]
    async fn a_removed_thumbnail_is_rendered_again() {
        let (dir, state) = state(ServerConfig::default());
        let library = state.library("p").unwrap();
        let id = first_id(library).await;
        let first = state.thumbnail(library, &id, None).await.unwrap();
        std::fs::remove_dir_all(dir.path().join("data/thumbnails")).unwrap();
        let second = state.thumbnail(library, &id, None).await.unwrap();
        assert_eq!(first.bytes, second.bytes);
    }

    #[tokio::test]
    async fn an_edited_thumbnail_needs_the_original_only_once() {
        let (dir, state) = state(ServerConfig::default());
        let library = state.library("p").unwrap();
        let id = first_id(library).await;
        let mut recipe = RecipeDto::default();
        recipe.geometry.quarter_turns = 1;
        let edit = state.store.put("p", &id, "a.png", &recipe).await.unwrap();
        let thumbnail = || state.thumbnail(library, &id, Some(&edit));

        let first = thumbnail().await.unwrap();
        assert!(state.sources.lock().unwrap().is_empty());
        state.working_copy(library, &id).await.unwrap();

        // From here on the original can't be decoded, but looks unchanged.
        let photo = dir.path().join("a.png");
        let meta = std::fs::metadata(&photo).unwrap();
        std::fs::write(&photo, vec![0; meta.len() as usize]).unwrap();
        let file = std::fs::File::options().write(true).open(&photo).unwrap();
        file.set_modified(meta.modified().unwrap()).unwrap();

        let from_disk = thumbnail().await.unwrap();
        assert_eq!(from_disk.bytes, first.bytes);

        let thumbnails = dir.path().join("data/thumbnails");
        std::fs::remove_dir_all(&thumbnails).unwrap();
        let from_working_copy = thumbnail().await.unwrap();
        let img = imaging::decode(&from_working_copy.bytes, 1).unwrap();
        assert_eq!((img.width(), img.height()), (341, 512));

        std::fs::remove_dir_all(&thumbnails).unwrap();
        state.sources.lock().unwrap().clear();
        assert!(thumbnail().await.is_err());
    }

    /// The thumbnails of a photo with fine detail: the original, then with an edit applied.
    async fn detailed_thumbnails(server: ServerConfig) -> [Vec<u8>; 2] {
        let (dir, state) = state(server);
        let pixels = (0..1_500_000u32)
            .map(|i| [7, 11, 13].map(|n| (i.wrapping_mul(n * 2_654_435) >> 16) as f32 / 65536.0))
            .collect();
        let png = imaging::encode(&Image::new(1500, 1000, pixels), Format::Png, 100).unwrap();
        std::fs::write(dir.path().join("a.png"), png).unwrap();
        let library = state.library("p").unwrap();
        let id = first_id(library).await;
        let mut recipe = RecipeDto::default();
        recipe.geometry.straighten = 3.0;
        recipe.light.contrast = 40.0;
        recipe.color.saturation = 30.0;
        recipe.detail.sharpness = 80.0;
        let edit = state.store.put("p", &id, "a.png", &recipe).await.unwrap();
        let original = state.thumbnail(library, &id, None).await.unwrap();
        let edited = state.thumbnail(library, &id, Some(&edit)).await.unwrap();
        [original.bytes, edited.bytes]
    }

    #[tokio::test]
    async fn render_threads_do_not_change_thumbnails() {
        let thumbnails = |render_threads| {
            detailed_thumbnails(ServerConfig {
                render_threads,
                ..ServerConfig::default()
            })
        };
        let single = thumbnails(1).await;
        assert!(single[0] != single[1], "the edit must show");
        // Not assert_eq: it would print every byte.
        assert!(thumbnails(4).await == single);
    }

    #[tokio::test]
    async fn a_photo_above_the_limit_is_refused_everywhere() {
        let (_dir, state) = state(ServerConfig {
            max_megapixels: 1,
            ..ServerConfig::default()
        });
        let library = state.library("p").unwrap();
        let id = first_id(library).await;
        let errors = [
            state.thumbnail(library, &id, None).await.err(),
            state.working_copy(library, &id).await.err(),
            state.with_original(library, &id, |_, _| ()).await.err(),
        ];
        for error in errors {
            let error = error.unwrap().to_string();
            assert!(error.contains("2 megapixels is more than"), "{error}");
        }
    }
}
