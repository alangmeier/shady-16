# Shady 16

A simple, self-hosted photo editor: a lightweight Lightroom replacement. It runs on your server and you use it from a browser.

## Shady 16 rules

- **Open source.** Shady 16 is free software under the [AGPL-3.0](LICENSE). You can read, run, change and share all of it.
- **Simple to understand.** Every control does one clear thing, and new features join only when they can be just as easy to follow.
- **Non-destructive.** Shady 16 **never modifies your photos**. Edits are stored as small JSON sidecar files in Shady 16's own data folder, and an edited file only exists when you export one.

## Features

- **Light:** exposure, contrast, highlights, shadows, whites, blacks
- **Color:** temperature, tint, vibrance, saturation
- **Detail:** sharpness and radius
- **Crop & rotate:** free or fixed-aspect crop, 90° rotation, flips, straighten
- **Camera RAW** (CR2, CR3, NEF, ARW, DNG, RAF, ORF, RW2 and more), decoded on the server
- **Export** to JPEG, PNG, WebP (lossless) or TIFF at full resolution, with the photo's EXIF metadata
- Undo/redo and autosave; hold the photo to compare with the original; reset any slider on its own
- One interface that adapts to desktop and phone
- **Libraries** (read-only): a folder on the server, and [Immich](https://immich.app)

## Quick start (Docker)

```sh
mkdir shady-16 && cd shady-16
curl -LO https://github.com/alangmeier/shady-16/releases/latest/download/compose.yaml
mkdir -p photos            # or point the volume in compose.yaml at your photos
docker compose up -d
```

With Podman or on a system with SELinux (Fedora, RHEL), see the [Docker notes](docs/configuration.md#docker-notes) first.

Open <http://localhost:8080>. Configuration lives in `compose.yaml`; for Immich or several libraries, mount a `shady.toml` (see [configuration](docs/configuration.md)).

The downloaded `compose.yaml` is pinned to its release. Set `SHADY_VERSION` (for example in a `.env` next to it) to choose another, such as `0.1` to follow patches. Upgrade with `docker compose pull && docker compose up -d`. To build the image from a checkout instead, use `docker compose -f compose.yaml -f compose.build.yaml up -d --build`.

> **Security:** Shady 16 has no user accounts. Set [`SHADY_AUTH_TOKEN`](docs/configuration.md#access) whenever anyone other than you can reach the port, and [put it behind HTTPS](docs/configuration.md#https) before you use it over the internet.

## From source

Requirements: Rust (stable) and Flutter (stable).

```sh
cd app && flutter pub get && flutter build web --no-web-resources-cdn && cd ..
cp shady.example.toml shady.toml        # edit the [[library]] entries
SHADY_WEB_DIR=app/build/web cargo run --release -p shady-server
```

## Mobile apps

Android and iOS apps are planned for v1.0. The Flutter app in `app/` already targets both; you can build it yourself (see [development](docs/development.md)) and enter your server address and token on first launch.

## Documentation

Read it on [docs.shady-16.com](https://docs.shady-16.com), where you can choose your version, or here as it is for the next release:

| | |
|---|---|
| [Configuration](docs/configuration.md) | config file, environment variables, libraries |
| [Architecture](docs/architecture.md) | how it works inside, with diagrams; design decisions |
| [Edit format](docs/edit-format.md) | the sidecar JSON, the stable contract |
| [API](docs/api.md) | HTTP endpoints used by the apps |
| [Development](docs/development.md) | building, testing, conventions, roadmap |

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; everyone follows the [code of conduct](CODE_OF_CONDUCT.md). Report security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

[AGPL-3.0](LICENSE)
