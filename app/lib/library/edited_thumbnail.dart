import 'dart:async';

import 'package:flutter/material.dart';

/// Decoded width of the grid's thumbnails, in pixels.
const thumbnailCacheWidth = 360;

/// Runs at most two jobs at a time, in order. The server renders edited thumbnails on demand,
/// and slow ones must not take the browser's few connections from originals and previews.
class ThumbnailQueue {
  static const _limit = 2;

  final _waiting = <Future<void> Function()>[];
  int _running = 0;

  /// Starts [job] when its turn comes, never synchronously. The returned callback drops it if
  /// it hasn't started.
  VoidCallback add(Future<void> Function() job) {
    _waiting.add(job);
    scheduleMicrotask(_next);
    return () => _waiting.remove(job);
  }

  void _next() {
    while (_running < _limit && _waiting.isNotEmpty) {
      final job = _waiting.removeAt(0);
      _running++;
      unawaited(job().whenComplete(() {
        _running--;
        _next();
      }));
    }
  }
}

/// The edited thumbnail at [url], or nothing while there is none to show. Lies on top of the
/// original, which stays visible until this has loaded and when it fails.
class EditedThumbnail extends StatefulWidget {
  const EditedThumbnail({super.key, required this.url, required this.queue});

  /// Null when the photo has no edit.
  final String? url;
  final ThumbnailQueue queue;

  @override
  State<EditedThumbnail> createState() => _EditedThumbnailState();
}

class _EditedThumbnailState extends State<EditedThumbnail> {
  /// The newest version that has loaded.
  ImageProvider? _shown;
  VoidCallback? _leaveQueue;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(EditedThumbnail oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.url != oldWidget.url) _load();
  }

  @override
  void dispose() {
    _leaveQueue?.call();
    super.dispose();
  }

  void _load() {
    _leaveQueue?.call();
    _leaveQueue = null;
    final url = widget.url;
    if (url == null) {
      _shown = null;
      return;
    }
    final image = ResizeImage(NetworkImage(url), width: thumbnailCacheWidth);
    if (_isLoaded(image)) {
      _shown = image;
      return;
    }
    _leaveQueue = widget.queue.add(() async {
      var ok = true;
      await precacheImage(image, context, onError: (_, __) => ok = false);
      if (!ok) {
        // Forget the failure, so the photo gets another try when it scrolls back into view.
        unawaited(image.evict());
      } else if (mounted && widget.url == url) {
        setState(() => _shown = image);
      }
    });
  }

  /// Whether [image] is still in memory, as after scrolling back: no need to queue then.
  bool _isLoaded(ImageProvider image) {
    var loaded = false;
    // Network images know their key at once, so this callback runs synchronously.
    unawaited(image.obtainKey(ImageConfiguration.empty).then((key) {
      final status = PaintingBinding.instance.imageCache.statusForKey(key);
      loaded = status.tracked && !status.pending;
    }));
    return loaded;
  }

  @override
  Widget build(BuildContext context) {
    final shown = _shown;
    if (shown == null) return const SizedBox.shrink();
    return Image(
      image: shown,
      fit: BoxFit.cover,
      gaplessPlayback: true,
      excludeFromSemantics: true,
      errorBuilder: (_, __, ___) => const SizedBox.shrink(),
    );
  }
}
