import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/editor/editor_controller.dart';
import 'package:shady/editor/export_sheet.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';

/// Notes what each export asks for, then fails, so that nothing is shared.
class _FakeApi extends ShadyApi {
  _FakeApi() : super(baseUrl: Uri.parse('http://test'));

  final removedLocation = <bool>[];

  @override
  Future<ExportedFile> export(String library, String asset, Recipe recipe,
      ExportFormat format, int quality,
      {bool removeLocation = false}) async {
    removedLocation.add(removeLocation);
    throw ShadyException('Offline');
  }
}

Future<_FakeApi> _openSheet(WidgetTester tester, Size size) async {
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final api = _FakeApi();
  final controller = EditorController(
      api: api, library: 'lib', asset: const Asset(id: 'a', name: 'a.jpg'));
  addTearDown(controller.dispose);
  await tester.pumpWidget(MaterialApp(
    home: Builder(
      builder: (context) => TextButton(
        onPressed: () => showExportSheet(context, controller),
        child: const Text('Open'),
      ),
    ),
  ));
  await tester.tap(find.text('Open'));
  await tester.pumpAndSettle();
  return api;
}

void main() {
  const label = 'Remove location from metadata';

  testWidgets('the location stays unless the switch is on', (tester) async {
    final api = await _openSheet(tester, const Size(1440, 900));
    final export = find.widgetWithText(FilledButton, 'Export');
    await tester.tap(export);
    await tester.pumpAndSettle();
    await tester.tap(find.text(label));
    await tester.pumpAndSettle();
    await tester.tap(export);
    await tester.pumpAndSettle();
    await tester.tap(find.byType(Switch));
    await tester.pumpAndSettle();
    await tester.tap(export);
    await tester.pumpAndSettle();
    expect(api.removedLocation, [false, true, false]);
  });

  testWidgets('the sheet stays narrow on a wide window and fills a phone', (tester) async {
    for (final (size, width) in const [(Size(1440, 900), 440.0 - 48), (Size(390, 844), 390.0 - 48)]) {
      await _openSheet(tester, size);
      expect(tester.getSize(find.byType(SwitchListTile)).width, width);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('everything can be reached on a very small phone', (tester) async {
    final api = await _openSheet(tester, const Size(320, 400));
    final export = find.widgetWithText(FilledButton, 'Export');
    await tester.ensureVisible(export);
    await tester.pumpAndSettle();
    await tester.tap(export);
    await tester.pumpAndSettle();
    expect(api.removedLocation, [false]);
  });

  testWidgets('screen readers get one labelled switch', (tester) async {
    await _openSheet(tester, const Size(390, 844));
    expect(
      tester.getSemantics(find.text(label)),
      isSemantics(label: label, hasToggledState: true, isToggled: false, hasTapAction: true),
    );
  });
}
