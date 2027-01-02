import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import '../models/library.dart';
import '../models/recipe.dart';

/// Thrown for any failed API call. [message] is safe to show to the user.
class ShadyException implements Exception {
  ShadyException(this.message, [this.status, this.retryAfter]);

  final String message;
  final int? status;

  /// How long the server asks to wait before the next try, if it says so in seconds.
  final Duration? retryAfter;

  bool get isUnauthorized => status == 401;

  @override
  String toString() => message;
}

class PreviewImage {
  PreviewImage(this.bytes, this.width, this.height);

  final Uint8List bytes;
  final int width;
  final int height;
}

class ExportedFile {
  ExportedFile(this.bytes, this.fileName, this.mimeType);

  final Uint8List bytes;
  final String fileName;
  final String mimeType;
}

enum ExportFormat {
  jpeg('JPEG'),
  png('PNG'),
  webp('WebP (lossless)'),
  tiff('TIFF');

  const ExportFormat(this.label);
  final String label;
}

/// Client for the Shady 16 server API (docs/api.md).
class ShadyApi {
  ShadyApi({required Uri baseUrl, this.token = '', http.Client? client})
      : baseUrl = baseUrl.path.endsWith('/')
            ? baseUrl
            : baseUrl.replace(path: '${baseUrl.path}/'),
        _client = client ?? http.Client();

  final Uri baseUrl;
  final String token;
  final http.Client _client;

  Map<String, String> get _headers => {
        if (token.isNotEmpty) 'Authorization': 'Bearer $token',
        'Content-Type': 'application/json',
      };

  Uri _uri(String path, [Map<String, String>? query]) {
    final uri = baseUrl.resolve('api/$path');
    return query == null || query.isEmpty
        ? uri
        : uri.replace(queryParameters: query);
  }

  String _asset(String library, String asset) =>
      'libraries/${Uri.encodeComponent(library)}/assets/${Uri.encodeComponent(asset)}';

  /// Returns whether the server requires a token. Throws if it is not a Shady 16 server.
  Future<bool> health() async {
    final json = await _json(await _send(() => _client.get(_uri('health'))));
    if (json is! Map<String, dynamic> || json['status'] != 'ok') {
      throw ShadyException('Not a Shady 16 server');
    }
    return json['auth_required'] == true;
  }

  Future<List<PhotoLibrary>> libraries() async {
    final json = await _get('libraries');
    return (json as List<dynamic>)
        .map((l) => PhotoLibrary.fromJson(l as Map<String, dynamic>))
        .toList();
  }

  Future<AssetPage> assets(String library,
      {String? cursor, int limit = 100}) async {
    final json = await _get('libraries/${Uri.encodeComponent(library)}/assets',
        {if (cursor != null) 'cursor': cursor, 'limit': '$limit'});
    return AssetPage.fromJson(json as Map<String, dynamic>);
  }

  /// Image URL with the token in the query, because image widgets cannot always send headers.
  /// Shows the original, or the saved edit when given its version as [edit].
  String thumbnailUrl(String library, String asset, {String? edit}) => _uri(
        '${_asset(library, asset)}/thumbnail',
        {if (edit != null) 'edit': edit, if (token.isNotEmpty) 'token': token},
      ).toString();

  Future<Recipe> getEdit(String library, String asset) async {
    final json = await _get('${_asset(library, asset)}/edit');
    return Recipe.fromJson(
        (json as Map<String, dynamic>)['recipe'] as Map<String, dynamic>);
  }

  /// Returns the version of the saved edit, or null if the server doesn't send one.
  Future<String?> saveEdit(
      String library, String asset, String name, Recipe recipe) async {
    final response = await _send(() => _client.put(
          _uri('${_asset(library, asset)}/edit'),
          headers: _headers,
          body: jsonEncode({'recipe': recipe.toJson(), 'name': name}),
        ));
    try {
      final json = jsonDecode(response.body);
      return json is Map<String, dynamic> ? json['edit_version'] as String? : null;
    } on FormatException {
      return null; // The edit is saved either way.
    }
  }

  Future<void> deleteEdit(String library, String asset) async {
    await _send(() => _client.delete(
          _uri('${_asset(library, asset)}/edit'),
          headers: _headers,
        ));
  }

  Future<PreviewImage> preview(
      String library, String asset, Recipe recipe, int maxSize) async {
    final response = await _send(() => _client.post(
          _uri('${_asset(library, asset)}/preview', {'max_size': '$maxSize'}),
          headers: _headers,
          body: jsonEncode(recipe.toJson()),
        ));
    return PreviewImage(
      response.bodyBytes,
      int.tryParse(response.headers['x-shady-width'] ?? '') ?? 0,
      int.tryParse(response.headers['x-shady-height'] ?? '') ?? 0,
    );
  }

  Future<ExportedFile> export(String library, String asset, Recipe recipe,
      ExportFormat format, int quality,
      {bool removeLocation = false}) async {
    final response = await _send(() => _client.post(
          _uri('${_asset(library, asset)}/export'),
          headers: _headers,
          body: jsonEncode({
            'recipe': recipe.toJson(),
            'format': format.name,
            'quality': quality,
            'remove_location': removeLocation,
          }),
        ));
    final disposition = response.headers['content-disposition'] ?? '';
    final match = RegExp(r'filename="([^"]+)"').firstMatch(disposition);
    return ExportedFile(
      response.bodyBytes,
      match?.group(1) ?? 'photo-edit.${format == ExportFormat.jpeg ? 'jpg' : format.name}',
      response.headers['content-type'] ?? 'application/octet-stream',
    );
  }

  Future<Object?> _get(String path, [Map<String, String>? query]) async =>
      _json(await _send(() => _client.get(_uri(path, query), headers: _headers)));

  Future<http.Response> _send(Future<http.Response> Function() request) async {
    final http.Response response;
    try {
      response = await request();
    } on Exception catch (e) {
      throw ShadyException('Cannot reach the server ($e)');
    }
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return response;
    }
    var message = 'Server error ${response.statusCode}';
    try {
      final body = jsonDecode(response.body);
      if (body is Map<String, dynamic> && body['error'] is String) {
        message = body['error'] as String;
      }
    } on FormatException {
      // Not JSON; keep the generic message.
    }
    final wait = response.headers['retry-after'] ?? '';
    throw ShadyException(
      message,
      response.statusCode,
      RegExp(r'^\d{1,9}$').hasMatch(wait) ? Duration(seconds: int.parse(wait)) : null,
    );
  }

  Future<Object?> _json(http.Response response) async {
    try {
      return jsonDecode(response.body);
    } on FormatException {
      throw ShadyException('Unexpected response from the server');
    }
  }
}
