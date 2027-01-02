# Clearer crop handles and grid

Decided on 2027-01-01.

## Intent

- Make it obvious where to grab the crop frame, on a phone and on a computer.
- Let one side be dragged, not only the corners.
- Keep the thirds grid readable on bright and dark photos.

## Approaches

- **White brackets and bars with a dark edge**: the earlier corner marks, thicker, plus a bar on each side (chosen).
- **Eight white dots**: easiest to recognise, but they cover part of the photo and look busier. Rejected.
- **The brackets and bars in the accent colour**: stand out more, but put a strong colour next to the photo while it is being judged. Rejected.
- **Moving the photo under a fixed frame**: a bigger change, and less natural with a mouse. Not mocked up.

## Decision

- Handles sit just outside the frame, so they never cover the part that is kept. The one under the pointer or being dragged takes the accent colour.
- Sides can be dragged along their whole length. With a fixed ratio, dragging a side keeps the ratio and resizes around the middle of the other dimension, or as close to it as fits in the photo.
- The grid is always there while the crop tool is open: thin white lines with a faint dark edge, lighter than the frame.
- The mouse pointer shows resize arrows over sides and corners, and a move cross inside the frame.
- A finger can grab 24 px outside or inside the frame, a mouse 12 px. In a small frame, the middle half always moves it. Side bars hide when that side is shorter than 100 px.
- In the narrow layout, the photo's margin grows from 12 to 24 px while cropping, so a full-size frame can be grabbed next to the edge of the screen.

## Constraints

- The edit format is unchanged; this is UI only.
- The grid is never part of the preview outside the crop tool or of an export, and has no setting.
- A grid for straightening with the crop tool closed is a separate change.
