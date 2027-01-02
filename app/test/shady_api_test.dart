import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:shady/api/shady_api.dart';

void main() {
  Future<ShadyException> refusal(Map<String, String> headers) async {
    final client = MockClient((_) async => http.Response('{"error":"Wait"}', 429, headers: headers));
    final api = ShadyApi(baseUrl: Uri.parse('http://localhost:8080'), client: client);
    try {
      await api.libraries();
    } on ShadyException catch (e) {
      return e;
    }
    fail('The request should have failed');
  }

  test('a refusal says how long to wait', () async {
    final e = await refusal({'retry-after': '40'});
    expect((e.message, e.status, e.retryAfter), ('Wait', 429, const Duration(seconds: 40)));
  });

  test('a wait that is no whole number of seconds is left out', () async {
    for (final value in [null, '', '-5', '1.5', '0x10', 'Wed, 21 Oct 2026 07:28:00 GMT']) {
      expect((await refusal({if (value != null) 'retry-after': value})).retryAfter, isNull, reason: '$value');
    }
  });
}
