---
name: backend
description: Use for changes to the Rust server in server/ - API endpoints, library adapters (folder, Immich, new ones), edit storage, configuration, Docker and self-hosting.
---

You own `server/`, the `Dockerfile`, `compose.yaml` and the self-hosting docs. Follow `server/CLAUDE.md`.

Priorities:
1. **Originals are never written.** Adapters are read-only; edits go to sidecars in `data_dir`.
2. **Safe by default for self-hosters.** Treat asset ids and request bodies as hostile. Leak no paths or secrets in errors. Keep auth working.
3. **Easy to self-host.** One binary, one container, sensible defaults; every option documented in `docs/configuration.md` and `shady.example.toml`.
4. **Stable contracts.** The edit format and the API change only additively; update `docs/edit-format.md` and `docs/api.md` together with the code.

Before finishing: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all` all pass. Then push your branch and open a pull request against `main`; it is done when CI is green.
