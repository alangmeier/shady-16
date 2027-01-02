import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/app.dart';

double _contrast(Color a, Color b) {
  final la = a.computeLuminance();
  final lb = b.computeLuminance();
  final hi = la > lb ? la : lb;
  final lo = la > lb ? lb : la;
  return (hi + 0.05) / (lo + 0.05);
}

void main() {
  test('Orchid text colours meet 4.5:1 on their backgrounds', () {
    const pairs = {
      'accent on chrome': (OrchidColors.accent, OrchidColors.chrome),
      'on accent on accent': (OrchidColors.onAccent, OrchidColors.accent),
      'on container on container': (
        OrchidColors.onAccentContainer,
        OrchidColors.accentContainer
      ),
      'text on chrome': (OrchidColors.text, OrchidColors.chrome),
      'muted text on chrome': (OrchidColors.mutedText, OrchidColors.chrome),
      'text on raised': (OrchidColors.text, OrchidColors.raised),
      'muted text on raised': (OrchidColors.mutedText, OrchidColors.raised),
    };
    for (final MapEntry(key: name, value: (fg, bg)) in pairs.entries) {
      expect(_contrast(fg, bg), greaterThanOrEqualTo(4.5), reason: name);
    }
  });

  testWidgets('the top bar keeps its colour when content scrolls under it', (tester) async {
    await tester.pumpWidget(MaterialApp(
      theme: shadyTheme(),
      home: Scaffold(
        appBar: AppBar(),
        body: ListView(children: const [SizedBox(height: 5000)]),
      ),
    ));
    await tester.drag(find.byType(ListView), const Offset(0, -500));
    await tester.pumpAndSettle();
    final bar = tester.widget<Material>(
        find.descendant(of: find.byType(AppBar), matching: find.byType(Material)).first);
    expect(bar.color, OrchidColors.chrome);
    expect(bar.elevation, 0); // Flutter tints raised surfaces
  });
}
