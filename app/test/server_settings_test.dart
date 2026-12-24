import 'package:flutter_test/flutter_test.dart';
import 'package:shady/settings/server_settings.dart';

void main() {
  String? parsed(String input) => ServerSettings.parseUrl(input)?.toString();

  test('a public host name gets https', () {
    expect(parsed('photos.example.com'), 'https://photos.example.com');
    expect(parsed(' photos.example.com:8443/shady/ '), 'https://photos.example.com:8443/shady/');
    expect(parsed('203.0.113.7:8080'), 'https://203.0.113.7:8080');
  });

  test('localhost, LAN and VPN addresses keep http', () {
    for (final host in [
      'localhost:8080',
      '127.0.0.1:8080',
      '192.168.1.10:8080',
      '10.0.0.5',
      '172.16.0.1',
      '172.31.255.1',
      '169.254.1.1',
      '100.64.0.1:8080',
      '100.127.1.1',
      '[::1]:8080',
      '[fd12:3456::1]:8080',
      '[fe80::1]',
      'nas:8080',
      'nas.local',
      'NAS.Local',
      'photos.home.arpa',
      'photos.internal',
      'nas.lan',
      'nas.fritz.box',
      'nas.tail1234.ts.net',
    ]) {
      expect(ServerSettings.parseUrl(host)?.scheme, 'http', reason: host);
    }
  });

  test('look-alikes of local addresses are public', () {
    for (final host in [
      '172.32.0.1',
      '100.128.0.1',
      '192.169.0.1',
      '[2001:db8::1]',
      '192.168.1.10.example.com',
      'localhost.example.com',
      'mylocal.com',
    ]) {
      expect(ServerSettings.parseUrl(host)?.scheme, 'https', reason: host);
    }
  });

  test('a typed scheme is kept', () {
    expect(parsed('http://photos.example.com'), 'http://photos.example.com');
    expect(parsed('https://192.168.1.10'), 'https://192.168.1.10');
  });

  test('nonsense is refused', () {
    for (final input in ['', '   ', 'http://', ':8080', 'ftp://nas']) {
      expect(ServerSettings.parseUrl(input), isNull, reason: input);
    }
  });
}
