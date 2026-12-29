import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:shady/api/shady_api.dart';
import 'package:shady/editor/editor_controller.dart';
import 'package:shady/models/library.dart';
import 'package:shady/models/recipe.dart';

/// Each save waits until the test completes it.
class _FakeApi extends ShadyApi {
  _FakeApi() : super(baseUrl: Uri.parse('http://test'));

  final saves = <(Recipe, Completer<String?>)>[];

  @override
  Future<Recipe> getEdit(String library, String asset) async => const Recipe();

  @override
  Future<PreviewImage> preview(
          String library, String asset, Recipe recipe, int maxSize) async =>
      PreviewImage(Uint8List(0), 3, 2);

  @override
  Future<String?> saveEdit(String library, String asset, String name, Recipe recipe) {
    final done = Completer<String?>();
    saves.add((recipe, done));
    return done.future;
  }
}

void main() {
  const first = Recipe(quarterTurns: 1);
  const second = Recipe(quarterTurns: 2);

  Future<(EditorController, _FakeApi)> load() async {
    final api = _FakeApi();
    final c = EditorController(
      api: api,
      library: 'lib',
      asset: const Asset(id: 'a', name: 'a.jpg'),
    );
    await c.load();
    return (c, api);
  }

  test('flush waits for a running save, then saves the newer recipe', () async {
    final (c, api) = await load();
    c.apply(first);
    unawaited(c.flush());
    c.apply(second);
    var flushed = false;
    final flush = c.flush().then((_) => flushed = true);
    c.dispose(); // The editor is gone before its last save finishes.
    await pumpEventQueue();
    expect(api.saves.map((s) => s.$1), [first]);

    api.saves[0].$2.complete('v1');
    await pumpEventQueue();
    expect(api.saves.map((s) => s.$1), [first, second]);
    expect(flushed, isFalse);

    api.saves[1].$2.complete('v2');
    await flush;
    expect(c.lastSave, (edited: true, version: 'v2'));
  });

  test('nothing to report when nothing was saved', () async {
    final (c, api) = await load();
    await c.flush();
    expect(api.saves, isEmpty);
    expect(c.lastSave, isNull);

    c.apply(first);
    final flush = c.flush();
    api.saves.single.$2.completeError(ShadyException('Offline'));
    await flush;
    expect(api.saves, hasLength(1));
    expect(c.lastSave, isNull);
    expect(c.hasUnsavedChanges, isTrue);
    c.dispose();
  });

  test('the edit version is optional in server responses', () async {
    final json = {'id': 'a', 'name': 'a.jpg', 'edited': true};
    expect(Asset.fromJson({...json, 'edit_version': 'v1'}).editVersion, 'v1');
    expect(Asset.fromJson(json).editVersion, isNull);

    Future<String?> save(String body) => ShadyApi(
          baseUrl: Uri.parse('http://test'),
          client: MockClient((_) async => http.Response(body, 200)),
        ).saveEdit('lib', 'a', 'a.jpg', first);
    expect(await save('{"edit_version": "v1"}'), 'v1');
    expect(await save('{}'), isNull);
    expect(await save(''), isNull);
  });

  test('the thumbnail URL names the edit only when given one', () {
    final api = ShadyApi(baseUrl: Uri.parse('http://test'), token: 't');
    expect(Uri.parse(api.thumbnailUrl('lib', 'a')).queryParameters, {'token': 't'});
    expect(Uri.parse(api.thumbnailUrl('lib', 'a', edit: 'v 1')).queryParameters,
        {'edit': 'v 1', 'token': 't'});
  });
}
