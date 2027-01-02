import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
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

  testWidgets('offers only the token to password managers', (tester) async {
    await enter(tester, address: '', token: '');
    expect(tester.widget<TextField>(find.byType(TextField).first).autofillHints, isNull);
    expect(tester.widget<TextField>(find.byType(TextField).last).autofillHints, [AutofillHints.password]);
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

  group('after too many wrong tokens', () {
    const serverText = 'Too many wrong tokens. Try again in 3 seconds.';

    /// Connects to a server that refuses every token, for [retryAfter] seconds.
    Future<void> connect(WidgetTester tester, {String? retryAfter = '3'}) async {
      final client = MockClient((request) async => request.url.path.endsWith('health')
          ? http.Response('{"status":"ok","auth_required":true}', 200)
          : http.Response('{"error":"$serverText"}', 429, headers: {if (retryAfter != null) 'retry-after': retryAfter}));
      await enter(tester, address: '192.168.1.10:8080', token: 'secret');
      await tester.ensureVisible(find.byType(FilledButton));
      await http.runWithClient(() => tester.tap(find.byType(FilledButton)), () => client);
      await tester.pump();
      await tester.pump();
    }

    bool canConnect(WidgetTester tester) =>
        tester.widget<FilledButton>(find.byType(FilledButton)).onPressed != null;

    testWidgets('counts down, then lets you try again', (tester) async {
      await connect(tester);
      expect(find.text('Too many wrong tokens. Try again in 3 seconds.'), findsOneWidget);
      expect(canConnect(tester), isFalse);
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('Too many wrong tokens. Try again in 2 seconds.'), findsOneWidget);
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('Too many wrong tokens. Try again in 1 second.'), findsOneWidget);
      expect(canConnect(tester), isFalse);
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('You can try again now.'), findsOneWidget);
      expect(find.textContaining('Too many'), findsNothing);
      expect(canConnect(tester), isTrue);
    });

    testWidgets('the token field does not submit during the wait', (tester) async {
      await connect(tester);
      await tester.enterText(find.byType(TextField).last, 'right');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(find.text(serverText), findsOneWidget, reason: 'editing the token changes nothing');
      expect(find.text('Connecting…'), findsNothing);
      expect(canConnect(tester), isFalse);
    });

    testWidgets('another server address ends the wait', (tester) async {
      await connect(tester);
      await tester.enterText(find.byType(TextField).first, '192.168.1.11:8080');
      await tester.pump();
      expect(find.textContaining('Too many'), findsNothing);
      expect(canConnect(tester), isTrue);
      await tester.pump(const Duration(seconds: 5));
      expect(find.text('You can try again now.'), findsNothing);
    });

    testWidgets("without a usable header, the server's message stays", (tester) async {
      for (final header in [null, '0', 'Wed, 21 Oct 2026 07:28:00 GMT']) {
        await connect(tester, retryAfter: header);
        await tester.pump(const Duration(seconds: 1));
        expect(find.text(serverText), findsOneWidget, reason: 'Retry-After: $header');
        expect(canConnect(tester), isTrue);
      }
    });

    testWidgets('leaving the screen stops the countdown', (tester) async {
      await connect(tester);
      await tester.pumpWidget(const SizedBox()); // A timer left behind fails the test.
    });

    testWidgets('a screen reader hears the start and the end, not every second', (tester) async {
      final semantics = tester.ensureSemantics();
      await connect(tester);
      final message = find.bySemanticsLabel(serverText);
      expect(tester.getSemantics(message), isSemantics(label: serverText, isLiveRegion: true));
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('Too many wrong tokens. Try again in 2 seconds.'), findsOneWidget);
      expect(message, findsOneWidget);
      expect(find.bySemanticsLabel(RegExp('in 2 seconds')), findsNothing);
      await tester.pump(const Duration(seconds: 2));
      expect(message, findsNothing);
      expect(
        tester.getSemantics(find.bySemanticsLabel('You can try again now.')),
        isSemantics(label: 'You can try again now.', isLiveRegion: true),
      );
      semantics.dispose();
    });

    testWidgets('fits a small phone with large text', (tester) async {
      tester.view.physicalSize = const Size(320, 568);
      tester.view.devicePixelRatio = 1;
      tester.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(tester.view.reset);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      await connect(tester);
      expect(find.text(serverText), findsOneWidget);
      expect(tester.takeException(), isNull);
      await tester.pump(const Duration(seconds: 3));
      expect(find.text('You can try again now.'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
