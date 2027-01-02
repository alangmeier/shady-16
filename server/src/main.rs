//! Shady 16 server entry point.
//!
//! Usage: `shady [--config PATH]` (default `shady.toml`, or `$SHADY_CONFIG`).

mod api;
mod auth;
mod client;
mod config;
mod error;
mod imaging;
mod library;
mod metadata;
mod recipe_dto;
mod state;
mod store;
mod thumbs;
mod token_limit;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("shady=info,tower_http=info")),
        )
        .init();

    let config_path = config_path()?;
    let config = Config::load(&config_path)?;
    std::fs::create_dir_all(&config.server.data_dir).with_context(|| {
        format!(
            "creating data directory {}",
            config.server.data_dir.display()
        )
    })?;

    let state = Arc::new(AppState::new(&config)?);
    for lib in &state.libraries {
        tracing::info!("library {} ({}): {}", lib.id(), lib.kind(), lib.name());
    }
    if config.server.auth_token.is_empty() && !config.server.bind.ip().is_loopback() {
        tracing::warn!(
            "no auth_token set: anyone who can reach {} can browse your libraries",
            config.server.bind
        );
    }
    if auth::is_plain_token(&config.server.auth_token) {
        tracing::warn!(
            "auth_token is stored as plain text: store its hash instead, see \"Access\" in docs/configuration.md"
        );
    }

    let app = api::router(state.clone(), &config.server);
    let listener = tokio::net::TcpListener::bind(config.server.bind)
        .await
        .with_context(|| format!("binding {}", config.server.bind))?;
    tokio::spawn(async move { state.thumbs.prune().await });
    tracing::info!("listening on http://{}", config.server.bind);
    // The client's address is for the limit on wrong tokens.
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn config_path() -> Result<PathBuf> {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (None, _) => Ok(std::env::var("SHADY_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("shady.toml"))),
        (Some("--config"), Some(path)) => Ok(path.into()),
        (Some("--version"), _) => {
            println!("shady {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        _ => bail!("usage: shady [--config PATH]"),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
