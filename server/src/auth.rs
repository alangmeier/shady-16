//! Who may use the API: the shared token, and the `Host` check that protects a server without one.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use axum::extract::{ConnectInfo, Query, Request, State};
use axum::http::uri::Authority;
use axum::http::{header, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::client::TrustedProxies;
use crate::config::ServerConfig;
use crate::token_limit::TokenLimit;

/// Starts an `auth_token` that is the hash of the token instead of the token itself.
const HASH_PREFIX: &str = "sha256:";

/// The SHA-256 hash of the token clients must send.
///
/// A fast hash is enough for a long random token, which can't be guessed from it. A slow password
/// hash would have to run for every image request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenHash([u8; 32]);

impl TokenHash {
    /// Reads a non-empty `auth_token`: `sha256:` and 64 hex digits, or a plain token.
    /// Errors don't repeat the value, because they end up in the log.
    pub fn from_setting(setting: &str) -> Result<Self> {
        let Some(hex) = setting.strip_prefix(HASH_PREFIX) else {
            return Ok(Self::of(setting));
        };
        let Some(hash) = parse_hex(hex) else {
            bail!("auth_token starts with \"{HASH_PREFIX}\", so 64 hex digits must follow");
        };
        // Would let in everyone who sends no token.
        if hash == Self::of("") {
            bail!("auth_token is the hash of an empty token");
        }
        Ok(hash)
    }

    fn of(token: &str) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
    }

    fn matches(&self, token: &str) -> bool {
        constant_time_eq(&Self::of(token).0, &self.0)
    }
}

fn parse_hex(hex: &str) -> Option<TokenHash> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut hash = [0; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(TokenHash(hash))
}

/// Whether `auth_token` holds the token itself, readable by anyone who sees the configuration.
pub fn is_plain_token(setting: &str) -> bool {
    !setting.is_empty() && !setting.starts_with(HASH_PREFIX)
}

/// How requests are let in. Decided once at startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    /// Clients must send the token with this hash.
    Token(TokenHash),
    /// No token. Only these host names, local names and IP addresses are answered, so a website
    /// can't reach the server through a visitor's browser (DNS rebinding).
    Open { allowed_hosts: Vec<String> },
}

impl Access {
    pub fn from_config(config: &ServerConfig) -> Result<Self> {
        Ok(if config.auth_token.is_empty() {
            Self::Open {
                allowed_hosts: config.allowed_hosts.clone(),
            }
        } else {
            Self::Token(TokenHash::from_setting(&config.auth_token)?)
        })
    }

    pub fn needs_token(&self) -> bool {
        matches!(self, Self::Token(_))
    }
}

/// What `require_token` needs to judge a request.
pub struct TokenCheck {
    access: Arc<Access>,
    trusted_proxies: TrustedProxies,
    limit: TokenLimit,
}

impl TokenCheck {
    pub fn new(access: Arc<Access>, config: &ServerConfig) -> Self {
        Self {
            access,
            trusted_proxies: config.trusted_proxies.clone(),
            limit: TokenLimit::default(),
        }
    }
}

/// Accepts `Authorization: Bearer <token>` or a `token` query parameter (for image URLs).
pub async fn require_token(
    State(check): State<Arc<TokenCheck>>,
    request: Request,
    next: Next,
) -> Response {
    let Access::Token(expected) = check.access.as_ref() else {
        return next.run(request).await;
    };
    let from_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let given = from_header
        .or_else(|| token_from_query(request.uri()))
        .unwrap_or_default();
    let correct = expected.matches(&given);
    // No token is no guess: clients ask without one to find out that they need it.
    if !given.is_empty() {
        let client = client_address(&request, &check.trusted_proxies);
        if let Err(wait) = check.limit.judge(client, correct, Instant::now()) {
            return too_many_wrong_tokens(wait);
        }
    }
    if correct {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or wrong token" })),
        )
            .into_response()
    }
}

/// Without a known peer, all clients count as one, which is the safe side.
fn client_address(request: &Request, trusted: &TrustedProxies) -> IpAddr {
    let peer = request.extensions().get::<ConnectInfo<SocketAddr>>();
    let peer = peer.map_or(Ipv4Addr::UNSPECIFIED.into(), |ConnectInfo(a)| a.ip());
    trusted.client_address(peer, request.headers())
}

fn too_many_wrong_tokens(wait: Duration) -> Response {
    // Rounded up, so that a client that waits this long isn't refused again.
    let seconds = wait.as_nanos().div_ceil(1_000_000_000).max(1);
    let unit = if seconds == 1 { "second" } else { "seconds" };
    let message = format!("Too many wrong tokens. Try again in {seconds} {unit}.");
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, seconds.to_string())],
        Json(json!({ "error": message })),
    )
        .into_response()
}

