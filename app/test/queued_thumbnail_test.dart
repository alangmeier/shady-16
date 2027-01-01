import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/library/queued_thumbnail.dart';
import 'package:shady/library/library_screen.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';

/// Puts a pending image for [url] in the image cache, in place of a request. Complete it to
/// let the "download" finish.
Future<Completer<ImageInfo>> _pendingImage(String url) async {
  final result = Completer<ImageInfo>();
  final key = await ResizeImage(NetworkImage(url), width: thumbnailCacheWidth)
      .obtainKey(ImageConfiguration.empty);
  imageCache.putIfAbsent(key, () => OneFrameImageStreamCompleter(result.future));
  return result;
}

/// Counts the requests, and never answers one.
class _HangingClient implements HttpClient {
  int requests = 0;

  @override
  Future<HttpClientRequest> getUrl(Uri url) {
    requests++;
    return Completer<HttpClientRequest>().future;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => null;
}

class _FakeApi extends ShadyApi {
  _FakeApi() : super(baseUrl: Uri.parse('http://test'));

  bool failLoad = false;
  List<Asset> photos = const [Asset(id: 'a', name: 'a.jpg', edited: true, editVersion: 'v1')];
  final deleted = Completer<void>();

  @override
  Future<List<PhotoLibrary>> libraries() async =>
      const [PhotoLibrary(id: 'lib', name: 'Photos', kind: 'folder')];

  @override
  Future<AssetPage> assets(String library, {String? cursor, int limit = 100}) async =>
      AssetPage(photos, null);

  @override
  Future<Recipe> getEdit(String library, String asset) async =>
      failLoad ? throw ShadyException('Offline') : const Recipe(quarterTurns: 1);

  @override
  Future<PreviewImage> preview(
          String library, String asset, Recipe recipe, int maxSize) async =>
      throw ShadyException('No preview');

