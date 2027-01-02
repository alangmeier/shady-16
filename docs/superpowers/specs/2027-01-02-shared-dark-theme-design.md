# Shared dark theme

Decided on 2027-01-02.

## Intent

The app, shady-16.com and the docs site have the same dark theme, the Orchid palette. The website already used the app's main colours and added two of its own: a violet panel (#2A212D) and a border (#7A6C7E). In the app, those roles were greys that Material derives from the accent.

## Approaches

- **The website takes the app's derived greys**: no change in the app, but the greys lose the violet cast and can change with a Flutter update. Rejected.
- **The app takes the website's two colours** (chosen): every surface has a fixed colour from one list, in `brand/README.md`.

## Changes in the app

- Sheets, menus and empty thumbnails use the raised colour, #2A212D. Field borders use the edge colour, #7A6C7E (3.7:1 on the background, 3.2:1 on raised).
- The top bar keeps its colour when content scrolls under it. Flutter lightens it by default.
- The page shown while the app loads is #18131A instead of #151515.

## Constraints

- Layout, controls and fonts stay as they are. The photo's surround stays black.
- Text pairs keep at least 4.5:1 (`app/test/theme_test.dart`).
