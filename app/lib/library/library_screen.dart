import 'dart:async';

import 'package:flutter/material.dart';

import '../api/shady_api.dart';
import '../brand_mark.dart';
import '../editor/editor_screen.dart';
import '../models/library.dart';
import 'edited_thumbnail.dart';

/// Grid of photos in one library, with a picker when several libraries are configured.
class LibraryScreen extends StatefulWidget {
  const LibraryScreen({super.key, required this.api, required this.onDisconnect});

  final ShadyApi api;

  /// Leave this server (shows the connect screen).
  final VoidCallback onDisconnect;

  @override
  State<LibraryScreen> createState() => _LibraryScreenState();
}

class _LibraryScreenState extends State<LibraryScreen> {
  List<PhotoLibrary> _libraries = [];
  PhotoLibrary? _library;
  final List<Asset> _assets = [];
  String? _cursor;
  bool _hasMore = true;
  bool _loading = false;
  ShadyException? _error;

  /// Bumped on every library switch so late responses for the old one are ignored.
  int _generation = 0;

  final _editedThumbnails = ThumbnailQueue();

  @override
  void initState() {
    super.initState();
    unawaited(_loadLibraries());
  }

  Future<void> _loadLibraries() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final libraries = await widget.api.libraries();
      if (!mounted) return;
      setState(() => _libraries = libraries);
      if (libraries.isNotEmpty) {
        final current = _library;
        await _select(current != null && libraries.contains(current) ? current : libraries.first);
      }
    } on ShadyException catch (e) {
      if (mounted) setState(() => _error = e);
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _select(PhotoLibrary library) async {
    _generation++;
    setState(() {
      _library = library;
      _assets.clear();
      _cursor = null;
      _hasMore = true;
      _error = null;
    });
    await _loadMore();
  }

  Future<void> _loadMore() async {
    final library = _library;
    if (library == null || !_hasMore || (_loading && _assets.isNotEmpty)) return;
    final generation = _generation;
    setState(() => _loading = true);
    try {
      final page = await widget.api.assets(library.id, cursor: _cursor);
      if (!mounted || generation != _generation) return;
      setState(() {
        _assets.addAll(page.assets);
        _cursor = page.nextCursor;
        _hasMore = page.nextCursor != null;
      });
    } on ShadyException catch (e) {
      if (mounted && generation == _generation) setState(() => _error = e);
    } finally {
      if (mounted && generation == _generation) setState(() => _loading = false);
    }
  }

  void _open(int index) {
    final library = _library!;
    final asset = _assets[index];
    unawaited(Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => EditorScreen(
        api: widget.api,
        library: library.id,
        asset: asset,
        onClosed: (saved) {
          // The save may finish after a refresh or a switch to another library.
          if (!mounted || _library != library) return;
          final i = _assets.indexWhere((a) => a.id == asset.id);
          if (i < 0) return;
          setState(() => _assets[i] =
              _assets[i].withEdit(edited: saved.edited, version: saved.version));
        },
      ),
    )));
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        leading: const Center(child: BrandMark()),
        title: _libraries.length > 1
            ? DropdownButtonHideUnderline(
                child: DropdownButton<PhotoLibrary>(
                  value: _library,
                  items: [
                    for (final l in _libraries)
                      DropdownMenuItem(value: l, child: Text(l.name)),
                  ],
                  onChanged: (l) {
                    if (l != null && l != _library) unawaited(_select(l));
                  },
                ),
              )
            : Text(_library?.name ?? 'Shady 16'),
        actions: [
          IconButton(
            tooltip: 'Refresh',
            icon: const Icon(Icons.refresh),
            onPressed: _loading ? null : () => unawaited(_loadLibraries()),
          ),
          IconButton(
            tooltip: 'Change server',
            icon: const Icon(Icons.logout),
            onPressed: widget.onDisconnect,
          ),
        ],
      ),
      body: _body(context),
    );
  }

  Widget _body(BuildContext context) {
    final error = _error;
    if (error != null && _assets.isEmpty) {
      return _Message(
        icon: error.isUnauthorized ? Icons.lock_outline : Icons.cloud_off,
        text: error.message,
        action: error.isUnauthorized
            ? FilledButton(onPressed: widget.onDisconnect, child: const Text('Sign in'))
            : FilledButton(
                onPressed: () => unawaited(_loadLibraries()),
                child: const Text('Try again')),
      );
    }
    if (_assets.isEmpty) {
      if (_loading) return const Center(child: CircularProgressIndicator());
      return _Message(
        icon: Icons.photo_library_outlined,
        text: _libraries.isEmpty ? 'No libraries configured' : 'No photos in this library',
      );
    }
    return GridView.builder(
      padding: const EdgeInsets.all(2),
      gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
        maxCrossAxisExtent: 180,
        mainAxisSpacing: 2,
        crossAxisSpacing: 2,
      ),
      itemCount: _assets.length,
      itemBuilder: (context, index) {
        if (index >= _assets.length - 30 && _hasMore && !_loading) {
          WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_loadMore()));
        }
        final asset = _assets[index];
        final version = asset.editVersion;
        return _Thumbnail(
          key: ValueKey(asset.id),
          url: widget.api.thumbnailUrl(_library!.id, asset.id),
          editedUrl: version == null
              ? null
              : widget.api.thumbnailUrl(_library!.id, asset.id, edit: version),
          queue: _editedThumbnails,
          asset: asset,
          onTap: () => _open(index),
        );
      },
    );
  }
}

class _Thumbnail extends StatelessWidget {
  const _Thumbnail({
    super.key,
    required this.url,
    required this.editedUrl,
    required this.queue,
    required this.asset,
    required this.onTap,
  });

  final String url;
  final String? editedUrl;
  final ThumbnailQueue queue;
  final Asset asset;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      button: true,
      label: '${asset.name}${asset.edited ? ', edited' : ''}',
      child: InkWell(
        onTap: onTap,
        child: Stack(
          fit: StackFit.expand,
          children: [
            ColoredBox(color: scheme.surfaceContainerHighest),
            Image.network(
              url,
              fit: BoxFit.cover,
              cacheWidth: thumbnailCacheWidth,
              excludeFromSemantics: true,
              errorBuilder: (_, __, ___) =>
                  Icon(Icons.broken_image_outlined, color: scheme.onSurfaceVariant),
            ),
            EditedThumbnail(url: editedUrl, queue: queue),
            if (asset.edited)
              Positioned(
                top: 6,
                right: 6,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: Colors.black.withValues(alpha: 0.55),
                    shape: BoxShape.circle,
                  ),
                  child: const Padding(
                    padding: EdgeInsets.all(4),
                    child: Icon(Icons.tune, size: 14, color: Colors.white),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Message extends StatelessWidget {
  const _Message({required this.icon, required this.text, this.action});

  final IconData icon;
  final String text;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(32),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 48, color: Theme.of(context).colorScheme.onSurfaceVariant),
            const SizedBox(height: 12),
            Text(text, textAlign: TextAlign.center),
            if (action != null) ...[const SizedBox(height: 16), action!],
          ],
        ),
      ),
    );
  }
}
