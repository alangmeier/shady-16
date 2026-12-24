import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/models/recipe.dart';
import 'package:shady/widgets/adjustment_slider.dart';

void main() {
  const spec = SliderSpec('light', 'exposure', 'Exposure', min: -5, max: 5, decimals: 2);

  Future<List<String>> pump(WidgetTester tester, double value, List<String> log) async {
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: AdjustmentSlider(
          spec: spec,
          value: value,
          onChangeStart: () => log.add('start'),
          onChanged: (v) => log.add('changed $v'),
        ),
      ),
    ));
    return log;
  }

  testWidgets('no reset arrow at the default', (tester) async {
    await pump(tester, 0, []);
    expect(find.byTooltip('Reset Exposure'), findsNothing);
  });

  testWidgets('the reset arrow puts the slider back as one undo step', (tester) async {
    final log = await pump(tester, 1.5, []);
    await tester.tap(find.byTooltip('Reset Exposure'));
    expect(log, ['start', 'changed 0.0']);
  });

  testWidgets('the value does not move when the arrow appears', (tester) async {
    await pump(tester, 0, []);
    final atDefault = tester.getTopRight(find.text('0.00'));
    await pump(tester, 1.5, []);
    expect(tester.getTopRight(find.text('+1.50')).dx, atDefault.dx);
  });

  testWidgets('the reset target is at least 44 px', (tester) async {
    await pump(tester, 1.5, []);
    final size = tester.getSize(find.byType(IconButton));
    expect(size.width, greaterThanOrEqualTo(44));
    expect(size.height, greaterThanOrEqualTo(44));
  });
}
