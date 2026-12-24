# Shady 16

Self-hosted, non-destructive photo editor (a lightweight Lightroom). Rust server and image core, Flutter client for web, Android and iOS. Read `docs/architecture.md` before larger changes.

## Layout

- `core/`: image pipeline, pure Rust, no dependencies. See `core/CLAUDE.md`.
- `server/`: API, library adapters, edit storage. See `server/CLAUDE.md`.
- `app/`: Flutter UI. See `app/CLAUDE.md`.
- `docs/`: user and developer docs.

## Non-negotiables

1. **Never modify originals.** Library adapters are read-only; edits live only in `data_dir` sidecars.
2. **The edit format is a contract** (`docs/edit-format.md`): add fields with "no change" defaults; never rename, remove or repurpose.
3. **`core` stays dependency-free and does no I/O.**
4. Keep the product simple: fewer controls done well beats more controls.

## Workflow

- Work on a branch and open a pull request against `main`. Small, focused commits.
- Everything in the repository, its issues and its pull requests is public. Leave out links to private chats, sessions and design files, and names that only make sense there (including in branch names and commit messages). Name a branch after the change.
- Before pushing: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`; in `app/`: `flutter analyze`, `flutter test`.
- A change touching behavior updates the matching doc in the same commit.
- A new adjustment touches five places; see "Conventions" in `docs/development.md`.

## Roles

Specialized agents live in `.claude/agents/`: `ui-ux` (app), `backend` (server), `image-processing` (core). Use the one that owns the area you are changing.
