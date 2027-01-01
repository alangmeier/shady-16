import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/editor/crop_overlay.dart';
import 'package:shady/models/recipe.dart';

void main() {
  // A 600 x 400 photo with a margin of 24, shown at its own size.
  const start = CropRect(0.25, 0.25, 0.5, 0.5); // 174..474 by 124..324 on screen

  Future<ValueGetter<CropRect>> pump(WidgetTester tester, {CropRect crop = start}) async {
    await tester.pumpWidget(MaterialApp(
      home: Align(
        alignment: Alignment.topLeft,
        child: SizedBox(
          width: 648,
          height: 448,
          child: StatefulBuilder(
            builder: (context, setState) => CropOverlay(
              imageSize: const Size(600, 400),
              margin: const EdgeInsets.all(24),
              crop: crop,
              aspect: null,
              onChanged: (c) => setState(() => crop = c),
            ),
          ),
        ),
      ),
    ));
    return () => crop;
  }

  Future<void> drag(WidgetTester tester, Offset from, Offset by,
      {PointerDeviceKind kind = PointerDeviceKind.touch}) async {
    final gesture = await tester.startGesture(from, kind: kind);
    await gesture.moveBy(by / 2);
    await gesture.moveBy(by / 2);
    await gesture.up();
    await tester.pump();
  }

  testWidgets('a side follows the finger from its first pixel', (tester) async {
    final crop = await pump(tester);
    await drag(tester, const Offset(484, 180), const Offset(60, 40));
    expect(crop().x, 0.25);
    expect(crop().width, closeTo(0.6, 1e-9));
    expect(crop().height, 0.5);
  });

  testWidgets('corners resize, the inside moves and the outside does nothing', (tester) async {
    final crop = await pump(tester);
    await drag(tester, const Offset(174, 124), const Offset(-60, -40));
    expect(crop().x, closeTo(0.15, 1e-9));
    expect(crop().y, closeTo(0.15, 1e-9));
    await drag(tester, const Offset(324, 224), const Offset(60, 0));
    expect(crop().x, closeTo(0.25, 1e-9));
    final before = crop();
    await drag(tester, const Offset(60, 400), const Offset(60, 0));
    expect(crop(), before);
  });

  testWidgets('a full-size frame can be grabbed from the margin', (tester) async {
    final crop = await pump(tester, crop: CropRect.full);
    await drag(tester, const Offset(4, 200), const Offset(60, 0));
    expect(crop().x, closeTo(0.1, 1e-9));
    expect(crop().width, closeTo(0.9, 1e-9));
  });

  testWidgets('a mouse needs to be closer than a finger', (tester) async {
    final crop = await pump(tester);
    await drag(tester, const Offset(494, 224), const Offset(60, 0),
        kind: PointerDeviceKind.mouse);
    expect(crop(), start);
    await drag(tester, const Offset(494, 224), const Offset(60, 0));
    expect(crop().width, closeTo(0.6, 1e-9));
  });

  testWidgets('the pointer shows what a drag would do', (tester) async {
    await pump(tester);
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse, pointer: 1);
    await mouse.addPointer(location: Offset.zero);
    for (final (at, cursor) in [
      (const Offset(174, 124), SystemMouseCursors.resizeUpLeftDownRight),
      (const Offset(474, 124), SystemMouseCursors.resizeUpRightDownLeft),
      (const Offset(174, 224), SystemMouseCursors.resizeLeftRight),
      (const Offset(324, 324), SystemMouseCursors.resizeUpDown),
      (const Offset(324, 224), SystemMouseCursors.move),
      (const Offset(60, 400), SystemMouseCursors.basic),
    ]) {
      await mouse.moveTo(at);
      await tester.pump();
      expect(RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1), cursor);
    }
  });

  testWidgets('a handle is coloured only while a finger drags it', (tester) async {
    await pump(tester);
    final overlay = find.byType(CropOverlay);
    final accent = Theme.of(tester.element(overlay)).colorScheme.primary;
    final coloured = paints
      ..something((method, arguments) =>
          method == #drawPath &&
          (arguments[1] as Paint).color.toARGB32() == accent.toARGB32());
    const side = Offset(474, 224);

    // What a browser sends first for a touch.
    tester.binding.handlePointerEvent(const PointerHoverEvent(position: side));
    await tester.pump();
    expect(overlay, isNot(coloured));

    final gesture = await tester.startGesture(side);
    await tester.pump();
    expect(overlay, coloured);
    await gesture.up();
    await tester.pump();
    expect(overlay, isNot(coloured));
  });
}
