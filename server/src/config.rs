//! Configuration: a TOML file, overridable by `SHADY_*` environment variables
//! (see docs/configuration.md). Without a file, `SHADY_PHOTOS_DIR` alone is enough.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::client::TrustedProxies;

/// Largest `render_threads`. Generous for one photo, and it catches typos.
pub const MAX_RENDER_THREADS: usize = 64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default, rename = "library")]
    pub libraries: Vec<LibraryConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ServerConfig {
    /// Address to listen on.
    pub bind: SocketAddr,
    /// Where edits and cached thumbnails are stored.
    pub data_dir: PathBuf,
    /// Built web app to serve at `/`. Skipped when the directory does not exist.
    pub web_dir: PathBuf,
    /// Shared secret clients must send, or better `sha256:` and its hash. Empty disables
    /// authentication.
    pub auth_token: String,
    /// Public host names a server without a token answers to. Local ones always work.
    pub allowed_hosts: Vec<String>,
    /// Reverse proxies whose `X-Forwarded-For` header is believed.
    pub trusted_proxies: TrustedProxies,
    /// Longest side of the cached working copy used for previews.
    pub preview_source_size: u32,
    /// Largest photo to open, in millions of pixels. Bounds the memory one photo can take.
    pub max_megapixels: u32,
    /// Most threads one photo is rendered with. 0 means one per CPU core.
    pub render_threads: usize,
    /// Size limit of the thumbnail cache in `data_dir`. 0 turns it off.
    pub thumbnail_cache_mb: u32,
    /// Browser origins allowed to call the API from another site (e.g. `flutter run` during
    /// development). Not needed for the bundled web app or the mobile apps.
    pub cors_origins: Vec<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([0, 0, 0, 0], 8080)),
            data_dir: PathBuf::from("data"),
            web_dir: PathBuf::from("web"),
            auth_token: String::new(),
            allowed_hosts: Vec::new(),
            trusted_proxies: TrustedProxies::default(),
            preview_source_size: 2560,
            max_megapixels: 200,
            render_threads: 0,
            thumbnail_cache_mb: 256,
            cors_origins: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LibraryConfig {
    /// Photos in a directory on the machine running Shady 16 (read-only).
    Folder {
        id: String,
        name: Option<String>,
        path: PathBuf,
    },
    /// An Immich server, read through its API with an API key.
    Immich {
        id: String,
        name: Option<String>,
        url: String,
        /// The API key itself. Prefer `api_key_env` to keep secrets out of the file.
        api_key: Option<String>,
        /// Name of an environment variable holding the API key.
        api_key_env: Option<String>,
    },
}

impl LibraryConfig {
    pub fn id(&self) -> &str {
        match self {
            Self::Folder { id, .. } | Self::Immich { id, .. } => id,
        }
    }
}

