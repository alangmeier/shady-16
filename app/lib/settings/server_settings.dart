import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'network_address.dart';

/// Where the Shady 16 server is and how to authenticate. Persisted on the device.
class ServerSettings {
  const ServerSettings({required this.url, this.token = ''});

  final Uri url;
  final String token;

  static const _urlKey = 'server_url';
  static const _tokenKey = 'server_token';

  /// The saved server, or on the web the server that served the page.
  static Future<ServerSettings?> load() async {
    final prefs = await SharedPreferences.getInstance();
    final saved = prefs.getString(_urlKey);
    final token = prefs.getString(_tokenKey) ?? '';
    if (saved != null) {
      final url = Uri.tryParse(saved);
      if (url != null) return ServerSettings(url: url, token: token);
    }
    if (kIsWeb) {
      // The web app is served by the Shady 16 server itself: use the page's directory.
      final page = Uri.base;
      final dir = page.path.substring(0, page.path.lastIndexOf('/') + 1);
      final url = Uri(
          scheme: page.scheme, host: page.host, port: page.port, path: dir);
      return ServerSettings(url: url, token: token);
    }
    return null;
  }

  Future<void> save() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_urlKey, url.toString());
    await prefs.setString(_tokenKey, token);
  }

  static Future<void> clear() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.remove(_urlKey);
    await prefs.remove(_tokenKey);
  }

  /// Accepts `host:port` or a full URL. Without a scheme, addresses on the home network or a VPN
  /// get `http`, and public ones `https`, so that the token isn't sent in clear text.
  static Uri? parseUrl(String input) {
    final text = input.trim();
    final typed = Uri.tryParse(text.contains('://') ? text : 'http://$text');
    if (typed == null || typed.host.isEmpty) return null;
    if (!typed.isScheme('http') && !typed.isScheme('https')) return null;
    if (text.contains('://') || isPrivateHost(typed.host)) return typed;
    return Uri.parse('https://$text');
  }
}
