//! HTTP API. All routes live under `/api`; see docs/api.md.

use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use shady_core::{render, Recipe, RenderOptions};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::auth::{check_host, require_token};
use crate::config::ServerConfig;
use crate::error::AppResult;
use crate::imaging::{self, Format};
use crate::library::AssetInfo;
use crate::recipe_dto::RecipeDto;
use crate::state::AppState;

type AppStateRef = State<Arc<AppState>>;

const DEFAULT_PAGE: usize = 100;
const MAX_PAGE: usize = 500;
const DEFAULT_PREVIEW: u32 = 1600;

pub fn router(state: Arc<AppState>, config: &ServerConfig) -> Router {
    let asset = "/libraries/{library}/assets/{asset}";
    let api = Router::new()
        .route("/libraries", get(libraries))
        .route("/libraries/{library}/assets", get(list_assets))
        .route(&format!("{asset}/thumbnail"), get(thumbnail))
        .route(
            &format!("{asset}/edit"),
            get(get_edit).put(put_edit).delete(delete_edit),
        )
        .route(&format!("{asset}/preview"), post(preview))
        .route(&format!("{asset}/export"), post(export))
        .route_layer(middleware::from_fn_with_state(
            state.access.clone(),
            require_token,
        ))
        // Added after the auth layer, so it stays public: clients use it to discover the server.
        .route("/health", get(health))
        .layer(middleware::from_fn_with_state(
            state.access.clone(),
            check_host,
        ))
        .with_state(state);

    let mut app = Router::new()
        .nest("/api", api)
        // The path only: the query may carry the token.
        .layer(TraceLayer::new_for_http().make_span_with(|request: &Request| {
            tracing::debug_span!("request", method = %request.method(), path = request.uri().path())
        }));

    if !config.cors_origins.is_empty() {
        let origins: Vec<HeaderValue> = config
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        app = app.layer(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
                .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
                .expose_headers([WIDTH_HEADER, HEIGHT_HEADER, header::CONTENT_DISPOSITION]),
        );
    }

    if config.web_dir.join("index.html").exists() {
        let index = ServeFile::new(config.web_dir.join("index.html"));
        app = app.fallback_service(ServeDir::new(&config.web_dir).fallback(index));
    } else {
        tracing::warn!(
            "no web app at {}; serving the API only",
            config.web_dir.display()
        );
    }
    // Last, so that they are on every response, errors included.
    for (name, value) in SECURITY_HEADERS {
        app = app.layer(SetResponseHeaderLayer::overriding(
            name,
            HeaderValue::from_static(value),
        ));
    }
    app
}

/// What browsers may do with our responses. The web app needs WebAssembly for its drawing engine,
/// inline styles, and `blob:` images for downloads. Everything else comes from this server.
const SECURITY_HEADERS: [(header::HeaderName, &str); 4] = [
    (
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' blob: data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; \
         base-uri 'self'; form-action 'none'; frame-ancestors 'none'",
    ),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    // Older browsers don't know `frame-ancestors`.
    (header::X_FRAME_OPTIONS, "DENY"),
    // Image URLs carry the token.
    (header::REFERRER_POLICY, "no-referrer"),
];

async fn health(State(state): AppStateRef) -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        // Set at build time (the Docker build passes the Git commit); null otherwise.
        "commit": option_env!("SHADY_COMMIT").filter(|c| !c.is_empty()),
        "auth_required": state.access.needs_token(),
    }))
}

#[derive(Serialize)]
struct LibraryOut {
    id: String,
    name: String,
    kind: &'static str,
}

async fn libraries(State(state): AppStateRef) -> Json<Vec<LibraryOut>> {
    let list = state
        .libraries
        .iter()
        .map(|l| LibraryOut {
            id: l.id().to_string(),
            name: l.name().to_string(),
            kind: l.kind(),
        })
        .collect();
    Json(list)
}