impl Config {
    /// Loads `path` if it exists. Otherwise falls back to defaults plus a folder library from
    /// `SHADY_PHOTOS_DIR`, which makes `docker run -v photos:/photos` work without a file.
    pub fn load(path: &Path) -> Result<Self> {
        let mut config = if path.exists() {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?;
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?
        } else {
            Config {
                server: ServerConfig::default(),
                libraries: Vec::new(),
            }
        };

        if let Ok(dir) = std::env::var("SHADY_PHOTOS_DIR") {
            if !config.libraries.iter().any(|l| l.id() == "photos") {
                config.libraries.push(LibraryConfig::Folder {
                    id: "photos".into(),
                    name: Some("Photos".into()),
                    path: dir.into(),
                });
            }
        }
        if let Ok(token) = std::env::var("SHADY_AUTH_TOKEN") {
            config.server.auth_token = token;
        }
        if let Ok(hosts) = std::env::var("SHADY_ALLOWED_HOSTS") {
            config.server.allowed_hosts = split_list(&hosts);
        }
        if let Ok(proxies) = std::env::var("SHADY_TRUSTED_PROXIES") {
            config.server.trusted_proxies =
                TrustedProxies::try_from(split_list(&proxies)).context("SHADY_TRUSTED_PROXIES")?;
        }
        if let Ok(dir) = std::env::var("SHADY_DATA_DIR") {
            config.server.data_dir = dir.into();
        }
        if let Ok(dir) = std::env::var("SHADY_WEB_DIR") {
            config.server.web_dir = dir.into();
        }
        if let Ok(bind) = std::env::var("SHADY_BIND") {
            config.server.bind = bind.parse().with_context(|| {
                format!("SHADY_BIND={bind} is not an address like 0.0.0.0:8080")
            })?;
        }

        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        if self.libraries.is_empty() {
            bail!(
                "no libraries configured: add a [[library]] to the config file or set SHADY_PHOTOS_DIR"
            );
        }
        let mut seen = std::collections::HashSet::new();
        for lib in &self.libraries {
            let id = lib.id();
            let valid = !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !valid {
                bail!("library id {id:?} must be non-empty and use only letters, digits, - and _");
            }
            if !seen.insert(id) {
                bail!("library id {id:?} is used twice");
            }
        }
        if self.server.preview_source_size < 256 {
            bail!("server.preview_source_size must be at least 256");
        }
        if self.server.max_megapixels == 0 {
            bail!("server.max_megapixels must be at least 1");
        }
        if self.server.render_threads > MAX_RENDER_THREADS {
            bail!("server.render_threads must be at most {MAX_RENDER_THREADS}");
        }
        Ok(())
    }
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lists_from_the_environment() {
        assert_eq!(split_list(" a.home, b.home ,,"), vec!["a.home", "b.home"]);
    }

    #[test]
    fn parses_the_example_config() {
        let text = include_str!("../../shady.example.toml");
        let config: Config = toml::from_str(text).unwrap();
        config.validate().unwrap();
        assert_eq!(config.libraries.len(), 2);
    }

    #[test]
    fn reads_trusted_proxies() {
        let parse =
            |list: &str| toml::from_str::<Config>(&format!("[server]\ntrusted_proxies = {list}"));
        let proxies = |list: &str| parse(list).unwrap().server.trusted_proxies;
        assert_eq!(proxies("[]"), TrustedProxies::default());
        let from_env = split_list("10.0.0.0/8, ::1");
        assert_eq!(
            proxies(r#"["10.0.0.0/8", "::1"]"#),
            TrustedProxies::try_from(from_env).unwrap()
        );
        for bad in ["caddy", "10.0.0.0/33", "10.0.0.1:80", ""] {
            let error = parse(&format!(r#"["::1", "{bad}"]"#)).unwrap_err();
            let named = format!("trusted proxy {bad:?} is not an IP address");
            assert!(error.to_string().contains(&named), "{error}");
        }
    }

    #[test]
    fn rejects_too_many_render_threads() {
        let parse = |threads: usize| -> Config {
            let text = format!(
                "[server]\nrender_threads = {threads}\n\
                 [[library]]\nkind = \"folder\"\nid = \"a\"\npath = \"/x\""
            );
            toml::from_str(&text).unwrap()
        };
        assert!(parse(MAX_RENDER_THREADS).validate().is_ok());
        assert!(parse(MAX_RENDER_THREADS + 1).validate().is_err());
    }

    #[test]
    fn rejects_duplicate_ids() {
        let config: Config = toml::from_str(
            r#"
            [[library]]
            kind = "folder"
            id = "a"
            path = "/x"
            [[library]]
            kind = "folder"
            id = "a"
            path = "/y"
            "#,
        )
        .unwrap();
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_unsafe_ids() {
        let config: Config = toml::from_str(
            r#"
            [[library]]
            kind = "folder"
            id = "../etc"
            path = "/x"
            "#,
        )
        .unwrap();
        assert!(config.validate().is_err());
    }
}
