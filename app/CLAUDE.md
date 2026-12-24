# app (Flutter: web, Android, iOS)

The client never processes pixels: it edits a `Recipe` and shows server-rendered previews.

- `lib/api/shady_api.dart`: the only place that talks HTTP. Throws `ShadyException` with a user-safe message.
- `lib/models/recipe.dart`: the `SliderSpec` tables drive both the UI and the JSON. Adding a slider = one spec line, plus the core and server work.
- `lib/editor/editor_controller.dart`: editing state, undo, latest-wins previews, debounced autosave. Widgets stay dumb.
- State is `ChangeNotifier` + `ListenableBuilder`. Don't add a state-management package until this clearly hurts.
- Layout adapts by **width, not platform**: at 840 px and up, controls sit in a side panel; below, they are tabs under the photo. Test both, plus very small phones and large text.
- Simple and quiet: dark UI, the photo is the brightest thing, no decoration. Colours come from the "Orchid" palette (`OrchidColors` in `lib/app.dart`): one accent, #B165C1; chrome with a slight violet cast; the photo's surround stays neutral black. Every control has a tooltip or label; tap targets are at least 44 px.
- Never call something that notifies listeners during build (use a post-frame callback).
- Tests: pure logic (`recipe`, `crop_math`) with `flutter_test`. Add one for every new model or math function.

## Planning a visible change

Plan any change people will see before writing code; typo and padding fixes skip this.

1. Mock it up next to the current screens, desktop (1440 px) and phone (390 px), current on one row and proposed below.
2. Iterate until the maintainer approves. Nothing is committed before that.
3. Write the approved brief to `docs/superpowers/specs/YYYY-MM-DD-<topic>-design.md` (intent, approaches, the decision, constraints), then implement against it in the same change.
