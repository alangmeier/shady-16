import 'dart:async';

import 'package:flutter/material.dart';

/// Decoded width of the grid's thumbnails, in pixels.
const thumbnailCacheWidth = 360;

/// Runs a few jobs at a time, in order. The server makes missing thumbnails on demand, which is
/// slow for large photos, and browsers open only six connections to a server. Without a limit, a
/// screenful of thumbnails would take them all, and a photo opened meanwhile would have to wait.
class ThumbnailQueue {
  static const limit = 4;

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
    while (_running < limit && _waiting.isNotEmpty) {
      final job = _waiting.removeAt(0);
      _running++;
      unawaited(job().whenComplete(() {
        _running--;
        _next();
      }));
    }
  }
}

/// The thumbnail at [url], loaded when its turn in the [queue] comes. Shows nothing until then,
/// or the previous one if [url] changed.
class QueuedThumbnail extends StatefulWidget {
  const QueuedThumbnail({super.key, required this.url, required this.queue, this.failed});

  /// Null when there is none to show.
  final String? url;
  final ThumbnailQueue queue;

  /// Shown when loading fails and there is no previous thumbnail.
  final Widget? failed;

  @override
  State<QueuedThumbnail> createState() => _QueuedThumbnailState();
}

class _QueuedThumbnailState extends State<QueuedThumbnail> {
  /// The newest version that has loaded.
  ImageProvider? _shown;
  bool _failed = false;
  VoidCallback? _leaveQueue;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(QueuedThumbnail oldWidget) {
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
    _failed = false;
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
      }
      if (!mounted || widget.url != url) return;
      setState(() => ok ? _shown = image : _failed = true);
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
    final failed = (_failed ? widget.failed : null) ?? const SizedBox.shrink();
    if (shown == null) return failed;
    return Image(
      image: shown,
      fit: BoxFit.cover,
      gaplessPlayback: true,
      excludeFromSemantics: true,
      errorBuilder: (_, __, ___) => const SizedBox.shrink(),
    );
  }
}
