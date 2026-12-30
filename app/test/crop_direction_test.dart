import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/editor/adjustment_panels.dart';
import 'package:shady/editor/crop_aspect_picker.dart';
import 'package:shady/editor/crop_math.dart';
import 'package:shady/editor/editor_controller.dart';
import 'package:shady/editor/editor_screen.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';

/// A 1 x 1 PNG; the size reported with it is what the editor uses.
final _png = base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==');

/// Previews are the photo at [width] x [height], turned and cropped like the recipe asks.
class _FakeApi extends ShadyApi {
  _FakeApi(this.width, this.height, this.stored) : super(baseUrl: Uri.parse('http://test'));

  final int width;
  final int height;
  final Recipe stored;

  @override
  Future<Recipe> getEdit(String library, String asset) async => stored;

  @override
  Future<PreviewImage> preview(
      String library, String asset, Recipe recipe, int maxSize) async {
    final (w, h) = recipe.quarterTurns.isOdd ? (height, width) : (width, height);
    final crop = recipe.crop ?? CropRect.full;
    return PreviewImage(_png, (w * crop.width).round(), (h * crop.height).round());
  }

  @override
  Future<String?> saveEdit(
          String library, String asset, String name, Recipe recipe) async =>
      null;

  @override
  Future<void> deleteEdit(String library, String asset) async {}
}

const _asset = Asset(id: 'a', name: 'a.jpg');

Future<EditorController> _cropping({bool portrait = false, Recipe stored = const Recipe()}) async {
  final (w, h) = portrait ? (1000, 1500) : (1500, 1000);
  final c = EditorController(api: _FakeApi(w, h, stored), library: 'lib', asset: _asset);
  addTearDown(c.dispose);
  await c.load();
  await pumpEventQueue();
  c.startCrop();
  await pumpEventQueue();
  return c;
}

double _pixelAspect(EditorController c) =>
    c.draftCrop.width * c.imageAspect / c.draftCrop.height;

