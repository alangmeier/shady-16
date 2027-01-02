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
    #[error("Unsupported image: {0}")]
    UnsupportedImage(String),
    #[error("The server is busy. Try again in a moment.")]
    Busy,
    /// A library that can't be read.
    #[error("{problem} {detail}")]
    Upstream {
        problem: &'static str,
        detail: String,
    },
    /// Edit files that can't be read or written.
    #[error("{problem} {detail}")]
    Storage {
        problem: &'static str,
        detail: String,
    },
    /// An edit file this version is too old for. The text is the detail.
    #[error("edit from a newer version: {0}")]
    NewerEdit(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

const CHECK_LOGS: &str = "Check the server logs or contact your server's administrator.";

impl AppError {
    /// A library that can't be read. Clients see `problem`, one full sentence. Only the log has
    /// `detail`, which may hold paths, addresses and upstream bodies.
    pub fn upstream(problem: &'static str, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self::Upstream { problem, detail }
    }

    /// Edit files that can't be read or written; see [`upstream`](Self::upstream).
    pub fn storage(problem: &'static str, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self::Storage { problem, detail }
    }

    /// What went wrong, without file paths, internal addresses, settings or upstream bodies.
    fn client_message(&self) -> String {
        match self {
            Self::Upstream { problem, .. } | Self::Storage { problem, .. } => {
                format!("{problem} {CHECK_LOGS}")
            }
            Self::Internal(_) => format!("Internal server error. {CHECK_LOGS}"),
            Self::NewerEdit(_) => "The saved edit of this photo can't be opened: it was made with \
                 a newer version of Shady 16 than this server runs. Update the server to open it."
                .into(),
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
            Self::Upstream { .. } => StatusCode::BAD_GATEWAY,
            Self::Storage { .. } | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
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

pub type AppResult<T> = Result<T, AppError>;
