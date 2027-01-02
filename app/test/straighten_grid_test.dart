import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/editor/crop_overlay.dart';
import 'package:shady/editor/editor_screen.dart';
import 'package:shady/editor/straighten_grid.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';
import 'package:shady/widgets/adjustment_slider.dart';

final _pixel = base64Decode(
    'R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7');

class _FakeApi extends ShadyApi {
  _FakeApi() : super(baseUrl: Uri.parse('http://test'));

  @override
  Future<Recipe> getEdit(String library, String asset) async => const Recipe();

  @override
  Future<PreviewImage> preview(
          String library, String asset, Recipe recipe, int maxSize) async =>
      PreviewImage(_pixel, 1500, 1000);

  @override
  Future<String?> saveEdit(
          String library, String asset, String name, Recipe recipe) async =>
      null;

  @override
  Future<void> deleteEdit(String library, String asset) async {}
}

final _grid = find.byType(StraightenGrid);
final _straighten = find.byWidgetPredicate(
    (w) => w is AdjustmentSlider && w.spec == straightenSlider);
final _slider = find.descendant(of: _straighten, matching: find.byType(Slider));

/// Opens the editor in the narrow layout, on the Crop tab.
Future<void> _openCropTab(WidgetTester tester) async {
  tester.view
    ..physicalSize = const Size(390, 844)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(MaterialApp(
    home: EditorScreen(
      api: _FakeApi(),
      library: 'lib',
      asset: const Asset(id: 'a', name: 'a.jpg'),
      onClosed: (_) {},
    ),
  ));
  await tester.pumpAndSettle();
  await tester.tap(find.byIcon(Icons.crop_rotate));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('the grid stays while the slider is held, then disappears', (tester) async {
    await _openCropTab(tester);
    expect(_grid, findsNothing);

    final drag = await tester.startGesture(tester.getCenter(_slider));
    await drag.moveBy(const Offset(30, 0));
    await tester.pump();
    expect(_grid, findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
    expect(_grid, findsOneWidget);

    await drag.up();
    await tester.pump(const Duration(milliseconds: 500));
    expect(_grid, findsOneWidget);
    await tester.pump(const Duration(milliseconds: 500));
    expect(_grid, findsNothing);
  });

  testWidgets('arrow keys show the grid until shortly after the last press', (tester) async {
    await _openCropTab(tester);
    Focus.of(tester.element(find.descendant(
            of: _slider, matching: find.byType(CompositedTransformTarget))))
        .requestFocus();
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump(const Duration(milliseconds: 500));
    expect(_grid, findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump(const Duration(milliseconds: 500));
    expect(_grid, findsOneWidget);
    await tester.pump(const Duration(milliseconds: 500));
    expect(_grid, findsNothing);
  });

  testWidgets('the grid also disappears after a reset', (tester) async {
    await _openCropTab(tester);
    await tester.drag(_slider, const Offset(30, 0));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    await tester.tap(find.byTooltip('Reset Straighten'));
    await tester.pump();
    expect(_grid, findsOneWidget);
    await tester.pump(const Duration(seconds: 1));
    expect(_grid, findsNothing);
  });

  testWidgets('with the crop tool open, the crop grid gets finer instead', (tester) async {
    await _openCropTab(tester);
    await tester.tap(find.text('Crop').last);
    await tester.pumpAndSettle();
    await tester.ensureVisible(_slider);
    await tester.pumpAndSettle();

    int divisions() => tester.widget<CropOverlay>(find.byType(CropOverlay)).gridDivisions;
    expect(divisions(), 3);

    final drag = await tester.startGesture(tester.getCenter(_slider));
    await drag.moveBy(const Offset(30, 0));
    await tester.pump();
    expect(divisions(), StraightenGrid.divisions);
    expect(_grid, findsNothing);
    await drag.up();
    await tester.pump(const Duration(seconds: 1));
    expect(divisions(), 3);
  });

  test('the grid covers the visible part of the photo', () {
    const box = Size(300, 300);
    final still = Matrix4.identity();
    expect(visiblePhoto(const Size(1500, 1000), box, still),
        const Rect.fromLTRB(0, 50, 300, 250));
    expect(visiblePhoto(const Size(100, 60), box, still),
        const Rect.fromLTRB(100, 120, 200, 180),
        reason: 'small photos are not enlarged');
    expect(
        visiblePhoto(const Size(1500, 1000), box, Matrix4.diagonal3Values(2, 2, 1)),
        const Rect.fromLTRB(0, 100, 300, 300),
        reason: 'zoomed in, only what is on screen counts');
  });
}
