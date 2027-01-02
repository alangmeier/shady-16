# Level grid while straightening

Decided on 2027-01-02.

## Intent

- Make it easy to line up horizons and vertical lines by eye, with the crop tool open or closed.

## Approaches

All were tried in the real editor at 1440 px and 390 px, next to a 3 × 3 grid, which leaves too much space between its lines.

- **9 × 9**: each cell of the crop grid split in 3 × 3. There is always a line near the horizon, and the photo stays readable on a phone (chosen).
- **6 × 6**: calmer, but with lines further apart. Rejected.
- **Square cells, 12 along the long side**: the densest, and busy on a phone. Rejected.

## Decision

- The grid shows as soon as the Straighten slider is pressed or moved with the keyboard, and stays while it is held, also without moving. It disappears 0.8 seconds after the slider is released, or after the last key press or reset.
- It covers the part of the photo that is on screen, also when zoomed in, and stays level while the photo turns underneath.
- The lines look like those of the crop grid: thin and white with a faint dark edge.
- With the crop tool open, the grid inside the crop frame changes from 3 × 3 to 9 × 9 for the same time. There is never a second grid.
- Rotate 90° and the flips show no grid, because there is nothing to line up.

## Constraints

- The edit format is unchanged; this is UI only.
- The grid is never part of an export, and has no setting.
