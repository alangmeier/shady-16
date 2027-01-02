# Development

## Layout

```
core/     shady-core: image pipeline, no dependencies
server/   shady-server: API, library adapters, edit store (binary: shady)
app/      Flutter app: web, Android, iOS
docs/     documentation
```

## Commands

```sh
# Rust
cargo test --all
cargo clippy --all-targets -- -D warnings
cargo fmt --all
cargo run -p shady-server -- --config shady.toml

# App (in app/)
flutter pub get
flutter analyze
flutter test
flutter run -d chrome     # add the dev origin to server.cors_origins
flutter build web --no-web-resources-cdn   # then SHADY_WEB_DIR=app/build/web
```

Run the server with `SHADY_PHOTOS_DIR=/some/photos cargo run -p shady-server` for a quick local setup.

## Contributing

Every change lands through a pull request: branch from `main`, open a pull request, and merge once CI is green. `main` is protected: the `rust`, `app` and `docs-site` checks must pass, and direct pushes and force-pushes are refused. Release tags are pushed as before (see [Releases](#releases)). The full guide for outside contributors is [CONTRIBUTING.md](../CONTRIBUTING.md).

## CI

`.github/workflows/ci.yml` runs on every push to `main` and every pull request: Rust format, lint and tests; Flutter analyze, tests and a web build; a Docker image build; and the docs site. The Android and iOS apps are not built in CI until they ship at v1.0.

On `v*` tags it also publishes versioned images and a GitHub Release with the web app; see [Releases](#releases).

On pushes to `main`, the image is published to the GitHub Container Registry as `ghcr.io/alangmeier/shady-16`, tagged `main` and `sha-<short commit>`. The full commit is built in and reported by `/api/health`. Deployments pull this image instead of building it (`compose.yaml`); to run a local build, add `compose.build.yaml` (see [Docker notes](configuration.md#docker-notes)). The package is public, so pulling it needs no sign-in.

Workflows get read-only rights unless a job asks for more. Actions are pinned to a commit and base images to a digest, with the version next to it, because a tag can be moved to other code.

## Dependencies

Dependabot opens one pull request a week per ecosystem (Rust, Flutter, npm, actions, Docker). Merge it once CI is green. For a manual update, use `cargo update` or `flutter pub upgrade` and commit the lockfile.

`.github/workflows/dependencies.yml` looks for known vulnerabilities and unsuitable licenses on every change and every Monday: `cargo deny check` for the server (rules in `deny.toml`), OSV for the app, `npm audit` for the docs site. When it fails:

- **Vulnerability:** update to the fixed version. If the package comes in through another one, update that one, or use `overrides` in `docs-site/package.json`.
- **No fix yet:** if Shady 16 isn't affected, add the advisory to `ignore` in `deny.toml` with the reason. Otherwise look for a replacement.
- **Unmaintained:** plan a replacement, or add it to `ignore` with the reason.
- **License:** add it to `allow` only if it can be combined with AGPL-3.0.

## Releases

### Versioning

Releases follow a `vMAJOR.MINOR.PATCH` cycle ([Semantic Versioning](https://semver.org)):

- **MAJOR** for changes that break users: the API, configuration or deployment. Edit sidecars never break (see [edit-format.md](edit-format.md)). Stays `0` until v1.0.
- **MINOR** for new features. Before v1.0, each milestone ships as a minor release (`v0.2.0` closes milestone v0.2, and so on).
- **PATCH** for fixes only, with no new features and no edit-format changes.
- Pre-releases add `-rc.N` (`v0.2.0-rc.1`) to publish a trial release before the final tag.

### Cutting a release

A release is a Git tag. To cut one:

1. Set the new version in `Cargo.toml` (`[workspace.package] version`) and `app/pubspec.yaml` (`version: X.Y.Z+N`, raising the build number `N` every release), and commit.
2. Tag the commit `vX.Y.Z`, or `vX.Y.Z-rc.N` for a pre-release, and push the tag: `git tag v0.1.0 && git push origin v0.1.0`.

CI checks that the tag matches both versions (`scripts/check-release-version.sh`) and fails before publishing anything if it doesn't. A passing tag produces:

- The image `ghcr.io/alangmeier/shady-16:X.Y.Z` (`:X.Y.Z-rc.N` for a pre-release), plus `:X.Y` and `:latest` for releases but not pre-releases.
- A GitHub Release named after the tag, with the web app as `shady-16-web-X.Y.Z.zip` and a `compose.yaml` whose image defaults to `:X.Y.Z`. Tags with a `-` suffix are published as pre-releases.

Images and release files are signed and carry a record of the workflow run that built them ([Verify a release](configuration.md#verify-a-release)).

The Android and iOS apps join the releases at v1.0 (see [Mobile apps](#mobile-apps-paused-until-v10)).

## Docs site

[docs.shady-16.com](https://docs.shady-16.com) shows the docs of each release. A menu at the top switches between them.

`docs/` is the source: plain Markdown that also reads well on GitHub. `docs-site/` is an [Astro Starlight](https://starlight.astro.build) project that builds the site from it:

- `scripts/versions.mjs` picks the releases from the Git tags: the newest patch of each minor version, without pre-releases. The latest one is at `/`, older ones are at `/v0.1/` and so on.
- `scripts/sync-docs.mjs` turns the top-level `docs/*.md` of a release into pages: it adds the title from each H1 and rewrites links (`edit-format.md` to the page, files outside `docs/` to GitHub). `docs/superpowers/` is never published. The page "Quick start" is that section of the README.
- `scripts/build.mjs` builds one site per version, each with its own search.

Diagrams are written in [D2](https://d2lang.com): `docs/diagrams/*.d2`, with the shared colors in `theme.d2`. After a change, run `npm run diagrams` in `docs-site/` and commit the `.svg` files too, because GitHub can't draw D2. CI fails if they don't match. Keep diagrams narrow enough for a phone, and describe them in the alternative text.

Add a new page to the sidebar in `docs-site/astro.config.mjs`. It appears in the versions that have it.

Work on it with Node 22 or newer:

```sh
cd docs-site
npm install
npm run dev                       # the docs on disk, without the other versions
git fetch --tags                  # the build needs the release tags
npm run build -- --unreleased     # all releases and the docs on disk
npm run preview                   # shows the build with the headers and redirects of the live site
npm test
```

CI builds it on every push and pull request and keeps `dist/` as the `docs-site` artifact for 7 days.

`.github/workflows/docs.yml` deploys it to Cloudflare after each release and when `docs-site/` changes on `main`. So a correction in `docs/` goes live with the next release, a patch release if it can't wait. The workflow takes `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` from the GitHub environment `docs`, which only `main` and `v*` tags may use. The token needs *Workers / Admin* on the account for the first deploy, which creates the Worker, and *Workers Routes / Write* on the domain. After that, *Editor* on the Worker `docs` is enough.

## Conventions

- Keep `core` dependency-free and side-effect-free. Every new adjustment needs: a field in `Recipe` with a documented range, clamping in `sanitized()`, tests (identity at default, direction of effect, no panic at the extremes), the DTO field in `server/src/recipe_dto.rs`, a row in `docs/edit-format.md`, and a `SliderSpec` in `app/lib/models/recipe.dart`.
- Library adapters are read-only. Never add a write path to a library.
- The edit format only grows; see [edit-format.md](edit-format.md).
- Update the docs in the same commit as the behavior. That includes the diagrams in [architecture.md](architecture.md): a change to a flow they show updates its diagram.
- `Cargo.lock` and `app/pubspec.lock` are committed, and CI and the Docker build refuse to change them (`--locked`, `--enforce-lockfile`). See [Dependencies](#dependencies) for updates.
- Flutter is pinned (`FLUTTER_VERSION` in `.github/workflows/ci.yml` and the `Dockerfile`), because `pubspec.lock` depends on the Flutter version. To upgrade, change both, run `flutter pub get` with that version and commit `pubspec.lock`. Use the same version locally.

## Roadmap

The roadmap is the [GitHub milestones](https://github.com/alangmeier/shady-16/milestones): each v0.x milestone ships as that minor release (see [Versioning](#versioning)), and its issues say what is planned. Ideas for later are in the milestone [After v1.0](https://github.com/alangmeier/shady-16/milestone/12).

## Mobile apps (paused until v1.0)

> **Not in progress.** The Android and iOS apps are not being developed before v1.0. v0.x releases ship the server image and the web app only, and CI does not build, test or release the mobile apps. This section is kept for reference until the work resumes in [issue #28](https://github.com/alangmeier/shady-16/issues/28).

`app/android` and `app/ios` are committed (app id `dev.shady.shady`, shown on the device as `Shady 16`). Build with `flutter build apk` or `flutter build ios` in `app/`.

Both platforms allow cleartext HTTP (`android:usesCleartextTraffic`, iOS `NSAllowsArbitraryLoads`), because self-hosted servers are often plain HTTP on a LAN or VPN address. iOS also asks for local network access (`NSLocalNetworkUsageDescription`). Keep these when regenerating platform files.

### Android signing key

Release APKs are signed with an upload key (`app/android/app/build.gradle.kts`). Nothing uses it before v1.0, when CI will read it from repository secrets. Without `app/android/key.properties`, release builds fall back to the debug key, so local `flutter build apk --release` keeps working. Create the key once, on your own machine:

```sh
keytool -genkeypair -v -keystore upload-keystore.jks -keyalg RSA -keysize 2048 \
  -validity 10000 -alias upload
```

For CI, add it as four repository secrets (Settings → Secrets and variables → Actions):

| Secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | output of `base64 -w0 upload-keystore.jks` (macOS: `base64 -i upload-keystore.jks`) |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
| `ANDROID_KEY_ALIAS` | `upload` |
| `ANDROID_KEY_PASSWORD` | the key password (the same as the keystore password unless you chose another) |

Back up the keystore and its passwords outside the repository: an app signed with a lost key can't be updated on users' devices. Never commit them (`key.properties` and `*.jks` are ignored).

To sign a local release build, put the keystore at `app/android/app/upload-keystore.jks` and create `app/android/key.properties`:

```properties
storeFile=upload-keystore.jks
storePassword=...
keyAlias=upload
keyPassword=...
```
