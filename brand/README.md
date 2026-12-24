# Shady 16 brand

The logo is a stylized exposure-value (EV) scale, drawn from the stepped scale in a vintage light meter's window: four soft rays of growing width, their left ends cut along one circle, running out past the right edge of a rounded square tile. Original design; it carries no camera maker's branding.

| File | Use |
| --- | --- |
| `logo.svg` | Main logo: Orchid rays on the dark tile. Favicons, app icons, the app UI, docs site. |
| `logo-inverted.svg` | Inverted alternative: dark rays on an Orchid tile, for places where the dark tile would disappear. |
| `logo-1024.png`, `logo-inverted-1024.png` | Rasters of the two SVGs. |
| `logo-square.svg`, `logo-inverted-square.svg` (+ `-1024.png`) | Full-bleed square versions without corner rounding, for places that crop the avatar themselves: GitHub organization, social profiles (often a circle), package registries. |

Colours come from the Orchid palette: `#B165C1` and `#18131A` (inverted rays `#1A0F1C`). Don't recolour or crop the rays differently; the tile is part of the logo. Where a platform rounds or circles the image, upload the square version so its corners don't show the page colour.

Exports made from `logo.svg` (regenerate them if it changes):

- Web app (bump the `?v=` on the icon links in `app/web/index.html` so browsers drop their cached icon): `app/web/favicon.svg`, `favicon.png` (32 px), `icons/` (192 and 512 px; maskable variants and the 180 px Apple touch icon use the square, uncornered version).
- App UI: `app/assets/brand/mark.png` at 1x, 2x and 3x (64, 128 and 192 px), shown by `BrandMark` in `app/lib/brand_mark.dart`.
- Launcher icons: `app/android/.../mipmap-*/ic_launcher.png` (rounded tile) and the iOS `AppIcon.appiconset` (square, no alpha; iOS rounds the corners).
- Docs site: `docs-site/public/favicon.svg` and `docs-site/src/assets/logo.svg`.
