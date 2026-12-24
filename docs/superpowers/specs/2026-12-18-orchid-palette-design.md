# Orchid palette

Decided on 2026-12-18.

## Intent

Give the app its own colour: #B165C1 as the one accent. The background stays dark, since this is a photo editor, with a slight violet cast.

## Approaches

- **Seed only** (`ColorScheme.fromSeed(seedColor: #B165C1)`): one line, but Material turns the accent into a pale lilac (#E9B5EF) and #B165C1 never appears. Rejected.
- **Explicit roles** (chosen): seed from #B165C1 for the less visible roles, then set the accent, containers, chrome, text and dividers explicitly.

## Palette

| Role | Colour | Used for |
|---|---|---|
| Accent | #B165C1 | Slider thumb and active track, selected tab, changed values, filled buttons. 4.8:1 on the chrome. |
| On accent | #1A0F1C | Text and icons on filled accent buttons (white is only 3.8:1). |
| Accent container | #4B3050 | Tonal buttons (Crop). |
| On container | #F3DBF2 | Text on tonal buttons. |
| Inactive track | #4A3D4C | Unfilled part of a slider. |
| Chrome | #18131A | App bar, side panel, tabs, scaffold (was #151515). |
| Photo surround | #000000 | Unchanged: the photo is judged against neutral black. |
| Text | #EBE3ED | Titles and labels. |
| Muted text | #CBC2CE | Section icons, secondary text. |
| Divider | #463E49 | Panel edge, tab rule. |

## Constraints

- Only the theme changes (`app/lib/app.dart`); layout and controls stay as they are.
- Crop overlay, the photo surround and the "edited" badge on thumbnails stay neutral black and white.
- Text pairs keep at least 4.5:1 (`app/test/theme_test.dart`).
