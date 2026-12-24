//! What a real server process writes to its log. Runs the binary, because the log is global.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const WARNING: &str = "no auth_token set";

/// Starts a server others can reach, with full logging, and returns its log up to "listening on".
fn startup_log(token: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let mut server = Command::new(env!("CARGO_BIN_EXE_shady"))
        .env_clear()
        .env("SHADY_CONFIG", dir.path().join("none.toml"))
        .env("SHADY_BIND", "0.0.0.0:0")
        .env("SHADY_PHOTOS_DIR", dir.path())
        .env("SHADY_DATA_DIR", dir.path().join("data"))
        .env("SHADY_AUTH_TOKEN", token)
        .env("RUST_LOG", "trace")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut log = String::new();
    for line in BufReader::new(server.stdout.take().unwrap()).lines() {
        log += &line.unwrap();
        log.push('\n');
        if log.contains("listening on") {
            break;
        }
    }
    server.kill().unwrap();
    server.wait().unwrap();
    assert!(log.contains("listening on"), "did not start: {log}");
    log
}

#[test]
fn warns_when_anyone_can_use_the_server() {
    assert!(startup_log("").contains(WARNING));
}

#[test]
fn never_contains_the_token() {
    let log = startup_log("do-not-log-me");
    assert!(!log.contains("do-not-log-me"), "{log}");
    assert!(!log.contains(WARNING), "{log}");
}
