# Shady 16 brand

The logo is a stylized exposure-value (EV) scale, drawn from the stepped scale in a vintage light meter's window: four soft rays of growing width, their left ends cut along one circle, running out past the right edge of a rounded square tile. Original design; it carries no camera maker's branding.

| File | Use |
| --- | --- |
| `logo.svg` | Main logo: Orchid rays on the dark tile. Favicons, app icons, the app UI, docs site. |
| `logo-inverted.svg` | Inverted alternative: dark rays on an Orchid tile, for places where the dark tile would disappear. |
| `logo-1024.png`, `logo-inverted-1024.png` | Rasters of the two SVGs. |
| `logo-square.svg`, `logo-inverted-square.svg` (+ `-1024.png`) | Full-bleed square versions without corner rounding, for places that crop the avatar themselves: GitHub organization, social profiles (often a circle), package registries. |

Colours come from the Orchid palette: `#B165C1` and `#18131A` (inverted rays `#1A0F1C`). Don't recolour or crop the rays differently; the tile is part of the logo. Where a platform rounds or circles the image, upload the square version so its corners don't show the page colour.

## Palette

The Orchid palette is the dark theme of the app (`OrchidColors` in `app/lib/app.dart`), of [shady-16.com](https://shady-16.com) and of the docs site (`docs-site/src/styles/theme.css`). Change a colour here and in all three.

| Role | Colour | Used for |
| --- | --- | --- |
| Background | `#18131A` | Pages, top bar, side panels. |
| Raised | `#2A212D` | What lies on the background: sheets, menus, panels. |
| Divider | `#463E49` | Lines between areas. |
| Edge | `#7A6C7E` | Borders of fields and outlined buttons. |
| Text | `#EBE3ED` | Titles and labels. |
| Muted text | `#CBC2CE` | Secondary text. |
| Accent | `#B165C1` | Filled buttons, sliders, the current page or tab. |
| On accent | `#1A0F1C` | Text and icons on the accent. |
| Light accent | `#D9A3E3` | Links, where the accent would be too dark for small text. |
| Accent container | `#4B3050` | Tonal buttons, with `#F3DBF2` text. |
| Inactive track | `#4A3D4C` | Unfilled part of a slider. |

Photos in the app lie on black, `#000000`.

Only the docs site also has a light mode. Its accent is `#8A3F9B`, because `#B165C1` is too pale for links on white. The diagrams in the docs use both modes: their colours are in `docs/diagrams/theme.d2`.

## Exports

Made from `logo.svg` (regenerate them if it changes):

- Web app (bump the `?v=` on the icon links in `app/web/index.html` so browsers drop their cached icon): `app/web/favicon.svg`, `favicon.png` (32 px), `icons/` (192 and 512 px; maskable variants and the 180 px Apple touch icon use the square, uncornered version).
- App UI: `app/assets/brand/mark.png` at 1x, 2x and 3x (64, 128 and 192 px), shown by `BrandMark` in `app/lib/brand_mark.dart`.
- Launcher icons: `app/android/.../mipmap-*/ic_launcher.png` (rounded tile) and the iOS `AppIcon.appiconset` (square, no alpha; iOS rounds the corners).
- Docs site: `docs-site/public/favicon.svg` and `docs-site/src/assets/logo.svg`.
