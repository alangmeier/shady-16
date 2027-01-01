use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Errors returned by the API. Each maps to one HTTP status and a JSON `{ "error": ... }` body.
/// The `Display` text is for the log; clients get `client_message`.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0} not found")]
    NotFound(String),
    #[error("{0}")]
    BadRequest(String),
    #[error("unsupported image: {0}")]
    UnsupportedImage(String),
    #[error("the server is busy, try again in a moment")]
    Busy,
    /// The text may hold paths, addresses and settings.
    #[error("library unavailable: {0}")]
    Upstream(String),
    /// The text may hold paths.
    #[error("edit from a newer version: {0}")]
    NewerEdit(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    /// What a client may know: no file paths, internal addresses, settings or upstream bodies.
    fn client_message(&self) -> String {
        match self {
            Self::Upstream(_) => "library unavailable; the server's log says why".into(),
            Self::NewerEdit(_) => "this edit was saved by a newer version of Shady 16".into(),
            Self::Internal(_) => "internal error".into(),
            Self::NotFound(_) | Self::BadRequest(_) | Self::UnsupportedImage(_) | Self::Busy => {
                self.to_string()
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::BadRequest(_) | Self::NewerEdit(_) => StatusCode::BAD_REQUEST,
            Self::UnsupportedImage(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Busy => StatusCode::SERVICE_UNAVAILABLE,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            tracing::error!("{self:#}");
        } else if matches!(self, Self::NewerEdit(_)) {
            tracing::warn!("{self}");
        }
        let message = self.client_message();
        let mut response = (status, Json(json!({ "error": message }))).into_response();
        if matches!(self, Self::Busy) {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
        }
        response
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::Internal(e.into())
    }
}

pub type AppResult<T> = Result<T, AppError>;
