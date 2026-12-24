# Edit format

Each edited photo has one sidecar file:

```
<data_dir>/edits/<library-id>/<sha256(asset-id)>.json
```

This format is a **contract**: files written by any version must keep loading in later ones. Rules:

- Only add fields, with defaults that mean "no change". Never rename or repurpose a field.
- Readers ignore unknown fields.
- A breaking change bumps `version`. Shady 16 refuses files with a newer `version` than it knows, rather than misreading them.

## File

```json
{
  "format": "shady-edit",
  "version": 1,
  "library": "photos",
  "asset": "MjAyNi9JTUdfMDAwMS5qcGc",
  "name": "2026/IMG_0001.jpg",
  "updated_at": 1765380000,
  "recipe": { ... }
}
```

`asset` is the library's asset id (folder: URL-safe base64 of the relative path; Immich: the asset UUID). `name` is informational. `updated_at` is in Unix seconds.

## Recipe

Every field is optional; missing means the default (no change).

| Field | Range | Default | |
|---|---|---|---|
| `light.exposure` | −5 … 5 | 0 | stops (EV) |
| `light.contrast` | −100 … 100 | 0 | |
| `light.highlights` | −100 … 100 | 0 | |
| `light.shadows` | −100 … 100 | 0 | |
| `light.whites` | −100 … 100 | 0 | |
| `light.blacks` | −100 … 100 | 0 | |
| `color.temperature` | −100 … 100 | 0 | relative; + is warmer |
| `color.tint` | −100 … 100 | 0 | + is magenta |
| `color.vibrance` | −100 … 100 | 0 | |
| `color.saturation` | −100 … 100 | 0 | −100 is greyscale |
| `detail.sharpness` | 0 … 100 | 0 | |
| `detail.sharpen_radius` | 0.5 … 3 | 1 | pixels at full size |
| `geometry.quarter_turns` | 0 … 3 | 0 | clockwise, applied first |
| `geometry.flip_horizontal` | bool | false | after rotating |
| `geometry.flip_vertical` | bool | false | after rotating |
| `geometry.straighten` | −45 … 45 | 0 | degrees, clockwise |
| `geometry.crop` | object or `null` | `null` | `{x, y, width, height}`, 0…1 of the rotated and straightened image |

Values outside their range are clamped when loaded or saved. Example:

```json
{
  "light": { "exposure": 0.35, "shadows": 40 },
  "color": { "vibrance": 15 },
  "geometry": { "quarter_turns": 1, "crop": { "x": 0.1, "y": 0, "width": 0.8, "height": 1 } }
}
```
