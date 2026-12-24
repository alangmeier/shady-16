# Hold to compare, and a reset per slider

Decided on 2026-12-19.

## Intent

- See the original for a moment while editing: hold, look, let go and the edit is back.
- Reset one slider without hunting for its default or knowing about the double-tap.

## Approaches

- **Compare as a toggle** (a before/after switch): easy to leave on by mistake and then edit "blind". Rejected.
- **Split view** (before and after side by side, or a wipe line): more to build and more chrome. Not now.
- **Hold to compare** (chosen): the original shows only while something is held.
- **Reset in a menu or on long-press of the slider**: hidden, and a long press fights the drag. Rejected.
- **A small arrow after the value** (chosen): visible only when it does something.

## Decision

Compare, the same at every width (the layout adapts by width, not by device):

- Press and hold the photo, or hold the round button in the photo's bottom-right corner. Let go to return to the edit.
- Holding `\` does the same on a keyboard. Screen readers and keyboard focus toggle the button with a tap.
- An "Original" tag shows at the top of the photo while it shows the original.
- The button appears only when the photo has a light, color or detail edit, and not while cropping.
- The original keeps rotation, flips, straighten and crop, so the frame doesn't jump; only light, color and detail are off. The app fetches it right after each edit's preview, so holding is instant; zoom and pan stay as they are.

Slider reset:

- Once a slider is off its default, a small reset arrow (16 px, muted) appears after its value. Tapping it puts that slider back, as one undo step.
- Its space is always reserved, so the value never shifts. Double-tapping the label still resets too.

## Constraints

- Tap targets stay at least 44 px: the arrow's target reaches from the label row into the slider's empty top margin.
- Compare is display only: it never changes the recipe, undo history or autosave.
- No new colours: the button uses the chrome colour, and the accent while held.
