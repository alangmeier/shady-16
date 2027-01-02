//! An Immich server, read through its REST API with an API key. Read-only.
//!
//! Endpoints used: `POST /api/search/metadata`, `GET /api/assets/{id}`,
//! `GET /api/assets/{id}/original`, `GET /api/assets/{id}/thumbnail?size=...`.

use std::time::Duration;

use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;

use super::{AssetInfo, AssetPage, Blob};
use crate::error::{AppError, AppResult};

pub struct ImmichLibrary {
    pub id: String,
    pub name: String,
    /// Base URL ending in `/api`.
    api: String,
    key: String,
    client: Client,
}

#[derive(Deserialize)]
struct SearchResponse {
    assets: SearchAssets,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchAssets {
    items: Vec<ImmichAsset>,
    next_page: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImmichAsset {
    id: String,
    original_file_name: String,
    #[serde(default)]
    local_date_time: Option<String>,
}

impl ImmichLibrary {
    pub fn new(id: String, name: String, url: &str, key: String) -> anyhow::Result<Self> {
        let base = url.trim_end_matches('/');
        let base = base.strip_suffix("/api").unwrap_or(base);
        Ok(Self {
            id,
            name,
            api: format!("{base}/api"),
            key,
            client: Client::builder()
                .timeout(Duration::from_secs(120))
                .connect_timeout(Duration::from_secs(10))
                .build()?,
        })
    }

    pub async fn list(&self, cursor: Option<&str>, limit: usize) -> AppResult<AssetPage> {
        let page = match cursor {
            None => 1,
            Some(c) => c
                .parse::<u32>()
                .map_err(|_| AppError::BadRequest("invalid cursor".into()))?,
        };
        let response = self
            .client
            .post(format!("{}/search/metadata", self.api))
            .header("x-api-key", &self.key)
            .json(&json!({ "page": page, "size": limit, "type": "IMAGE", "order": "desc" }))
            .send()
            .await
            .map_err(upstream)?;
        let body: SearchResponse = check(response, "search")
            .await?
            .json()
            .await
            .map_err(upstream)?;
        Ok(AssetPage {
            assets: body
                .assets
                .items
                .into_iter()
                .map(|a| AssetInfo {
                    id: canonical_id(&a.id),
                    name: a.original_file_name,
                    date: a.local_date_time,
                })
                .collect(),
            next_cursor: body.assets.next_page,
        })
    }

    pub async fn original(&self, asset: &str) -> AppResult<(Blob, String)> {
        validate_id(asset)?;
        let original_path = format!("assets/{asset}/original");
        let (info, blob) = tokio::try_join!(self.info(asset), self.fetch(&original_path))?;
        Ok((blob, info.original_file_name))
    }

    pub async fn info(&self, asset: &str) -> AppResult<ImmichAsset> {
        validate_id(asset)?;
        let response = self.get(&format!("assets/{asset}")).await?;
        check(response, asset).await?.json().await.map_err(upstream)
    }

    pub async fn thumbnail(&self, asset: &str) -> AppResult<Blob> {
        validate_id(asset)?;
        let blob = self
            .fetch(&format!("assets/{asset}/thumbnail?size=thumbnail"))
            .await?;
        if blob.content_type == UNKNOWN_TYPE {
            return Err(AppError::upstream(
                "Immich sent something that is not an image.",
                format!("asset {asset}"),
            ));
        }
        Ok(blob)
    }

    /// Immich's own JPEG renditions, best first, for originals Shady 16 cannot decode.
    pub async fn fallback_source(&self, asset: &str) -> AppResult<Option<Blob>> {
        validate_id(asset)?;
        for size in ["fullsize", "preview"] {
            match self
                .fetch(&format!("assets/{asset}/thumbnail?size={size}"))
                .await
            {
                Ok(blob) => return Ok(Some(blob)),
                Err(AppError::NotFound(_) | AppError::Upstream { .. }) => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    async fn get(&self, path: &str) -> AppResult<Response> {
        self.client
            .get(format!("{}/{path}", self.api))
            .header("x-api-key", &self.key)
            .send()
            .await
            .map_err(upstream)
    }

    async fn fetch(&self, path: &str) -> AppResult<Blob> {
        let response = check(self.get(path).await?, "photo").await?;
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map_or(UNKNOWN_TYPE, image_type);
        let bytes = response.bytes().await.map_err(upstream)?.to_vec();
        Ok(Blob {
            bytes,
            content_type,
        })
    }
}

const UNKNOWN_TYPE: &str = "application/octet-stream";

/// The image type a `Content-Type` header names, if it is one that browsers show as a picture and
/// nothing else. SVG isn't: it can run scripts.
fn image_type(header: &str) -> &'static str {
    let name = header.split(';').next().unwrap_or_default().trim();
    [
        "image/jpeg",
        "image/png",
        "image/webp",
        "image/avif",
        "image/gif",
    ]
    .into_iter()
    .find(|known| known.eq_ignore_ascii_case(name))
    .unwrap_or(UNKNOWN_TYPE)
}

/// Immich ids are UUIDs, which mean the same in upper and lower case.
pub fn canonical_id(asset: &str) -> String {
    asset.to_ascii_lowercase()
}

/// Refusing anything but a UUID keeps ids from altering the request path.
fn validate_id(asset: &str) -> AppResult<()> {
    let ok = !asset.is_empty()
        && asset.len() <= 64
        && asset.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("asset {asset}")))
    }
}

async fn check(response: Response, what: &str) -> AppResult<Response> {
    match response.status() {
        s if s.is_success() => Ok(response),
        StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST => {
            Err(AppError::NotFound(what.to_string()))
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(AppError::upstream(
            "Immich refused access: its API key is wrong or lacks a permission.",
            format!("{} from {}", response.status(), response.url()),
        )),
        s => Err(AppError::upstream(
            "Immich reported an error.",
            format!("{s} from {}", response.url()),
        )),
    }
}

fn upstream(e: reqwest::Error) -> AppError {
    // `:#` adds the causes, such as a refused connection.
    let problem = if e.is_timeout() {
        "Immich took too long to answer."
    } else if e.is_connect() {
        "The server can't connect to Immich."
    } else if e.is_decode() {
        "Immich sent an answer that Shady 16 doesn't understand."
    } else {
        "The connection to Immich failed."
    };
    AppError::upstream(problem, format!("{:#}", anyhow::Error::from(e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_the_base_url() {
        for url in [
            "http://immich:2283",
            "http://immich:2283/",
            "http://immich:2283/api",
            "http://immich:2283/api/",
        ] {
            let lib = ImmichLibrary::new("i".into(), "I".into(), url, "k".into()).unwrap();
            assert_eq!(lib.api, "http://immich:2283/api");
        }
    }

    #[test]
    fn only_accepts_uuid_like_ids() {
        assert!(validate_id("8f1c2a3e-1111-4c2d-9e0f-123456789abc").is_ok());
        assert!(validate_id("../admin").is_err());
        assert!(validate_id("a?b=c").is_err());
        assert!(validate_id("").is_err());
    }

    #[tokio::test]
    async fn tells_a_missing_photo_from_an_unavailable_server() {
        use axum::http::StatusCode;
        use axum::routing::get;

        let app = axum::Router::new()
            .route(
                "/api/assets/here",
                get(|| async { r#"{"id": "here", "originalFileName": "a.jpg"}"# }),
            )
            // Immich's answer for an unknown id.
            .route(
                "/api/assets/gone",
                get(|| async { StatusCode::BAD_REQUEST }),
            )
            .route(
                "/api/assets/down",
                get(|| async { StatusCode::BAD_GATEWAY }),
            )
            .route(
                "/api/assets/locked",
                get(|| async { StatusCode::FORBIDDEN }),
            )
            .route("/api/assets/odd", get(|| async { "<html>" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let lib = ImmichLibrary::new("i".into(), "I".into(), &url, "k".into()).unwrap();

        assert!(lib.info("here").await.is_ok());
        assert!(matches!(lib.info("gone").await, Err(AppError::NotFound(_))));
        for (asset, expected, logged) in [
            ("down", "Immich reported an error.", "502 Bad Gateway"),
            (
                "locked",
                "Immich refused access: its API key is wrong or lacks a permission.",
                "403 Forbidden",
            ),
            (
                "odd",
                "Immich sent an answer that Shady 16 doesn't understand.",
                "expected value",
            ),
        ] {
            let Err(AppError::Upstream { problem, detail }) = lib.info(asset).await else {
                panic!("{asset}");
            };
            assert_eq!(problem, expected);
            assert!(detail.contains(logged), "{detail}");
        }
    }

    #[test]
    fn knows_image_types() {
        assert_eq!(image_type("image/webp"), "image/webp");
        assert_eq!(image_type("Image/JPEG; q=1"), "image/jpeg");
        for other in ["text/html", "image/svg+xml", "", "image/jpeg,text/html"] {
            assert_eq!(image_type(other), UNKNOWN_TYPE, "{other}");
        }
    }

    #[tokio::test]
    async fn a_web_page_is_not_a_thumbnail() {
        use axum::response::Html;
        use axum::routing::get;

        let app = axum::Router::new()
            .route(
                "/api/assets/photo/thumbnail",
                get(|| async { ([("content-type", "image/webp")], "x") }),
            )
            .route(
                "/api/assets/page/thumbnail",
                get(|| async { Html("<script>alert(1)</script>") }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let lib = ImmichLibrary::new("i".into(), "I".into(), &url, "k".into()).unwrap();

        let photo = lib.thumbnail("photo").await.unwrap();
        assert_eq!(photo.content_type, "image/webp");
        let gone = lib.thumbnail("gone").await.err().unwrap();
        assert_eq!(gone.to_string(), "photo not found");
        let page = lib.thumbnail("page").await;
        assert!(matches!(page, Err(AppError::Upstream { .. })));
    }

    #[test]
    fn parses_a_search_response() {
        let body = r#"{
            "albums": {"total": 0, "count": 0, "items": [], "facets": []},
            "assets": {"total": 1, "count": 1, "facets": [], "nextPage": "2",
              "items": [{"id": "abc-1", "originalFileName": "IMG_1.HEIC",
                         "localDateTime": "2026-05-01T10:00:00.000Z", "type": "IMAGE"}]}
        }"#;
        let parsed: SearchResponse = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.assets.items[0].original_file_name, "IMG_1.HEIC");
        assert_eq!(parsed.assets.next_page.as_deref(), Some("2"));
    }
}
