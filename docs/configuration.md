# Configuration

Shady 16 reads a TOML file (default `shady.toml`, in Docker `/config/shady.toml`). Start from [`shady.example.toml`](../shady.example.toml). Environment variables override the file.

## `[server]`

| Key | Default | Env override | Meaning |
|---|---|---|---|
| `bind` | `0.0.0.0:8080` | `SHADY_BIND` | Listen address |
| `data_dir` | `data` | `SHADY_DATA_DIR` | Edits and thumbnail cache. **Back this up**: it holds your edits. |
| `web_dir` | `web` | `SHADY_WEB_DIR` | Built web app served at `/`. If missing, only the API is served. |
| `auth_token` | empty | `SHADY_AUTH_TOKEN` | `sha256:` and the hash of the token clients must send. Empty disables auth; see [Access](#access). |
| `allowed_hosts` | `[]` | `SHADY_ALLOWED_HOSTS` (comma-separated) | Public host names a server without a token answers to; see [Access](#access). |
| `trusted_proxies` | `[]` | `SHADY_TRUSTED_PROXIES` (comma-separated) | IP addresses or ranges of reverse proxies that may name the client's address; see [HTTPS](#https). |
| `preview_source_size` | `2560` | | Longest side of the in-memory working copy used for previews. Higher is sharper when zoomed, but slower. |
| `max_megapixels` | `200` | | Larger photos are refused. See [Memory](#memory). |
| `render_threads` | `0` | | How many threads one photo may be rendered with, at most `64`. `0` means one per CPU core. Lower it to keep cores free for other programs; `1` renders on a single core. The result looks the same either way. |
| `thumbnail_cache_mb` | `256` | | How much disk space all saved thumbnails may take together, in MB. One takes about 50 KB, so the default holds about 5000. An edited photo has two: the original and the latest edit. When it is full, the ones not looked at for the longest time are deleted, and made again when needed. `0` saves none. |
| `cors_origins` | `[]` | | Extra browser origins allowed to call the API (only for development). The web app that Shady 16 serves talks only to its own server. |

Other variables:

- `SHADY_CONFIG`: path of the config file.
- `SHADY_PHOTOS_DIR`: adds a folder library with id `photos`. This alone is enough to run without a file.
- `RUST_LOG`: log filter, e.g. `shady=debug`.

## Access

Shady 16 has no user accounts. The access token is optional, and none is set by default.

- **Without a token**, anyone who can reach the server can see, edit and export every photo in every library. Use this only on your own machine or a network you trust. The server says so in the log when it starts.
- **With a token** (`auth_token` or `SHADY_AUTH_TOKEN`), clients must enter it first. Set one whenever anyone else can reach the server. Use a random one of at least 16 characters.

Store only the hash of the token, so that nobody can read the token itself in the configuration. This makes a random token and its hash:

```sh
token=$(openssl rand -base64 24)
echo "Enter in the app:  $token"
echo "SHADY_AUTH_TOKEN:  sha256:$(printf %s "$token" | openssl dgst -sha256 -r | cut -d' ' -f1)"
```

Keep the token in a password manager: it can't be recovered from the hash, and the password manager can fill it in the app. Don't hash a short or reused password this way, because it can be guessed from its hash. To hash a token you already use, replace the first line with `read -rs token`, then type it and press Enter.

A plain token in `auth_token` still works, but the server warns about it in the log when it starts. The app always asks for the token, never the hash, and remembers it on the device.

Wrong tokens are limited per client address, so nobody can try them out quickly. Five are allowed at once, then one more every minute. After that, the server answers `429` until the wait is over, at most a minute, even to the right token. The message says how long, and the app counts down. Everyone who shares the address waits too, for example all devices behind the same router when they come over the internet. IPv6 addresses from the same /64 network count as one. The server logs the address when it starts to refuse it.

Without a token, the server answers only to an IP address or a local name: `localhost`, a name without a dot such as `nas`, or one ending in `.local`, `.lan`, `.home`, `.home.arpa` or `.internal`. Otherwise a website you visit could reach it through your browser. If you open it under another name, for example through a reverse proxy that handles sign-in, add that name to `allowed_hosts`.

## Libraries

Each `[[library]]` needs a unique `id` (letters, digits, `-`, `_`). The id is part of every edit's storage path, so **don't rename it** once you have edits. `name` is what the app shows.

### Folder

```toml
[[library]]
kind = "folder"
id = "photos"
name = "Photos"
path = "/photos"
```

All JPEG, PNG, WebP, TIFF and camera RAW files (CR2, CR3, NEF, ARW, DNG, RAF, ORF, RW2, PEF, SRW and other formats supported by [rawler](https://github.com/dnglab/dnglab)) under `path` (recursively), sorted by path. Hidden files and folders (names starting with a dot) are not part of the library: they are not listed and cannot be opened. Shady 16 only reads the folder, so a read-only mount is fine. New files show up within 30 seconds.

### Immich

```toml
[[library]]
kind = "immich"
id = "immich"
name = "Immich"
url = "http://immich-server:2283"
api_key_env = "IMMICH_API_KEY"   # or: api_key = "..."
```

Create the key in Immich under *Account Settings → API Keys*. It needs permission to read assets and to search. Shady 16 lists your images newest first and uses Immich's thumbnails for photos without an edit.

RAW originals are decoded by Shady 16 at full resolution. Originals Shady 16 cannot decode, such as HEIC or a RAW from an unsupported camera, are edited from Immich's full-size JPEG rendition (or its preview if the full-size one is disabled). Exports from those are limited to that rendition's resolution.

## HTTPS

Shady 16 speaks plain HTTP. That is fine on your home network or over a VPN such as WireGuard or Tailscale. Over the internet, put a reverse proxy with HTTPS in front of it; otherwise anyone on the way can read your token and photos. Set `auth_token` too: HTTPS keeps the connection private, but doesn't ask who is connecting.

With [Caddy](https://caddyserver.com), which gets the certificate by itself, add a service to `compose.yaml`:

```yaml
services:
  shady:
    # As before, but without `ports`: only Caddy is reachable from outside.
    environment:
      # As before, and:
      SHADY_TRUSTED_PROXIES: 172.30.0.0/24
  caddy:
    image: caddy:2
    command: caddy reverse-proxy --from photos.example.com --to shady:8080
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - caddy-data:/data
    restart: unless-stopped

networks:
  default:
    ipam:
      config:
        - subnet: 172.30.0.0/24   # any private range you don't use yet

volumes:
  caddy-data:
```

`photos.example.com` stands for your own domain. It must point to your server, and ports 80 and 443 must reach it.

Behind a reverse proxy, all clients seem to have the proxy's address. Then one client that sends too many wrong tokens makes everyone wait (see [Access](#access)). To tell them apart, list the proxy in `trusted_proxies`, as above. Shady 16 then reads the client's address from the `X-Forwarded-For` header. Caddy sends it by itself; nginx needs `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`.

**List only addresses that nobody but the proxy can connect from.** Whoever connects from a listed address can claim to be any client, and so avoid the limit. In the example, that is the network of this `compose.yaml`, so don't add other services to it that you don't trust, and don't publish the port of `shady`.

In the app, a server address without `http://` or `https://` gets `https://`, unless it is on your home network or a VPN (`localhost`, `192.168.…`, `nas`, `nas.local` and the like). Type `http://` to override that.

## Memory

Exporting a photo, or making the thumbnail of an edited one, takes memory for a moment: about 15 bytes per pixel, or 35 for RAW files. That is 360 MB or 840 MB for 24 megapixels. Opening a RAW file takes as much; other photos need much less to open. Up to four photos are opened at the same time, one per CPU core. On a small server, set `max_megapixels` a little above your largest photo.

When more than 256 requests wait for their turn, further ones get a `503` and can be tried again.

## Docker notes

- `compose.yaml` runs `ghcr.io/alangmeier/shady-16:${SHADY_VERSION:-latest}`; the copy attached to a release defaults to that release. Set `SHADY_VERSION` in the shell or a `.env` next to the file: `0.1.0` pins a release, `0.1` follows its patches, `main` tracks the latest build of `main`.
- `compose.build.yaml` builds the image from a checkout instead: `docker compose -f compose.yaml -f compose.build.yaml up -d --build`. It is tagged `shady-16:local`, never as the GHCR image.
- The container runs as uid `10001`. The named volume in `compose.yaml` handles this. If you bind-mount a host folder to `/data`, run `chown 10001 <folder>` first.
- Mount photos read-only (`:ro`).
- **Podman:** install `podman-compose` and use it in place of `docker compose`; the same `compose.yaml` works. Without root, Podman usually hides the address of clients behind its own, so they all share one limit on [wrong tokens](#access).
- **SELinux** (Fedora, RHEL): the container can't read a photos folder that isn't labelled for it, so the library stays empty. Mount it with `:ro,z`, for example `./photos:/photos:ro,z`. This changes the SELinux label of the files in that folder, so don't use it on a whole home directory.

## Verify a release

Images and release files are signed by the workflow that builds them, without a key that could leak. To check that an image was built from this repository, with [cosign](https://docs.sigstore.dev/cosign/system_config/installation/) 3 or later:

```sh
cosign verify ghcr.io/alangmeier/shady-16:0.1.0 \
  --certificate-identity https://github.com/alangmeier/shady-16/.github/workflows/ci.yml@refs/tags/v0.1.0 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

For the `main` image, the identity ends in `@refs/heads/main`.

With the [GitHub CLI](https://cli.github.com), you can also see which commit and workflow run an image or a downloaded file came from:

```sh
gh attestation verify oci://ghcr.io/alangmeier/shady-16:0.1.0 --repo alangmeier/shady-16
gh attestation verify shady-16-web-0.1.0.zip --repo alangmeier/shady-16
gh attestation verify compose.yaml --repo alangmeier/shady-16
```
