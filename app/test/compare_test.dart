import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/editor/editor_controller.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';

/// Answers previews at once, tagging each image with whether it had adjustments.
class _FakeApi extends ShadyApi {
  _FakeApi(this.stored) : super(baseUrl: Uri.parse('http://test'));

  final Recipe stored;
  final requested = <Recipe>[];

  @override
  Future<Recipe> getEdit(String library, String asset) async => stored;

  @override
  Future<PreviewImage> preview(
      String library, String asset, Recipe recipe, int maxSize) async {
    requested.add(recipe);
    return PreviewImage(Uint8List.fromList([recipe.hasAdjustments ? 1 : 0]), 3, 2);
  }

  @override
  Future<String?> saveEdit(
          String library, String asset, String name, Recipe recipe) async =>
      null;

  @override
  Future<void> deleteEdit(String library, String asset) async {}
}

bool _isOriginal(PreviewImage? p) => p!.bytes.single == 0;

Future<EditorController> _load(Recipe stored) async {
  final c = EditorController(
    api: _FakeApi(stored),
    library: 'lib',
    asset: const Asset(id: 'a', name: 'a.jpg'),
  );
  await c.load();
  await pumpEventQueue();
  return c;
}

void main() {
  final edited = const Recipe(quarterTurns: 1).withValue(lightSliders[0], 1);

  test('the original is fetched ahead, with the same framing', () async {
    final c = await _load(edited);
    final api = c.api as _FakeApi;
    expect(api.requested, [edited, edited.withoutAdjustments]);
    expect(api.requested.last.quarterTurns, 1);
  });

  test('holding shows the original, releasing shows the edit', () async {
    final c = await _load(edited);
    expect(c.canCompare, isTrue);
    expect(_isOriginal(c.shownPreview), isFalse);
    c.startCompare();
    expect(c.comparing, isTrue);
    expect(_isOriginal(c.shownPreview), isTrue);
    c.endCompare();
    expect(_isOriginal(c.shownPreview), isFalse);
  });

  test('comparing never changes the recipe or the undo history', () async {
    final c = await _load(edited);
    c.startCompare();
    c.endCompare();
    expect(c.recipe, edited);
    expect(c.canUndo, isFalse);
    expect(c.hasUnsavedChanges, isFalse);
  });

  test('nothing to compare without light, color or detail edits', () async {
    final c = await _load(const Recipe(quarterTurns: 2));
    expect(c.canCompare, isFalse);
    c.startCompare();
    expect(c.comparing, isFalse);
    expect((c.api as _FakeApi).requested, hasLength(1));
  });

  test('cropping ends a compare', () async {
    final c = await _load(edited);
    c.startCompare();
    c.startCrop();
    expect(c.comparing, isFalse);
    expect(c.canCompare, isFalse);
  });
}
