import 'dart:async';

import 'package:flutter/material.dart';

import 'api/shady_api.dart';
import 'library/library_screen.dart';
import 'settings/connect_screen.dart';
import 'settings/server_settings.dart';

class ShadyApp extends StatefulWidget {
  const ShadyApp({super.key});

  @override
  State<ShadyApp> createState() => _ShadyAppState();
}

class _ShadyAppState extends State<ShadyApp> {
  bool _loaded = false;
  ServerSettings? _settings;

  /// Kept so the connect screen can prefill the last address after a disconnect.
  ServerSettings? _last;

  @override
  void initState() {
    super.initState();
    unawaited(ServerSettings.load().then((s) {
      if (mounted) {
        setState(() {
          _settings = s;
          _last = s;
          _loaded = true;
        });
      }
    }));
  }

  Future<void> _disconnect() async {
    await ServerSettings.clear();
    if (mounted) setState(() => _settings = null);
  }

  @override
  Widget build(BuildContext context) {
    final settings = _settings;
    return MaterialApp(
      title: 'Shady 16',
      debugShowCheckedModeBanner: false,
      theme: _theme(),
      home: !_loaded
          ? const Scaffold(body: Center(child: CircularProgressIndicator()))
          : settings == null
              ? ConnectScreen(
                  initial: _last,
                  onConnected: (s) => setState(() {
                    _settings = s;
                    _last = s;
                  }),
                )
              : LibraryScreen(
                  key: ValueKey(settings.url.toString()),
                  api: ShadyApi(baseUrl: settings.url, token: settings.token),
                  onDisconnect: () => unawaited(_disconnect()),
                ),
    );
  }
}

/// The "Orchid" palette: one accent, dark chrome with a slight violet cast.
///
/// Dark and quiet, so the photo is the brightest thing on screen. The photo's
/// own surround stays neutral black (see the editor's preview area) so colours
/// read true. The roles are set explicitly: `fromSeed` alone would turn the
/// accent into a pale lilac. Design: docs/superpowers/specs/2026-12-18-orchid-palette-design.md.
abstract final class OrchidColors {
  static const accent = Color(0xFFB165C1);
  static const onAccent = Color(0xFF1A0F1C);
  static const accentContainer = Color(0xFF4B3050);
  static const onAccentContainer = Color(0xFFF3DBF2);
  static const inactiveTrack = Color(0xFF4A3D4C);
  static const chrome = Color(0xFF18131A);
  static const text = Color(0xFFEBE3ED);
  static const mutedText = Color(0xFFCBC2CE);
  static const divider = Color(0xFF463E49);
}

ThemeData _theme() {
  final scheme = ColorScheme.fromSeed(
    seedColor: OrchidColors.accent,
    brightness: Brightness.dark,
  ).copyWith(
    primary: OrchidColors.accent,
    onPrimary: OrchidColors.onAccent,
    primaryContainer: OrchidColors.accentContainer,
    onPrimaryContainer: OrchidColors.onAccentContainer,
    secondaryContainer: OrchidColors.accentContainer,
    onSecondaryContainer: OrchidColors.onAccentContainer,
    surface: OrchidColors.chrome,
    onSurface: OrchidColors.text,
    onSurfaceVariant: OrchidColors.mutedText,
    outlineVariant: OrchidColors.divider,
  );
  return ThemeData(
    colorScheme: scheme,
    useMaterial3: true,
    scaffoldBackgroundColor: scheme.surface,
    visualDensity: VisualDensity.standard,
    sliderTheme: const SliderThemeData(
      showValueIndicator: ShowValueIndicator.never,
      activeTrackColor: OrchidColors.accent,
      inactiveTrackColor: OrchidColors.inactiveTrack,
      thumbColor: OrchidColors.accent,
    ),
  );
}