void main() {
  test('ratio names put the longest side first', () {
    for (final ratio in cropAspects.values.nonNulls) {
      expect(ratio, greaterThanOrEqualTo(1));
    }
  });

  test('a ratio starts in the direction of the photo', () async {
    final landscape = await _cropping();
    landscape.setCropAspect('3:2');
    expect(landscape.cropPortrait, isFalse);
    expect(_pixelAspect(landscape), closeTo(3 / 2, 1e-9));

    final portrait = await _cropping(portrait: true);
    portrait.setCropAspect('3:2');
    expect(portrait.cropPortrait, isTrue);
    expect(_pixelAspect(portrait), closeTo(2 / 3, 1e-9));
  });

  test('turning swaps the ratio near the old centre, and back', () async {
    final c = await _cropping();
    c.setCropAspect('4:3');
    c.updateCrop(const CropRect(0.5, 0.2, 0.2, 0.225));
    c.turnCrop();
    expect(c.cropAspect, closeTo(3 / 4, 1e-9));
    expect(_pixelAspect(c), closeTo(3 / 4, 1e-9));
    expect(c.draftCrop.x + c.draftCrop.width / 2, closeTo(0.6, 1e-9));
    c.turnCrop();
    expect(_pixelAspect(c), closeTo(4 / 3, 1e-9));
  });

  test('the direction stays while trying ratios, also past Free and 1:1', () async {
    final c = await _cropping();
    c.setCropAspect('3:2');
    c.turnCrop();
    for (final name in ['Free', '1:1']) {
      c.setCropAspect(name);
      expect(c.canTurnCrop, isFalse);
      final before = c.draftCrop;
      c.turnCrop();
      expect(c.draftCrop, before);
    }
    c.setCropAspect('16:9');
    expect(_pixelAspect(c), closeTo(9 / 16, 1e-9));
  });

  test('reopening a kept crop restores its ratio and direction', () async {
    final c = await _cropping();
    c.setCropAspect('3:2');
    c.turnCrop();
    final kept = c.draftCrop;
    c.finishCrop(keep: true);
    await pumpEventQueue();

    // A cancelled session in between changes nothing.
    c.startCrop();
    c.setCropAspect('1:1');
    c.finishCrop(keep: false);

    c.startCrop();
    await pumpEventQueue();
    expect(c.draftCrop, kept);
    expect(c.cropAspectName, '3:2');
    expect(c.cropPortrait, isTrue);
  });

  test('a crop that was rotated or came from elsewhere opens as free-form', () async {
    final c = await _cropping();
    c.setCropAspect('3:2');
    c.turnCrop();
    c.finishCrop(keep: true);
    c.apply(c.recipe.rotatedClockwise());
    await pumpEventQueue();
    c.startCrop();
    expect(c.cropAspectName, 'Free');
    expect(c.cropAspect, isNull);

    final stored = await _cropping(
        stored: const Recipe(crop: CropRect(0.1, 0.1, 0.5, 0.5)));
    expect(stored.cropAspectName, 'Free');
    expect(stored.cropAspect, isNull);
  });

  testWidgets('the ratio row fits a small phone with large text', (tester) async {
    tester.view.physicalSize = const Size(320, 568);
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearAllTestValues);
    final c = await tester.runAsync(_cropping);
    c!.setCropAspect('16:9');
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(body: SingleChildScrollView(child: CropControls(controller: c))),
    ));
    await tester.tap(find.byType(CropAspectMenu));
    await tester.pumpAndSettle();
    expect(find.byType(MenuItemButton), findsNWidgets(cropAspects.length));
    expect(tester.takeException(), isNull);
  });

  for (final (label, size) in [
    ('side panel', const Size(1440, 900)),
    ('phone tabs', const Size(390, 844)),
  ]) {
    testWidgets('$label: pick a ratio and turn it', (tester) async {
      tester.view.physicalSize = size;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(MaterialApp(
        home: EditorScreen(
          api: _FakeApi(1500, 1000, const Recipe()),
          library: 'lib',
          asset: _asset,
          onClosed: (_) {},
        ),
      ));
      await tester.pumpAndSettle();

      if (size.width < 840) {
        await tester.tap(find.byIcon(Icons.crop_rotate));
        await tester.pumpAndSettle();
      }
      final crop = find.widgetWithText(FilledButton, 'Crop');
      if (size.width >= 840) {
        await tester.scrollUntilVisible(crop, 200,
            scrollable: find
                .descendant(of: find.byType(ListView), matching: find.byType(Scrollable))
                .first);
      }
      await tester.ensureVisible(crop);
      await tester.tap(crop);
      await tester.pumpAndSettle();

      final button = find.byType(CropDirectionButton);
      await tester.ensureVisible(button);
      await tester.pumpAndSettle();
      expect(find.byTooltip('Free and 1:1 have no direction'), findsOneWidget);
      expect(tester.getSize(button).shortestSide, greaterThanOrEqualTo(44));
      expect(tester.getSize(find.byType(CropAspectMenu)).height, greaterThanOrEqualTo(44));

      await tester.tap(find.byType(CropAspectMenu));
      await tester.pumpAndSettle();
      final item = find.widgetWithText(MenuItemButton, '3:2');
      expect(tester.getSize(item).height, greaterThanOrEqualTo(44));
      await tester.tap(item);
      await tester.pumpAndSettle();
      expect(find.byType(MenuItemButton), findsNothing);

      expect(find.byTooltip('Landscape. Switch to portrait'), findsOneWidget);
      await tester.tap(button);
      await tester.pumpAndSettle();
      expect(find.byTooltip('Portrait. Switch to landscape'), findsOneWidget);

      // Let the debounced autosave timer, if any, run out.
      await tester.pump(const Duration(seconds: 5));
    });
  }
}
