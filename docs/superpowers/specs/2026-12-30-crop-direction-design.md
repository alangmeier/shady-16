# Portrait or landscape for every crop ratio

Decided on 2026-12-30.

## Intent

- Crop to any fixed ratio upright or lying down. Until now 4:3, 3:2 and 16:9 were landscape only and 4:5 portrait only.
- Keep the crop controls light: one row, one extra button.

## Approaches

- **Ratio chips with a two-part portrait/landscape switch**: clear, but two rows of chips plus two more buttons. Rejected.
- **Ratio chips whose labels turn** (3:2 becomes 2:3), with a swap button: the button sat too close to the ratios, and changing names are harder to scan. Rejected.
- **A drop-down list of ratios and one direction button** (chosen).

## Decision

- The ratios are one drop-down list: Free, 1:1, 5:4, 4:3, 3:2, 16:9. Names always put the longest side first, whatever the direction.
- One round button, apart from the list, turns the crop. Its icon shows a portrait and a landscape frame side by side, with the current one filled in. It is disabled for Free and 1:1.
- A ratio starts in the direction of the photo as displayed. Once turned, the direction stays while trying other ratios, until the crop tool closes.
- Turning gives the largest crop in the new direction, as close to the old centre as fits in the photo.
- Reopening the crop just kept restores its ratio and direction. Any other crop (from an earlier visit, or changed since by a rotation or undo) opens as Free.

## Constraints

- The edit format is unchanged: ratio and direction are UI state, and the crop is still a normalized rectangle.
- The list and the button are at least 44 px high, and the button has a tooltip naming the current direction.
- On narrow screens the open list may briefly cover part of the photo.
- The crop frame and its handles are not part of this change.
