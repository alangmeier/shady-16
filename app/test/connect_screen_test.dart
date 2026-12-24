import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/settings/connect_screen.dart';

void main() {
  final warning = find.textContaining('Not encrypted');

  Future<void> enter(WidgetTester tester, {required String address, required String token}) async {
    await tester.pumpWidget(MaterialApp(home: ConnectScreen(onConnected: (_) {})));
    await tester.enterText(find.byType(TextField).first, address);
    await tester.enterText(find.byType(TextField).last, token);
    await tester.pump();
  }

  testWidgets('warns when a token would go over http to a public server', (tester) async {
    await enter(tester, address: 'http://photos.example.com', token: 'secret');
    expect(warning, findsOneWidget);
    expect(find.textContaining('photos.example.com. Use https://'), findsOneWidget);
    final connect = tester.widget<FilledButton>(find.byType(FilledButton));
    expect(connect.onPressed, isNotNull, reason: 'it warns, it does not block');

    await tester.enterText(find.byType(TextField).first, 'https://photos.example.com');
    await tester.pump();
    expect(warning, findsNothing);
  });

  testWidgets('stays quiet when nothing is exposed', (tester) async {
    for (final (address, token) in [
      ('photos.example.com', 'secret'), // Gets https.
      ('http://192.168.1.10:8080', 'secret'),
      ('http://photos.example.com', ''),
      ('', 'secret'),
    ]) {
      await enter(tester, address: address, token: token);
      expect(warning, findsNothing, reason: '$address, token "$token"');
    }
  });

  testWidgets('fits a small phone with large text', (tester) async {
    tester.view.physicalSize = const Size(320, 568);
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await enter(tester, address: 'http://photos.example.com', token: 'secret');
    expect(warning, findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
