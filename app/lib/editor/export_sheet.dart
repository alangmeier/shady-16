import 'package:flutter/material.dart';
import 'package:share_plus/share_plus.dart';

import '../api/shady_api.dart';
import 'editor_controller.dart';

/// Bottom sheet to pick a format and export the edited photo at full resolution.
Future<void> showExportSheet(BuildContext context, EditorController controller) {
  return showModalBottomSheet<void>(
    context: context,
    showDragHandle: true,
    // As tall as its content, which scrolls on very small screens.
    isScrollControlled: true,
    useSafeArea: true,
    // Keeps the switch close to its text on wide screens.
    constraints: const BoxConstraints(maxWidth: 440),
    builder: (_) => _ExportSheet(controller: controller),
  );
}

class _ExportSheet extends StatefulWidget {
  const _ExportSheet({required this.controller});

  final EditorController controller;

  @override
  State<_ExportSheet> createState() => _ExportSheetState();
}

class _ExportSheetState extends State<_ExportSheet> {
  ExportFormat _format = ExportFormat.jpeg;
  double _quality = 92;
  bool _removeLocation = false;
  bool _busy = false;
  String? _error;

  Future<void> _export() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    final c = widget.controller;
    final navigator = Navigator.of(context);
    try {
      final file = await c.api.export(
          c.library, c.asset.id, c.recipe, _format, _quality.round(),
          removeLocation: _removeLocation);
      await SharePlus.instance.share(ShareParams(
        files: [XFile.fromData(file.bytes, mimeType: file.mimeType, name: file.fileName)],
        fileNameOverrides: [file.fileName],
      ));
      if (mounted) navigator.pop();
    } on ShadyException catch (e) {
      if (mounted) setState(() => _error = e.message);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return SafeArea(
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text('Export', style: theme.textTheme.titleLarge),
            const SizedBox(height: 4),
            Text('Full resolution. Your original stays untouched.',
                style: theme.textTheme.bodySmall),
            const SizedBox(height: 16),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final f in ExportFormat.values)
                  ChoiceChip(
                    label: Text(f.label),
                    selected: _format == f,
                    onSelected: _busy ? null : (_) => setState(() => _format = f),
                  ),
              ],
            ),
            if (_format == ExportFormat.jpeg) ...[
              const SizedBox(height: 16),
              Text('Quality ${_quality.round()}'),
              Slider(
                value: _quality,
                min: 50,
                max: 100,
                divisions: 50,
                onChanged: _busy ? null : (v) => setState(() => _quality = v),
              ),
            ],
            const SizedBox(height: 8),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text('Remove location from metadata', style: theme.textTheme.bodyMedium),
              value: _removeLocation,
              onChanged: _busy ? null : (v) => setState(() => _removeLocation = v),
            ),
            if (_error != null) ...[
              const SizedBox(height: 8),
              Text(_error!, style: TextStyle(color: theme.colorScheme.error)),
            ],
            const SizedBox(height: 16),
            FilledButton.icon(
              onPressed: _busy ? null : _export,
              icon: _busy
                  ? const SizedBox.square(
                      dimension: 18, child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.ios_share),
              label: Text(_busy ? 'Exporting…' : 'Export'),
            ),
          ],
        ),
      ),
    );
  }
}
