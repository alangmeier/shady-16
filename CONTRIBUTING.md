# Contributing to Shady 16

Thanks for helping. Shady 16 is a small, self-hosted, non-destructive photo editor, and it stays that way on purpose: **fewer controls, done well**.

## Before you start

- **Bugs:** open a [bug report](https://github.com/alangmeier/shady-16/issues/new?template=bug_report.yml).
- **Ideas:** open a [feature request](https://github.com/alangmeier/shady-16/issues/new?template=feature_request.yml) first, before writing code. Check the [milestones](https://github.com/alangmeier/shady-16/milestones) to see what is planned.
- **Visible UI changes** start with a proposal in an issue (what changes, a sketch or screenshot) and are agreed there before code.
- **Security problems** are never reported in public. See [SECURITY.md](SECURITY.md).
- Small fixes (typos, docs, obvious bugs) can go straight to a pull request.

## Setup and checks

[docs/development.md](docs/development.md) covers building, running and testing. Before you open a pull request, run:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --all
cd app && flutter analyze && flutter test
```

Use the Flutter version pinned in `.github/workflows/ci.yml`; `app/pubspec.lock` depends on it.

## Pull requests

1. Fork the repo and create a branch from `main`.
2. Keep each pull request to one focused change, in small commits with clear messages.
3. A change to behavior updates the matching doc in the same pull request.
4. Open the pull request and fill in the [template](.github/pull_request_template.md). Link the issue it closes.
5. CI (`rust`, `app`, `docs-site`) must be green before review.

## Rules that are not up for debate

1. **Never modify originals.** Library adapters are read-only. Edits live only in Shady 16's own data folder.
2. **The edit format is a contract** ([docs/edit-format.md](docs/edit-format.md)). Add fields with "no change" defaults; never rename, remove or repurpose one.
3. **`core` stays dependency-free and does no I/O.**
4. **Keep the product simple.** A new control has to earn its place.

A new adjustment touches several places; see "Conventions" in [docs/development.md](docs/development.md).

## Reviews

- The maintainer reviews every pull request and aims to give a first response within a week.
- Expect questions and change requests; they're normal, not a rejection.
- A pull request may be closed if it goes against the rules above, duplicates other work, adds a visible UI change that wasn't agreed in an issue, or gets no reply to review comments for 30 days. You're welcome to reopen it later.

## Licensing of contributions

Shady 16 is licensed under the [GNU AGPL-3.0-only](LICENSE). By submitting a contribution, you agree that it is licensed under the same license (inbound = outbound), and that you have the right to submit it.

## Code of conduct

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
