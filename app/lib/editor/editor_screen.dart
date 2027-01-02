import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../api/shady_api.dart';
import '../models/library.dart';
import 'adjustment_panels.dart';
import 'crop_overlay.dart';
import 'editor_controller.dart';
import 'export_sheet.dart';
import 'straighten_grid.dart';

/// Width from which controls sit beside the photo instead of below it.
const _wideLayout = 840.0;

class EditorScreen extends StatefulWidget {
  const EditorScreen({
    super.key,
    required this.api,
    required this.library,
    required this.asset,
    required this.onClosed,
  });

  final ShadyApi api;
  final String library;
  final Asset asset;

  /// Called after the editor closed and its last save finished, if anything was saved
  /// (to update the library's badge and thumbnail).
  final ValueChanged<SavedEdit> onClosed;

  @override
  State<EditorScreen> createState() => _EditorScreenState();
}

class _EditorScreenState extends State<EditorScreen> {
  late final EditorController _controller = EditorController(
    api: widget.api,
    library: widget.library,
    asset: widget.asset,
  );
  SavedEdit? _reported;

  @override
  void initState() {
    super.initState();
    unawaited(_controller.load());
  }

  @override
  void dispose() {
    // Safety net; normally already flushed when the route was popped.
    unawaited(_saveAndReport());
    _controller.dispose();
    super.dispose();
  }

  /// Usually finishes after the editor is gone, so it must not touch the context.
  Future<void> _saveAndReport() async {
    final onClosed = widget.onClosed;
    await _controller.flush();
    final saved = _controller.lastSave;
    if (saved == null || saved == _reported) return;
    _reported = saved;
    onClosed(saved);
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      onPopInvokedWithResult: (didPop, _) {
        if (didPop) unawaited(_saveAndReport());
      },
      child: _shortcuts(context),
    );
  }

  Widget _shortcuts(BuildContext context) {
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyZ, control: true): _controller.undo,
        const SingleActivator(LogicalKeyboardKey.keyZ, meta: true): _controller.undo,
        const SingleActivator(LogicalKeyboardKey.keyZ, control: true, shift: true):
            _controller.redo,
        const SingleActivator(LogicalKeyboardKey.keyZ, meta: true, shift: true):
            _controller.redo,
      },
      child: Focus(
        autofocus: true,
        onKeyEvent: _onKey,
        child: ListenableBuilder(
          listenable: _controller,
          builder: (context, _) => Scaffold(
            appBar: _appBar(context),
            body: LayoutBuilder(builder: (context, constraints) {
              final wide = constraints.maxWidth >= _wideLayout;
              final preview = _PreviewArea(controller: _controller, compact: !wide);
              if (wide) {
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Expanded(child: preview),
                    const VerticalDivider(width: 1),
                    SizedBox(width: 340, child: _SidePanel(controller: _controller)),
                  ],
                );
              }
              return Column(
                children: [
                  Expanded(child: preview),
                  _BottomPanel(
                    controller: _controller,
                    height: math.min(300, constraints.maxHeight * 0.42),
                  ),
                ],
              );
            }),
          ),
        ),
      ),
    );
  }

  /// Holding backslash shows the original, like holding the compare button.
  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event.logicalKey != LogicalKeyboardKey.backslash) return KeyEventResult.ignored;
    if (event is KeyDownEvent) {
      _controller.startCompare();
    } else if (event is KeyUpEvent) {
      _controller.endCompare();
    }
    return KeyEventResult.handled;
  }

  PreferredSizeWidget _appBar(BuildContext context) {
    final c = _controller;
    return AppBar(
      title: Text(widget.asset.name.split('/').last, overflow: TextOverflow.ellipsis),
      actions: [
        IconButton(
          tooltip: 'Undo',
          icon: const Icon(Icons.undo),
          onPressed: c.canUndo && !c.cropping ? c.undo : null,
        ),
        IconButton(
          tooltip: 'Redo',
          icon: const Icon(Icons.redo),
          onPressed: c.canRedo && !c.cropping ? c.redo : null,
        ),
        IconButton(
          tooltip: 'Reset all edits',
          icon: const Icon(Icons.restart_alt),
          onPressed: c.recipe.isIdentity || c.cropping ? null : c.reset,
        ),
        IconButton(
          tooltip: 'Export',
          icon: const Icon(Icons.ios_share),
          onPressed: c.cropping ? null : () => showExportSheet(context, c),
        ),
        const SizedBox(width: 8),
      ],
    );
  }
}

