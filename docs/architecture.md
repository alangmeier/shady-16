# Architecture

```
 Browser / Android / iOS            Shady 16 server (Rust, one binary)         Libraries (read-only)
┌──────────────────────┐   HTTP   ┌──────────────────────────────────┐       ┌───────────────────┐
│ Flutter app  (app/)  │ ───────► │ api.rs     REST under /api       │ ────► │ Folder on disk    │
│  library grid        │          │ library/   adapters              │ ────► │ Immich (REST API) │
│  editor + sliders    │ ◄─────── │ store.rs   edit sidecars (JSON)  │       └───────────────────┘
│  sends recipes,      │  JPEG    │ state.rs   caches, thumbnails    │
│  shows previews      │          │ imaging.rs decode / encode       │       ┌───────────────────┐
└──────────────────────┘          │      │                           │ ────► │ data_dir/edits    │
                                  │      ▼                           │       │ data_dir/thumbs   │
                                  │ shady-core (core/): pipeline     │       └───────────────────┘
                                  └──────────────────────────────────┘
```

## Components

**`core/` (shady-core):** the image pipeline. It takes an image plus a `Recipe` and returns a new image. It is pure Rust with **no dependencies** and no I/O, so it can be unit-tested exhaustively and later compiled to WebAssembly for in-browser previews. It works in linear-light RGB `f32`.

**`server/` (shady-server, binary `shady`):** everything with side effects. It reads photos through library adapters, decodes them (EXIF orientation applied; camera RAW via `rawler`, demosaiced with the camera's white balance and color matrix into linear sRGB), runs the core, encodes results, stores edits and serves the web app.

**`app/`:** one Flutter codebase for the web, Android and iOS. It never processes pixels; it edits a recipe and displays what the server renders.

## Key decisions

- **Non-destructive by construction.** Adapters expose read-only operations, so no code path can write to a library. Edits are sidecars in `data_dir`, and exports are downloads.
- **Rendering on the server.** Phones and browsers never handle full-size files, and the pipeline exists once. The cost is a round trip per preview. The server keeps a downscaled *working copy* (default 2560 px) of the last few photos in memory, so a slider change only re-renders that copy (about 0.04 s for a 1600 px preview on four CPU cores, 0.12 s on one). Client-side WebAssembly previews are the planned improvement.
- **Latest-wins previews.** The app keeps at most one preview request in flight and always sends the newest recipe next. Slow servers degrade to fewer frames, never a backlog.
- **Stable edit format.** The JSON schema ([edit-format.md](edit-format.md)) is mirrored by DTOs in `server/src/recipe_dto.rs`, separate from the core's types, so the core can change freely.
- **Adapters are an enum, not plugins.** Adding a library means one module in `server/src/library/` and one match arm per method.

## Sign-in (planned for v0.5)

Today there is one shared token ([Access](configuration.md#access)). The decision for what comes next, from [issue #85](https://github.com/alangmeier/shady-16/issues/85):

- **The token stays the way in, and there are no passwords.** A long random token can't be guessed, and the server needs only its hash. A chosen password would need a slow hash and a way to reset it, for the same job.
- **Sessions** ([#113](https://github.com/alangmeier/shady-16/issues/113)): the web app gets a cookie that scripts can't read, instead of keeping the token in the browser and in image URLs.
- **Users with their own tokens** ([#114](https://github.com/alangmeier/shady-16/issues/114)): `auth_token` becomes the admin's token. The admin adds users, and can remove one without affecting the others. All users share the same edits, which stay attached to the photo.
- **Passkeys are an addition** ([#115](https://github.com/alangmeier/shady-16/issues/115)): a user signs in once with the token, then adds passkeys. They need HTTPS and a domain name, so the token remains for plain HTTP and for a lost passkey.
- **OpenID Connect** ([#116](https://github.com/alangmeier/shady-16/issues/116)) may follow after v1.0, if there is a need for it. It only helps people who already run a provider.

Whether every user can open every library is still open; the plan for v0.5 is yes.

## Pipeline

Applied in this order (`core/src/pipeline.rs`):

1. **Geometry:** quarter turns and flips (exact), straighten (bilinear, auto-cropped to the largest same-aspect rectangle), crop.
2. **Light:** exposure scales linear light. Whites/blacks, contrast, shadows and highlights form one monotonic tone curve on perceptual luminance; pixels are scaled by the luminance ratio, so hue is kept.
3. **Color:** white balance gains normalized to keep grey's luminance, then saturation and vibrance (vibrance favors muted colors).
4. **Detail:** unsharp mask on perceptual luminance (no color fringes). The radius scales with preview size so previews match exports.

Previews downscale the source *before* the pipeline, sized so the cropped result still fills the requested preview.

Every step splits the image into bands of rows and works on them with several threads (`core/src/parallel.rs`), one per CPU core unless [`render_threads`](configuration.md#server) says otherwise. Small images use fewer. Each pixel is computed the same way whatever the number of threads, so the result is identical to the last bit.

## Metadata in exports

Exports in every format carry the original's EXIF metadata (`server/src/metadata.rs`), such as camera, lens, exposure, date and location. What the edit made untrue is corrected or left out:

- **Corrected:** the orientation (already applied to the pixels), the size, the color space (always sRGB), `Software` ("Shady 16" and its version) and `DateTime`, the time of the export in UTC. `DateTimeOriginal` stays, so photos still sort by when they were taken.
- **Left out:** the embedded thumbnail, which shows the unedited photo; the camera maker's private notes, which often break when copied; and tags that describe how the original stores its pixels or sensor values.
- **Location:** kept, unless the export asks to remove it.

A photo that is edited from Immich's rendition still gets the metadata of its original file, if that can be read, otherwise that of the rendition.

## Limits (v0.1)

- Exports carry EXIF metadata only, not XMP or IPTC.
- Up to 4 requests are decoded or rendered at the same time, and each render uses several threads. When all 4 are busy, they share the CPU cores and each one takes longer. Thumbnails use at most 3 of the 4, so a photo can be opened and edited while a new library is still filling its grid. On a server with one CPU core there is a single place, so each preview may wait for one thumbnail, and the first one of a photo for two: it takes a place to read the photo, then another to render it.
- Decoding and encoding files use one thread per request, except where a RAW decoder brings its own.
- 8 bits per channel in and out; 16-bit sources are reduced to 8 bits on decode. RAW files keep 16-bit linear precision, but highlights above the sensor's white point are clipped.
- The web app loads its drawing engine and font from the Shady 16 server, never from Google's, and the `Content-Security-Policy` enforces it. The font covers Latin, Greek and Cyrillic; other scripts and emoji in file names show as boxes in the browser.
- RAW files are decoded in full for folder-library thumbnails (cached on disk afterwards), so the first grid view of a RAW folder is slow. Thumbnails of edited photos are made from the original too, also for Immich, unless its working copy is still in memory.