#[derive(Deserialize)]
struct ListQuery {
    cursor: Option<String>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct AssetOut {
    #[serde(flatten)]
    info: AssetInfo,
    edited: bool,
}

#[derive(Serialize)]
struct AssetPageOut {
    assets: Vec<AssetOut>,
    next_cursor: Option<String>,
}

async fn list_assets(
    State(state): AppStateRef,
    Path(library): Path<String>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<AssetPageOut>> {
    let lib = state.library(&library)?;
    let limit = q.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
    let page = lib.list(q.cursor.as_deref(), limit).await?;
    let mut assets = Vec::with_capacity(page.assets.len());
    for info in page.assets {
        let edited = state.store.exists(&library, &info.id).await;
        assets.push(AssetOut { info, edited });
    }
    Ok(Json(AssetPageOut {
        assets,
        next_cursor: page.next_cursor,
    }))
}

async fn thumbnail(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
) -> AppResult<Response> {
    let (lib, asset) = state.photo(&library, &asset)?;
    let blob = state.thumbnail(lib, &asset).await?;
    Ok((
        [
            (header::CONTENT_TYPE, blob.content_type),
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        blob.bytes,
    )
        .into_response())
}

#[derive(Serialize)]
struct EditOut {
    recipe: RecipeDto,
    /// Unix seconds of the last save; `null` when the photo has never been edited.
    updated_at: Option<u64>,
}

async fn get_edit(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
) -> AppResult<Json<EditOut>> {
    let (_, asset) = state.photo(&library, &asset)?;
    Ok(Json(match state.store.get(&library, &asset).await? {
        Some(file) => EditOut {
            recipe: file.recipe,
            updated_at: Some(file.updated_at),
        },
        None => EditOut {
            recipe: RecipeDto::default(),
            updated_at: None,
        },
    }))
}

#[derive(Deserialize)]
struct PutEdit {
    recipe: RecipeDto,
    /// File name, stored in the sidecar for humans. Optional.
    name: Option<String>,
}

async fn put_edit(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
    Json(body): Json<PutEdit>,
) -> AppResult<Json<EditOut>> {
    let (lib, asset) = state.photo(&library, &asset)?;
    lib.ensure_exists(&asset).await?;
    let name = body.name.unwrap_or_else(|| asset.clone());
    let file = state
        .store
        .put(&library, &asset, &name, &body.recipe)
        .await?;
    Ok(Json(EditOut {
        recipe: file.recipe,
        updated_at: Some(file.updated_at),
    }))
}

async fn delete_edit(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    let (_, asset) = state.photo(&library, &asset)?;
    state.store.delete(&library, &asset).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct PreviewQuery {
    max_size: Option<u32>,
}

/// Renders `recipe` (the request body) on the cached working copy and returns a JPEG.
/// `X-Shady-Width` / `X-Shady-Height` carry its size so clients can lay out overlays.
async fn preview(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
    Query(q): Query<PreviewQuery>,
    Json(recipe): Json<RecipeDto>,
) -> AppResult<Response> {
    let (lib, asset) = state.photo(&library, &asset)?;
    let source = state.working_copy(lib, &asset).await?;
    let recipe = Recipe::from(&recipe);
    let options = RenderOptions {
        max_size: Some(q.max_size.unwrap_or(DEFAULT_PREVIEW).clamp(64, 4096)),
        threads: state.render_threads,
    };
    let (bytes, width, height) = state
        .heavy(move || {
            let out = render(&source, &recipe, &options);
            imaging::encode(&out, Format::Jpeg, 85).map(|b| (b, out.width(), out.height()))
        })
        .await??;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (WIDTH_HEADER, width.to_string()),
            (HEIGHT_HEADER, height.to_string()),
        ],
        bytes,
    )
        .into_response())
}

const WIDTH_HEADER: header::HeaderName = header::HeaderName::from_static("x-shady-width");
const HEIGHT_HEADER: header::HeaderName = header::HeaderName::from_static("x-shady-height");

#[derive(Deserialize)]
struct ExportRequest {
    /// Edits to apply. Defaults to the saved edit, or none.
    recipe: Option<RecipeDto>,
    #[serde(default)]
    format: Format,
    /// JPEG quality, 1..=100. Default 92.
    quality: Option<u8>,
}

/// Renders at full resolution and returns the file as a download. The original is untouched.
async fn export(
    State(state): AppStateRef,
    Path((library, asset)): Path<(String, String)>,
    Json(body): Json<ExportRequest>,
) -> AppResult<Response> {
    let (lib, asset) = state.photo(&library, &asset)?;
    let recipe = match body.recipe {
        Some(r) => r,
        None => state
            .store
            .get(&library, &asset)
            .await?
            .map(|f| f.recipe)
            .unwrap_or_default(),
    };
    let recipe = Recipe::from(&recipe);
    let format = body.format;
    let quality = body.quality.unwrap_or(92);
    let options = RenderOptions {
        max_size: None,
        threads: state.render_threads,
    };
    let (bytes, name) = state
        .with_original(lib, &asset, move |source| {
            let out = render(&source, &recipe, &options);
            imaging::encode(&out, format, quality)
        })
        .await?;

    let file_name = export_name(&name, format);
    let bytes = bytes?;
    Ok((
        [
            (header::CONTENT_TYPE, format.content_type().to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file_name}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

/// `IMG_1.HEIC` -> `IMG_1-edit.jpg`, restricted to characters safe in a header.
fn export_name(original: &str, format: Format) -> String {
    let base = original.rsplit('/').next().unwrap_or(original);
    let stem = base.rsplit_once('.').map_or(base, |(s, _)| s);
    let safe: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_ .()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = if safe.trim().is_empty() {
        "photo".to_string()
    } else {
        safe
    };
    format!("{safe}-edit.{}", format.extension())
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use tower::ServiceExt;

    use super::*;
    use crate::config::{Config, LibraryConfig};
    use crate::error::AppError;

    #[test]
    fn export_names_are_header_safe() {
        assert_eq!(export_name("IMG_1.HEIC", Format::Jpeg), "IMG_1-edit.jpg");
        assert_eq!(export_name("a/b/c.png", Format::Png), "c-edit.png");
        assert_eq!(
            export_name("évé\"x\".jpg", Format::Webp),
            "_v__x_-edit.webp"
        );
        assert_eq!(export_name("", Format::Tiff), "photo-edit.tif");
    }

    /// The status of `GET uri` on a server with this configuration.
    async fn status(server: ServerConfig, uri: &str, headers: &[(&str, &str)]) -> StatusCode {
        let config = Config {
            server,
            libraries: vec![LibraryConfig::Folder {
                id: "p".into(),
                name: None,
                path: "/nonexistent".into(),
            }],
        };
        let state = Arc::new(AppState::new(&config).unwrap());
        let mut request = Request::builder().uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        let app = router(state, &config.server);
        app.oneshot(request).await.unwrap().status()
    }

    #[tokio::test]
    async fn token_is_accepted_in_the_header_and_percent_encoded_in_the_query() {
        let server = || ServerConfig {
            auth_token: "ab+c/d= e".into(),
            ..ServerConfig::default()
        };
        let libs = "/api/libraries";
        let host = ("host", "photos.example.com");
        assert_eq!(
            status(server(), libs, &[host]).await,
            StatusCode::UNAUTHORIZED
        );
        let good = ("authorization", "Bearer ab+c/d= e");
        assert_eq!(status(server(), libs, &[host, good]).await, StatusCode::OK);
        let bad = ("authorization", "Bearer nope");
        assert_eq!(
            status(server(), libs, &[host, bad]).await,
            StatusCode::UNAUTHORIZED
        );
        // The way the app encodes it.
        let uri = "/api/libraries?token=ab%2Bc%2Fd%3D+e";
        assert_eq!(status(server(), uri, &[host]).await, StatusCode::OK);
        assert_eq!(
            status(server(), "/api/health", &[host]).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn a_server_without_a_token_refuses_unknown_host_names() {
        let server = || ServerConfig {
            allowed_hosts: vec!["photos.example.com".into()],
            ..ServerConfig::default()
        };
        let libs = "/api/libraries";
        for host in [
            "localhost:8080",
            "192.168.1.10:8080",
            "[::1]:8080",
            "nas.local:8080",
            "photos.example.com",
        ] {
            let got = status(server(), libs, &[("host", host)]).await;
            assert_eq!(got, StatusCode::OK, "{host}");
        }
        for uri in [libs, "/api/health"] {
            let got = status(server(), uri, &[("host", "evil.example")]).await;
            assert_eq!(got, StatusCode::FORBIDDEN, "{uri}");
        }
        assert_eq!(status(server(), libs, &[]).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn every_response_has_the_security_headers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("index.html"), "<html></html>").unwrap();
        let config = Config {
            server: ServerConfig {
                data_dir: dir.path().join("data"),
                web_dir: dir.path().into(),
                auth_token: "secret".into(),
                ..ServerConfig::default()
            },
            libraries: Vec::new(),
        };
        let state = Arc::new(AppState::new(&config).unwrap());
        let app = router(state, &config.server);
        for (uri, status) in [
            ("/", StatusCode::OK),
            ("/api/health", StatusCode::OK),
            ("/api/libraries", StatusCode::UNAUTHORIZED),
            (
                "/api/libraries/x/assets?token=secret",
                StatusCode::NOT_FOUND,
            ),
        ] {
            let request = Request::builder().uri(uri).header("host", "localhost");
            let request = request.body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status, "{uri}");
            for (name, value) in SECURITY_HEADERS {
                let sent = response.headers().get_all(&name);
                assert_eq!(sent.iter().collect::<Vec<_>>(), [value], "{uri} {name}");
            }
        }
    }

    #[tokio::test]
    async fn saves_no_edit_for_a_photo_that_does_not_exist() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.jpg"), b"x").unwrap();
        let data_dir = dir.path().join("data");
        let config = Config {
            server: ServerConfig {
                data_dir: data_dir.clone(),
                ..ServerConfig::default()
            },
            libraries: vec![LibraryConfig::Folder {
                id: "p".into(),
                name: None,
                path: dir.path().into(),
            }],
        };
        let state = Arc::new(AppState::new(&config).unwrap());
        let save = |asset: &str| {
            let body = PutEdit {
                recipe: RecipeDto::default(),
                name: None,
            };
            let path = Path(("p".to_string(), asset.to_string()));
            put_edit(State(state.clone()), path, Json(body))
        };
        // Base64 of `b.jpg` and `a.jpg`.
        assert!(matches!(save("Yi5qcGc").await, Err(AppError::NotFound(_))));
        assert!(!data_dir.join("edits").exists());
        assert!(save("YS5qcGc").await.is_ok());
        assert!(data_dir.join("edits/p").exists());
    }

    #[tokio::test]
    async fn an_immich_photo_has_one_edit_however_its_id_is_spelled() {
        const UPPER: &str = "8F1C2A3E-1111-4C2D-9E0F-123456789ABC";
        let lower = UPPER.to_ascii_lowercase();
        let info = json!({ "id": UPPER, "originalFileName": "a.jpg" });
        let page = json!({ "assets": { "items": [info], "nextPage": null } });
        let immich = Router::new()
            .route("/api/assets/{id}", get(|| async { Json(info) }))
            .route("/api/search/metadata", post(|| async { Json(page) }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, immich).await });

        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            server: ServerConfig {
                data_dir: dir.path().into(),
                ..ServerConfig::default()
            },
            libraries: vec![LibraryConfig::Immich {
                id: "i".into(),
                name: None,
                url,
                api_key: Some("k".into()),
                api_key_env: None,
            }],
        };
        let state = State(Arc::new(AppState::new(&config).unwrap()));
        let path = |asset: &str| Path(("i".to_string(), asset.to_string()));
        for id in [UPPER, &lower] {
            let body = PutEdit {
                recipe: RecipeDto::default(),
                name: None,
            };
            let saved = put_edit(state.clone(), path(id), Json(body)).await;
            assert!(saved.is_ok(), "{id}");
        }
        let files = std::fs::read_dir(dir.path().join("edits/i")).unwrap();
        assert_eq!(files.count(), 1);
        for id in [UPPER, &lower] {
            let edit = get_edit(state.clone(), path(id)).await.unwrap();
            assert!(edit.updated_at.is_some(), "{id}");
        }

        let query = Query(ListQuery {
            cursor: None,
            limit: None,
        });
        let list = list_assets(state.clone(), Path("i".into()), query).await;
        let listed = &list.unwrap().0.assets[0];
        assert_eq!((&listed.info.id, listed.edited), (&lower, true));

        delete_edit(state.clone(), path(UPPER)).await.unwrap();
        let edit = get_edit(state, path(&lower)).await.unwrap();
        assert!(edit.updated_at.is_none());
    }
}