class _PreviewArea extends StatelessWidget {
  const _PreviewArea({required this.controller, required this.compact});

  final EditorController controller;

  /// Narrow layout, with the controls below the photo.
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final preview = c.shownPreview;
    final dpr = MediaQuery.devicePixelRatioOf(context);
    return ColoredBox(
      color: Colors.black,
      child: LayoutBuilder(builder: (context, constraints) {
        final side = math.max(constraints.maxWidth, constraints.maxHeight) * dpr;
        // Not during build: this may start a request that notifies listeners.
        WidgetsBinding.instance.addPostFrameCallback((_) => c.setViewportSize(side));

        Widget image = preview == null
            ? const SizedBox.shrink()
            : Image.memory(
                preview.bytes,
                fit: BoxFit.contain,
                gaplessPlayback: true,
                semanticLabel: c.comparing ? 'Original photo' : 'Edited photo',
              );
        if (preview != null && !c.cropping) {
          image = _ZoomablePhoto(
            size: Size(preview.width.toDouble(), preview.height.toDouble()),
            showGrid: c.straightening,
            child: image,
          );
          // Press and hold the photo to see the original. The Listener ends the compare
          // however the press ends, even if the long press was taken over by a pinch.
          image = Listener(
            onPointerUp: (_) => c.endCompare(),
            onPointerCancel: (_) => c.endCompare(),
            child: GestureDetector(
              onLongPressStart: (_) => c.startCompare(),
              onLongPressEnd: (_) => c.endCompare(),
              child: image,
            ),
          );
        }

        // Room to grab a full-size crop frame next to the edge of a phone's screen.
        final margin = EdgeInsets.all(c.cropping && compact ? 24 : 12);
        return Stack(
          fit: StackFit.expand,
          children: [
            Padding(padding: margin, child: image),
            if (preview != null && c.cropping)
              CropOverlay(
                imageSize: Size(preview.width.toDouble(), preview.height.toDouble()),
                margin: margin,
                crop: c.draftCrop,
                aspect: c.cropAspect,
                gridDivisions: c.straightening ? StraightenGrid.divisions : 3,
                onChanged: c.updateCrop,
              ),
            if (preview == null && c.error == null)
              const Center(child: CircularProgressIndicator()),
            if (c.comparing)
              const Align(alignment: Alignment.topCenter, child: _OriginalTag()),
            if (preview != null && c.canCompare)
              PositionedDirectional(
                end: 20,
                bottom: 20,
                child: _CompareButton(controller: c),
              ),
            if ((c.loading || c.originalLoading) && preview != null)
              const Align(
                alignment: Alignment.topCenter,
                child: LinearProgressIndicator(minHeight: 2),
              ),
            if (c.error != null)
              Align(
                alignment: Alignment.bottomCenter,
                child: _ErrorBanner(message: c.error!),
              ),
          ],
        );
      }),
    );
  }
}

/// The photo with zoom and pan, and the level grid on top while straightening.
class _ZoomablePhoto extends StatefulWidget {
  const _ZoomablePhoto({required this.size, required this.showGrid, required this.child});

  /// Pixel size of the photo.
  final Size size;
  final bool showGrid;
  final Widget child;

  @override
  State<_ZoomablePhoto> createState() => _ZoomablePhotoState();
}

class _ZoomablePhotoState extends State<_ZoomablePhoto> {
  final _zoom = TransformationController();

  @override
  void dispose() {
    _zoom.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      fit: StackFit.expand,
      children: [
        InteractiveViewer(
          transformationController: _zoom,
          maxScale: 6,
          child: Center(child: widget.child),
        ),
        if (widget.showGrid) StraightenGrid(photoSize: widget.size, zoom: _zoom),
      ],
    );
  }
}

