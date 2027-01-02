# server (shady-server, binary `shady`)

axum + tokio. Modules: `api` (routes), `library/` (adapters), `store` (edit sidecars), `auth` (token and `Host` checks), `token_limit` (slows down wrong tokens), `client` (client address, trusted proxies), `state` (caches, thumbnails, decode), `thumbs` (thumbnail files), `imaging` (codecs), `metadata` (EXIF of exports), `recipe_dto` (stable JSON), `config`.

- **Adapters are read-only.** `Library` exposes list, original, thumbnail, fallback source and version, and nothing that writes. Add an adapter as a new module plus a variant and match arms in `library/mod.rs`.
- **Asset ids are untrusted input.** Folder ids must resolve inside the root, symlinks included; Immich ids must look like UUIDs. Keep the tests that prove this.
- CPU-heavy work (decode, render, encode) goes through `AppState::heavy` or `with_original`, which bound memory use. Never block the async runtime.
- Don't hold a `std::sync::Mutex` guard across `.await`.
- Errors: return `AppError`. Clients must learn what went wrong, but no path, address, setting or upstream body. `Upstream` and `Storage` take both: a `problem` sentence for the client and a `detail` for the log. `NewerEdit` and `Internal` have a fixed client message; use `Internal` only for what should never happen. The other variants reach clients as they are, so keep details out of them.
- The JSON edit format lives in `recipe_dto.rs` and `store.rs`, mirrored in `docs/edit-format.md` and `docs/api.md`. Change them together.
- Config: every new option needs a default, a line in `shady.example.toml` and a row in `docs/configuration.md`.
- Tests use `tempfile` for disk and never need network or a real Immich.