/// The percent-decoded `token` parameter.
fn token_from_query(uri: &Uri) -> Option<String> {
    #[derive(Deserialize)]
    struct TokenQuery {
        token: Option<String>,
    }
    Query::<TokenQuery>::try_from_uri(uri).ok()?.0.token
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// On a server without a token, refuses requests addressed to a name it doesn't know.
pub async fn check_host(
    State(access): State<Arc<Access>>,
    request: Request,
    next: Next,
) -> Response {
    let Access::Open { allowed_hosts } = access.as_ref() else {
        return next.run(request).await;
    };
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<Authority>().ok())
        .or_else(|| request.uri().authority().cloned());
    let host = host.as_ref().map_or("", Authority::host);
    if is_known_host(host, allowed_hosts) {
        return next.run(request).await;
    }
    tracing::warn!("refused a request for the unknown host name {host:?}");
    (
        StatusCode::FORBIDDEN,
        Json(json!({
            "error": "this address is not allowed; set an access token, or add the host name to allowed_hosts"
        })),
    )
        .into_response()
}

/// Local names and IP addresses can't belong to a website, so only public names need listing.
fn is_known_host(host: &str, allowed: &[String]) -> bool {
    const LOCAL_SUFFIXES: [&str; 6] = [
        ".localhost",
        ".local",
        ".lan",
        ".home",
        ".home.arpa",
        ".internal",
    ];
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let ip = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return false;
    }
    ip.parse::<IpAddr>().is_ok()
        || !host.contains('.')
        || LOCAL_SUFFIXES.iter().any(|s| host.ends_with(s))
        || allowed.iter().any(|a| a.eq_ignore_ascii_case(&host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_is_optional() {
        let open = ServerConfig::default();
        assert!(!Access::from_config(&open).unwrap().needs_token());
        let closed = ServerConfig {
            auth_token: "mine".into(),
            ..ServerConfig::default()
        };
        assert!(Access::from_config(&closed).unwrap().needs_token());
    }

    /// The hash of `abc`, from the SHA-256 standard.
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn the_token_can_be_set_plain_or_hashed() {
        for setting in [
            "abc".to_string(),
            format!("sha256:{ABC}"),
            format!("sha256:{}", ABC.to_uppercase()),
        ] {
            let hash = TokenHash::from_setting(&setting).unwrap();
            assert!(hash.matches("abc"), "{setting}");
            // Neither the hash nor the whole setting gets anyone in.
            for wrong in ["", "abd", ABC, &format!("sha256:{ABC}")] {
                assert!(!hash.matches(wrong), "{setting}, {wrong}");
            }
        }
    }

    #[test]
    fn a_broken_hash_is_refused_and_not_repeated() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        for hash in [
            "",
            "secret",
            &ABC[1..],
            &format!("{ABC}  -"),
            &format!("+{}", &ABC[1..]),
            &"é".repeat(32),
            empty,
        ] {
            let error = TokenHash::from_setting(&format!("sha256:{hash}")).unwrap_err();
            assert!(
                hash.is_empty() || !error.to_string().contains(hash),
                "{error}"
            );
        }
    }

    #[test]
    fn plain_tokens_are_recognized() {
        assert!(is_plain_token("abc"));
        assert!(!is_plain_token(""));
        assert!(!is_plain_token(&format!("sha256:{ABC}")));
    }

    #[test]
    fn known_hosts() {
        let allowed = vec!["photos.example.com".to_string()];
        for ok in [
            "localhost",
            "LOCALHOST",
            "localhost.",
            "192.168.1.10",
            "[::1]",
            "nas",
            "nas.local",
            "Photos.Home",
            "nas.home.arpa.",
            "Photos.Example.com",
        ] {
            assert!(is_known_host(ok, &allowed), "{ok}");
        }
        for bad in [
            "",
            "evil.example",
            "localhost.evil.example",
            "192.168.1.10.evil.example",
            "x.photos.example.com",
            "nas.local.evil.example",
            "evillocal.example",
            ".",
        ] {
            assert!(!is_known_host(bad, &allowed), "{bad}");
        }
    }

    #[test]
    fn token_comparison() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"ab", b"abc"));
    }

    #[test]
    fn query_token_is_percent_decoded() {
        for (uri, token) in [
            ("/t?token=ab%2Bc%2Fd%3D+e", Some("ab+c/d= e")),
            ("/t?size=1&token=ab%2Bc%2Fd%3D%20e", Some("ab+c/d= e")),
            ("/t?token=plain", Some("plain")),
            ("/t?xtoken=plain", None),
            ("/t", None),
        ] {
            assert_eq!(
                token_from_query(&uri.parse().unwrap()).as_deref(),
                token,
                "{uri}"
            );
        }
    }
}