  @override
  Future<void> deleteEdit(String library, String asset) => deleted.future;
}

void main() {
  tearDown(() {
    imageCache.clear();
    imageCache.clearLiveImages();
  });

  test('the queue runs a few at a time and skips jobs that left', () async {
    final queue = ThumbnailQueue();
    final jobs = List.generate(ThumbnailQueue.limit + 2, (_) => Completer<void>());
    final first = List.generate(ThumbnailQueue.limit, (i) => i);
    final started = <int>[];
    final leave = [
      for (var i = 0; i < jobs.length; i++)
        queue.add(() {
          started.add(i);
          return jobs[i].future;
        }),
    ];
    await pumpEventQueue();
    expect(started, first);

    leave[ThumbnailQueue.limit]();
    leave[0](); // Already running: keeps its place until done.
    await pumpEventQueue();
    expect(started, first);

    jobs[0].complete();
    await pumpEventQueue();
    expect(started, [...first, ThumbnailQueue.limit + 1]);
  });

  testWidgets('shows each version once loaded, and nothing without an edit', (tester) async {
    final image = (await tester.runAsync(() => createTestImage(width: 2)))!;
    final queue = ThumbnailQueue();
    Future<void> show(String? url) => tester.pumpWidget(Directionality(
          textDirection: TextDirection.ltr,
          child: QueuedThumbnail(url: url, queue: queue, failed: const Text('failed')),
        ));
    String? shownUrl() {
      final images = tester.widgetList<Image>(find.byType(Image));
      if (images.isEmpty) return null;
      expect(tester.widget<RawImage>(find.byType(RawImage)).image, isA<ui.Image>());
      return ((images.single.image as ResizeImage).imageProvider as NetworkImage).url;
    }

    final v1 = await _pendingImage('http://test/1');
    await show('http://test/1');
    await tester.pump();
    expect(shownUrl(), isNull);
    v1.complete(ImageInfo(image: image.clone()));
    await tester.pumpAndSettle();
    expect(shownUrl(), 'http://test/1');

    final v2 = await _pendingImage('http://test/2');
    await show('http://test/2');
    await tester.pump();
    expect(shownUrl(), 'http://test/1');
    v2.complete(ImageInfo(image: image.clone()));
    await tester.pumpAndSettle();
    expect(shownUrl(), 'http://test/2');

    final v3 = await _pendingImage('http://test/3');
    await show('http://test/3');
    await tester.pump();
    v3.completeError(Exception('render failed'));
    await tester.pumpAndSettle();
    expect(shownUrl(), 'http://test/2');

    expect(find.text('failed'), findsNothing);

    await show(null);
    expect(shownUrl(), isNull);

    // Still in memory: back at once, without queueing.
    await show('http://test/2');
    expect(shownUrl(), 'http://test/2');
  });

  testWidgets('says so when the first thumbnail fails, and tries again later', (tester) async {
    final queue = ThumbnailQueue();
    Widget thumbnail() => Directionality(
          textDirection: TextDirection.ltr,
          child: QueuedThumbnail(
              url: 'http://test/1', queue: queue, failed: const Text('failed')),
        );
    final broken = await _pendingImage('http://test/1');
    await tester.pumpWidget(thumbnail());
    expect(find.text('failed'), findsNothing);
    broken.completeError(Exception('not a photo'));
    await tester.pumpAndSettle();
    expect(find.text('failed'), findsOneWidget);

    // Scrolled out of view and back.
    await tester.pumpWidget(const SizedBox());
    final image = (await tester.runAsync(() => createTestImage(width: 2)))!;
    (await _pendingImage('http://test/1')).complete(ImageInfo(image: image));
    await tester.pumpWidget(thumbnail());
    await tester.pumpAndSettle();
    expect(find.text('failed'), findsNothing);
    expect(find.byType(RawImage), findsOneWidget);
  });

  testWidgets('a full grid leaves connections for the editor', (tester) async {
    final client = _HangingClient();
    debugNetworkImageHttpClientProvider = () => client;
    final api = _FakeApi()
      ..photos = [for (var i = 0; i < 12; i++) Asset(id: '$i', name: '$i.jpg')];
    await tester.pumpWidget(MaterialApp(home: LibraryScreen(api: api, onDisconnect: () {})));
    await tester.pumpAndSettle();
    debugNetworkImageHttpClientProvider = null;
    expect(find.byIcon(Icons.broken_image_outlined), findsNothing);
    expect(client.requests, lessThan(6));
  });

  group('closing the editor', () {
    const original = 'http://test/api/libraries/lib/assets/a/thumbnail';
    String? editedUrl(WidgetTester tester) =>
        tester.widget<QueuedThumbnail>(find.byType(QueuedThumbnail).last).url;

    Future<void> openPhoto(WidgetTester tester, _FakeApi api) async {
      await _pendingImage(original);
      await _pendingImage('$original?edit=v1');
      await tester.pumpWidget(MaterialApp(home: LibraryScreen(api: api, onDisconnect: () {})));
      await tester.pumpAndSettle();
      expect(editedUrl(tester), '$original?edit=v1');
      await tester.tap(find.byIcon(Icons.tune));
      await tester.pumpAndSettle();
    }

    testWidgets('updates the grid only once the save has finished', (tester) async {
      final api = _FakeApi();
      await openPhoto(tester, api);
      await tester.tap(find.byTooltip('Reset all edits'));
      await tester.pageBack();
      await tester.pumpAndSettle();
      expect(editedUrl(tester), '$original?edit=v1');
      expect(find.byIcon(Icons.tune), findsOneWidget);

      api.deleted.complete();
      await tester.pumpAndSettle();
      expect(editedUrl(tester), isNull);
      expect(find.byIcon(Icons.tune), findsNothing);
    });

    testWidgets('leaves the grid alone when the edit failed to load', (tester) async {
      await openPhoto(tester, _FakeApi()..failLoad = true);
      await tester.pageBack();
      await tester.pumpAndSettle();
      expect(editedUrl(tester), '$original?edit=v1');
      expect(find.byIcon(Icons.tune), findsOneWidget);
    });
  });
}
