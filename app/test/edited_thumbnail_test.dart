import 'dart:async';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/library/edited_thumbnail.dart';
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

class _FakeApi extends ShadyApi {
  _FakeApi() : super(baseUrl: Uri.parse('http://test'));

  bool failLoad = false;
  final deleted = Completer<void>();

  @override
  Future<List<PhotoLibrary>> libraries() async =>
      const [PhotoLibrary(id: 'lib', name: 'Photos', kind: 'folder')];

  @override
  Future<AssetPage> assets(String library, {String? cursor, int limit = 100}) async =>
      const AssetPage([Asset(id: 'a', name: 'a.jpg', edited: true, editVersion: 'v1')], null);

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

  test('the queue runs two at a time and skips jobs that left', () async {
    final queue = ThumbnailQueue();
    final jobs = List.generate(4, (_) => Completer<void>());
    final started = <int>[];
    final leave = [
      for (var i = 0; i < 4; i++)
        queue.add(() {
          started.add(i);
          return jobs[i].future;
        }),
    ];
    await pumpEventQueue();
    expect(started, [0, 1]);

    leave[2]();
    leave[0](); // Already running: keeps its place until done.
    await pumpEventQueue();
    expect(started, [0, 1]);

    jobs[0].complete();
    await pumpEventQueue();
    expect(started, [0, 1, 3]);
  });

  testWidgets('shows each version once loaded, and nothing without an edit', (tester) async {
    final image = (await tester.runAsync(() => createTestImage(width: 2)))!;
    final queue = ThumbnailQueue();
    Future<void> show(String? url) => tester.pumpWidget(Directionality(
          textDirection: TextDirection.ltr,
          child: EditedThumbnail(url: url, queue: queue),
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

    await show(null);
    expect(shownUrl(), isNull);

    // Still in memory: back at once, without queueing.
    await show('http://test/2');
    expect(shownUrl(), 'http://test/2');
  });

  group('closing the editor', () {
    const original = 'http://test/api/libraries/lib/assets/a/thumbnail';
    String? editedUrl(WidgetTester tester) =>
        tester.widget<EditedThumbnail>(find.byType(EditedThumbnail)).url;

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
