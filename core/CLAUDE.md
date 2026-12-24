# core (shady-core)

The image pipeline: `render(&Image, &Recipe, &RenderOptions) -> Image`.

- **No dependencies, no I/O, no `unsafe`.** Decoding, encoding and serialization belong in the server.
- Pixels are linear-light RGB `f32` (Rec. 709). Convert at the edges only (`Image::from_srgb8` / `to_srgb8`).
- `Recipe::sanitized()` clamps every field and replaces NaN. `render` sanitizes first, so ops may assume valid input; never panic on any recipe.
- Order is fixed in `pipeline.rs`: geometry, light, color, detail. Changing the order changes existing edits; don't do it.
- Tone curves must stay monotonic at every slider extreme (there is a test; extend it).
- Effects are defined at full resolution. Anything with a pixel size (e.g. sharpen radius) must scale with the preview (see `pipeline.rs`).
- Every op needs tests: identity at defaults, the direction of the effect, and extremes and tiny images (1×1) without panics.
- Keep previews fast: a 2560 px working copy should render in well under 0.5 s in release. Measure before and after any change to per-pixel loops.