/// Shown on the photo while it displays the original.
class _OriginalTag extends StatelessWidget {
  const _OriginalTag();

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Semantics(
      liveRegion: true,
      child: Container(
        margin: const EdgeInsets.only(top: 24),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 5),
        decoration: BoxDecoration(
          color: theme.colorScheme.surface.withValues(alpha: 0.85),
          borderRadius: BorderRadius.circular(14),
        ),
        child: Text('Original', style: theme.textTheme.labelLarge),
      ),
    );
  }
}

/// Hold to see the original; release to return to the edit. Keyboard and screen-reader
/// users toggle it with a tap instead.
class _CompareButton extends StatelessWidget {
  const _CompareButton({required this.controller});

  final EditorController controller;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final scheme = Theme.of(context).colorScheme;
    final on = c.comparing;
    return Tooltip(
      message: 'Hold to see the original (\\)',
      child: Semantics(
        button: true,
        toggled: on,
        label: 'Show original',
        onTap: on ? c.endCompare : c.startCompare,
        excludeSemantics: true,
        child: Listener(
          onPointerDown: (_) => c.startCompare(),
          onPointerUp: (_) => c.endCompare(),
          onPointerCancel: (_) => c.endCompare(),
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            child: Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: on ? scheme.primary : scheme.surface.withValues(alpha: 0.72),
              ),
              child: Icon(
                Icons.compare,
                size: 22,
                color: on ? scheme.onPrimary : scheme.onSurface,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _ErrorBanner extends StatelessWidget {
  const _ErrorBanner({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      liveRegion: true,
      child: Container(
        margin: const EdgeInsets.all(12),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: BoxDecoration(
          color: scheme.errorContainer,
          borderRadius: BorderRadius.circular(8),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.error_outline, color: scheme.onErrorContainer, size: 18),
            const SizedBox(width: 8),
            Flexible(
              child: Text(message, style: TextStyle(color: scheme.onErrorContainer)),
            ),
          ],
        ),
      ),
    );
  }
}

/// Wide screens: every section stacked in one scrollable column. Each section
/// folds open and closed from its header; all start open.
class _SidePanel extends StatelessWidget {
  const _SidePanel({required this.controller});

  final EditorController controller;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return ListView(
      padding: const EdgeInsets.symmetric(vertical: 8),
      children: [
        for (final section in EditorSection.values)
          ExpansionTile(
            // Keeps each section's open/closed state while the panel scrolls.
            key: PageStorageKey<EditorSection>(section),
            initiallyExpanded: true,
            shape: const Border(),
            collapsedShape: const Border(),
            tilePadding: const EdgeInsetsDirectional.only(start: 16, end: 12),
            minTileHeight: 48,
            leading: Icon(section.icon, size: 18),
            iconColor: theme.colorScheme.onSurfaceVariant,
            collapsedIconColor: theme.colorScheme.onSurfaceVariant,
            title: Text(section.label, style: theme.textTheme.titleSmall),
            childrenPadding: const EdgeInsets.only(bottom: 8),
            children: [SectionControls(controller: controller, section: section)],
          ),
      ],
    );
  }
}

/// Narrow screens: one section at a time, picked with tabs.
class _BottomPanel extends StatelessWidget {
  const _BottomPanel({required this.controller, required this.height});

  final EditorController controller;
  final double height;

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      top: false,
      child: SizedBox(
        height: height,
        child: DefaultTabController(
          length: EditorSection.values.length,
          child: Column(
            children: [
              TabBar(
                tabs: [
                  for (final s in EditorSection.values)
                    Tab(icon: Icon(s.icon, size: 20), text: s.label, height: 56),
                ],
              ),
              Expanded(
                child: TabBarView(
                  children: [
                    for (final s in EditorSection.values)
                      SingleChildScrollView(
                        padding: const EdgeInsets.only(top: 8, bottom: 8),
                        child: SectionControls(controller: controller, section: s),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
