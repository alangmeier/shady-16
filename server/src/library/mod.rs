//! Library adapters: where photos come from.
//!
//! Every adapter is read-only. Shady 16 never writes to a library; edits live in its own data
//! directory (see `store`). To add an adapter, add a variant here and a module next to this one.

mod folder;
mod immich;

use serde::Serialize;

pub use folder::FolderLibrary;
pub use immich::ImmichLibrary;

use crate::config::LibraryConfig;
use crate::error::AppResult;

/// One photo as listed to clients.
#[derive(Clone, Debug, Serialize)]
pub struct AssetInfo {
    /// Opaque, URL-safe id, stable for the same photo.
    pub id: String,
    /// File name for display and export naming.
    pub name: String,
    /// Capture or modification date as reported by the library, if any.
    pub date: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AssetPage {
    pub assets: Vec<AssetInfo>,
    /// Pass back as `cursor` to get the next page. `None` on the last page.
    pub next_cursor: Option<String>,
}

/// Image bytes plus their MIME type. The type is one Shady 16 knows, never text from a library:
/// a browser must not take a "photo" for a web page.
pub struct Blob {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
}

pub enum Library {
    Folder(FolderLibrary),
    Immich(ImmichLibrary),
}

impl Library {
    pub fn from_config(config: &LibraryConfig) -> anyhow::Result<Self> {
        Ok(match config {
            LibraryConfig::Folder { id, name, path } => Self::Folder(FolderLibrary::new(
                id.clone(),
                name.clone().unwrap_or_else(|| id.clone()),
                path.clone(),
            )),
            LibraryConfig::Immich {
                id,
                name,
                url,
                api_key,
                api_key_env,
            } => {
                let key = match (api_key, api_key_env) {
                    (Some(key), _) => key.clone(),
                    (None, Some(var)) => std::env::var(var).map_err(|_| {
                        anyhow::anyhow!("library {id}: environment variable {var} is not set")
                    })?,
                    (None, None) => {
                        anyhow::bail!("library {id}: set api_key or api_key_env")
                    }
                };
                Self::Immich(ImmichLibrary::new(
                    id.clone(),
                    name.clone().unwrap_or_else(|| id.clone()),
                    url,
                    key,
                )?)
            }
        })
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Folder(l) => &l.id,
            Self::Immich(l) => &l.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Folder(l) => &l.name,
            Self::Immich(l) => &l.name,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Folder(_) => "folder",
            Self::Immich(_) => "immich",
        }
    }

    pub async fn list(&self, cursor: Option<&str>, limit: usize) -> AppResult<AssetPage> {
        match self {
            Self::Folder(l) => l.list(cursor, limit).await,
            Self::Immich(l) => l.list(cursor, limit).await,
        }
    }

    /// The one spelling of a photo's id that names its edit. Fails with `NotFound` for an id that
    /// can't belong to the library, such as one of a hidden file. Doesn't check that the photo
    /// exists.
    pub fn canonical_id(&self, asset: &str) -> AppResult<String> {
        match self {
            Self::Folder(_) => folder::relative_path(asset).map(|_| asset.to_string()),
            Self::Immich(_) => Ok(immich::canonical_id(asset)),
        }
    }

    /// Fails with `NotFound` when the library has no such photo, and with another error when it
    /// can't tell.
    pub async fn ensure_exists(&self, asset: &str) -> AppResult<()> {
        match self {
            Self::Folder(l) => l.version(asset).await.map(drop),
            Self::Immich(l) => l.info(asset).await.map(drop),
        }
    }

    /// The untouched original file and its name.
    pub async fn original(&self, asset: &str) -> AppResult<(Blob, String)> {
        match self {
            Self::Folder(l) => l.original(asset).await,
            Self::Immich(l) => l.original(asset).await,
        }
    }

    /// A ready-made thumbnail, when the library provides one. `None` means Shady 16 makes its own.
    pub async fn thumbnail(&self, asset: &str) -> AppResult<Option<Blob>> {
        match self {
            Self::Folder(_) => Ok(None),
            Self::Immich(l) => l.thumbnail(asset).await.map(Some),
        }
    }

    /// A decodable stand-in for originals Shady 16 cannot read (for example HEIC or RAW in Immich).
    pub async fn fallback_source(&self, asset: &str) -> AppResult<Option<Blob>> {
        match self {
            Self::Folder(_) => Ok(None),
            Self::Immich(l) => l.fallback_source(asset).await,
        }
    }

    /// Changes whenever the photo's content may have changed. Used as a cache key.
    pub async fn version(&self, asset: &str) -> AppResult<String> {
        match self {
            Self::Folder(l) => l.version(asset).await,
            // Immich assets are immutable per id.
            Self::Immich(_) => Ok(asset.to_string()),
        }
    }
}
