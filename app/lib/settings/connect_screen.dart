import 'package:flutter/material.dart';

import '../api/shady_api.dart';
import '../brand_mark.dart';
import 'network_address.dart';
import 'server_settings.dart';

/// First-run screen on mobile (and on the web when a token is needed): where is the server?
class ConnectScreen extends StatefulWidget {
  const ConnectScreen({super.key, required this.onConnected, this.initial});

  final ValueChanged<ServerSettings> onConnected;
  final ServerSettings? initial;

  @override
  State<ConnectScreen> createState() => _ConnectScreenState();
}

class _ConnectScreenState extends State<ConnectScreen> {
  late final _url = TextEditingController(text: widget.initial?.url.toString() ?? '');
  late final _token = TextEditingController(text: widget.initial?.token ?? '');
  bool _busy = false;
  String? _error;

  @override
  void dispose() {
    _url.dispose();
    _token.dispose();
    super.dispose();
  }

  /// The public host that would get the token over plain HTTP, if any.
  String? _exposedTo() {
    final url = ServerSettings.parseUrl(_url.text);
    if (url == null || _token.text.trim().isEmpty) return null;
    return url.isScheme('http') && !isPrivateHost(url.host) ? url.host : null;
  }

  Future<void> _connect() async {
    final url = ServerSettings.parseUrl(_url.text);
    if (url == null) {
      setState(() => _error = 'Enter the server address, for example 192.168.1.10:8080');
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final settings = ServerSettings(url: url, token: _token.text.trim());
    final api = ShadyApi(baseUrl: url, token: settings.token);
    try {
      final needsToken = await api.health();
      if (needsToken && settings.token.isEmpty) {
        throw ShadyException('This server needs a token');
      }
      await api.libraries(); // Verifies the token.
      await settings.save();
      if (mounted) widget.onConnected(settings);
    } on ShadyException catch (e) {
      if (mounted) setState(() => _error = e.isUnauthorized ? 'Wrong token' : e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 400),
              child: AutofillGroup(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Align(alignment: AlignmentDirectional.centerStart, child: BrandMark(height: 56)),
                    const SizedBox(height: 16),
                    Text('Shady 16', style: theme.textTheme.headlineMedium),
                    const SizedBox(height: 4),
                    Text('Connect to your Shady 16 server.', style: theme.textTheme.bodyMedium),
                    const SizedBox(height: 24),
                    TextField(
                      controller: _url,
                      keyboardType: TextInputType.url,
                      autocorrect: false,
                      textInputAction: TextInputAction.next,
                      decoration: const InputDecoration(
                        labelText: 'Server address',
                        hintText: '192.168.1.10:8080',
                        border: OutlineInputBorder(),
                      ),
                    ),
                    const SizedBox(height: 12),
                    TextField(
                      controller: _token,
                      obscureText: true,
                      autocorrect: false,
                      autofillHints: const [AutofillHints.password],
                      textInputAction: TextInputAction.done,
                      onSubmitted: (_) => _busy ? null : _connect(),
                      decoration: const InputDecoration(
                        labelText: 'Token (if the server has one)',
                        border: OutlineInputBorder(),
                      ),
                    ),
                    ListenableBuilder(
                      listenable: Listenable.merge([_url, _token]),
                      builder: (context, _) {
                        final host = _exposedTo();
                        return host == null ? const SizedBox.shrink() : _UnencryptedWarning(host: host);
                      },
                    ),
                    if (_error != null) ...[
                      const SizedBox(height: 12),
                      Text(_error!, style: TextStyle(color: theme.colorScheme.error)),
                    ],
                    const SizedBox(height: 20),
                    FilledButton(
                      onPressed: _busy ? null : _connect,
                      child: Text(_busy ? 'Connecting…' : 'Connect'),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Tells, but doesn't stop, someone about to send the token in clear text.
class _UnencryptedWarning extends StatelessWidget {
  const _UnencryptedWarning({required this.host});

  final String host;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(Icons.lock_open, size: 20, color: theme.colorScheme.primary),
          const SizedBox(width: 12),
          Expanded(
            child: Semantics(
              liveRegion: true,
              child: Text(
                'Not encrypted: others can read your token and photos on the way to $host. '
                'Use https:// if your server supports it.',
                style: theme.textTheme.bodySmall,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
