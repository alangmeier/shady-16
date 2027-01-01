# Option to remove the location when exporting

Decided on 2026-12-30.

## Intent

Exports carry the photo's metadata, which often says where it was taken. Someone who shares an export should be able to leave that out.

## Approaches

- **Never export the location**: safe, but it loses data that people want in their own files. Rejected.
- **A switch on the 640 px wide sheet**: on a wide screen, the switch sits too far from its text. Rejected.
- **A checkbox right before the text**: close to its text at every width. Not chosen, because a switch fits the sheet better.
- **A switch on a narrower sheet** (chosen).

## Decision

Below the quality slider, a switch: "Remove location from metadata".

- It is off each time the sheet opens. Format and quality start over each time too.
- It shows for every format and every photo, also one without a location.
- The export sheet is at most 440 px wide. The four formats still fit on one line there, and phones keep the full width.

## Constraints

- It changes the exported file only. The original keeps its location.
- On very small screens, the sheet scrolls.
