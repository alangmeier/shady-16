//! What goes wrong in a library or the data directory is told in full to the server's log only.
//! Runs the binary, because the log is global.

use std::io::{BufRead, BufReader, Read};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use reqwest::{Client, StatusCode};
use serde_json::{json, Value};

/// A running server with its default log filter.
struct Server {
    process: Child,
    log: BufReader<ChildStdout>,
    libraries: String,
}

impl Server {
    fn start(dir: &Path, libraries: &str) -> Self {
        let config = dir.join("shady.toml");
        std::fs::write(&config, libraries).unwrap();
        let bind = unused_address();
        let mut process = Command::new(env!("CARGO_BIN_EXE_shady"))
            .env_clear()
            .env("NO_COLOR", "1")
            .env("SHADY_CONFIG", config)
            .env("SHADY_BIND", bind.to_string())
            .env("SHADY_DATA_DIR", dir.join("data"))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut log = BufReader::new(process.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("listening on") {
            line.clear();
            assert_ne!(log.read_line(&mut line).unwrap(), 0, "the server stopped");
        }
        Self {
            process,
            log,
            libraries: format!("http://{bind}/api/libraries"),
        }
    }

    /// The status and error message of `GET /api/libraries{path}`.
    async fn error(&self, path: &str) -> (StatusCode, String) {
        let url = format!("{}{path}", self.libraries);
        let response = client().get(url).send().await.unwrap();
        let status = response.status();
        let body: Value = response.json().await.unwrap();
        (status, body["error"].as_str().unwrap().to_string())
    }

    /// Stops the server and returns what it logged since it started listening.
    fn stop(mut self) -> String {
        self.process.kill().unwrap();
        self.process.wait().unwrap();
        let mut log = String::new();
        self.log.read_to_string(&mut log).unwrap();
        log
    }
}

/// Also when a test fails: a server left running would keep the test run from ending.
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn client() -> Client {
    Client::builder().no_proxy().build().unwrap()
}

fn unused_address() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}

/// The whole message for a problem that the server's log tells more about.
fn see_logs(problem: &str) -> String {
    format!("{problem} Check the server logs or contact your server's administrator.")
}

#[tokio::test]
async fn an_unreadable_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("secret-folder");
    let server = Server::start(
        dir.path(),
        &format!("[[library]]\nkind = \"folder\"\nid = \"p\"\npath = {folder:?}"),
    );
    // Base64 of `a.jpg`.
    for path in ["/p/assets", "/p/assets/YS5qcGc/thumbnail"] {
        let error = server.error(path).await;
        assert_eq!(
            error,
            (
                StatusCode::BAD_GATEWAY,
                see_logs("The folder of this library was not found.")
            )
        );
    }
    let log = server.stop();
    let folder = folder.to_str().unwrap();
    assert_eq!(log.matches(folder).count(), 2, "{log}");
}

#[tokio::test]
async fn an_unreachable_immich() {
    let dir = tempfile::tempdir().unwrap();
    let immich = unused_address();
    let server = Server::start(
        dir.path(),
        &format!(
            "[[library]]\nkind = \"immich\"\nid = \"i\"\nurl = \"http://{immich}\"\napi_key = \"secret-key\""
        ),
    );
    for path in ["/i/assets", "/i/assets/8f1c2a3e/thumbnail"] {
        let error = server.error(path).await;
        assert_eq!(
            error,
            (
                StatusCode::BAD_GATEWAY,
                see_logs("The server can't connect to Immich.")
            )
        );
    }
    let log = server.stop();
    assert!(log.contains(&immich.to_string()), "{log}");
    assert!(log.contains("refused"), "the cause is missing: {log}");
    assert!(!log.contains("secret-key"), "{log}");
}

#[tokio::test]
async fn an_unreadable_edit() {
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    std::fs::create_dir(&photos).unwrap();
    std::fs::write(photos.join("a.jpg"), b"x").unwrap();
    let server = Server::start(
        dir.path(),
        &format!("[[library]]\nkind = \"folder\"\nid = \"p\"\npath = {photos:?}"),
    );
    let edit = "/p/assets/YS5qcGc/edit";
    let saved = client()
        .put(format!("{}{edit}", server.libraries))
        .json(&json!({ "recipe": {} }))
        .send()
        .await
        .unwrap();
    assert!(saved.status().is_success());
    let edits = dir.path().join("data/edits/p");
    let sidecar = std::fs::read_dir(edits).unwrap().next().unwrap().unwrap();
    // A newer version may have changed everything but these two.
    let newer = json!({ "format": "shady-edit", "version": 99 });
    std::fs::write(sidecar.path(), newer.to_string()).unwrap();

    let message =
        "The saved edit of this photo can't be opened: it was made with a newer version of \
                   Shady 16 than this server runs. Update the server to open it.";
    let error = server.error(edit).await;
    assert_eq!(error, (StatusCode::BAD_REQUEST, message.into()));

    std::fs::write(sidecar.path(), "{").unwrap();
    let message = see_logs("The saved edit of this photo is damaged and can't be read.");
    let error = server.error(edit).await;
    assert_eq!(error, (StatusCode::INTERNAL_SERVER_ERROR, message));
    let log = server.stop();
    let path = sidecar.path();
    assert_eq!(log.matches(path.to_str().unwrap()).count(), 2, "{log}");
    assert!(log.contains("v99"), "{log}");
}

#[tokio::test]
async fn an_edit_that_cannot_be_written() {
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    std::fs::create_dir(&photos).unwrap();
    std::fs::write(photos.join("a.jpg"), b"x").unwrap();
    let server = Server::start(
        dir.path(),
        &format!("[[library]]\nkind = \"folder\"\nid = \"p\"\npath = {photos:?}"),
    );
    // A file where the folder for edits should be.
    let edits = dir.path().join("data/edits");
    std::fs::write(&edits, b"").unwrap();
    let response = client()
        .put(format!("{}/p/assets/YS5qcGc/edit", server.libraries))
        .json(&json!({ "recipe": {} }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body: Value = response.json().await.unwrap();
    let message = see_logs("The server can't write to its data directory.");
    assert_eq!(body["error"], message);
    let log = server.stop();
    assert!(log.contains(edits.to_str().unwrap()), "{log}");
}
