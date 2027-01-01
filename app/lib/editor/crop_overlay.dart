import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../models/recipe.dart';
import 'crop_math.dart';

/// Draws and edits a crop rectangle over an image shown with `BoxFit.contain` inside [margin].
/// Drag a corner or a side to resize, drag inside to move.
class CropOverlay extends StatefulWidget {
  const CropOverlay({
    super.key,
    required this.imageSize,
    required this.margin,
    required this.crop,
    required this.aspect,
    required this.onChanged,
  });

  /// Pixel size of the displayed image (used for fitting and aspect locking).
  final Size imageSize;

  /// Space around the image. Part of the overlay, so handles can be grabbed from outside.
  final EdgeInsets margin;
  final CropRect crop;
  final double? aspect;
  final ValueChanged<CropRect> onChanged;

  @override
  State<CropOverlay> createState() => _CropOverlayState();
}

class _CropOverlayState extends State<CropOverlay> {
  CropHandle? _dragged;
  CropHandle? _hovered;
  CropRect _start = CropRect.full;
  Offset _origin = Offset.zero;
  PointerDeviceKind? _pressedWith;

  Rect _imageRect(Size box) {
    final area = widget.margin.deflateRect(Offset.zero & box);
    final fitted = applyBoxFit(BoxFit.contain, widget.imageSize, area.size);
    return Alignment.center.inscribe(fitted.destination, area);
  }

  Rect _cropRect(Rect image) => Rect.fromLTWH(
        image.left + widget.crop.x * image.width,
        image.top + widget.crop.y * image.height,
        widget.crop.width * image.width,
        widget.crop.height * image.height,
      );

  /// A mouse is precise; a finger needs a target of 48 px.
  static double _reach(PointerDeviceKind? kind) =>
      kind == PointerDeviceKind.mouse || kind == PointerDeviceKind.trackpad ? 12 : 24;

  void _hover(CropHandle? handle) {
    if (handle != _hovered) setState(() => _hovered = handle);
  }

  void _endDrag() => setState(() => _dragged = null);

  static MouseCursor _cursor(CropHandle? handle) => switch (handle) {
        CropHandle.topLeft || CropHandle.bottomRight => SystemMouseCursors.resizeUpLeftDownRight,
        CropHandle.topRight || CropHandle.bottomLeft => SystemMouseCursors.resizeUpRightDownLeft,
        CropHandle.left || CropHandle.right => SystemMouseCursors.resizeLeftRight,
        CropHandle.top || CropHandle.bottom => SystemMouseCursors.resizeUpDown,
        CropHandle.move => SystemMouseCursors.move,
        null => MouseCursor.defer,
      };

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(builder: (context, constraints) {
      final image = _imageRect(constraints.biggest);
      final crop = _cropRect(image);
      final active = _dragged ?? _hovered;
      return MouseRegion(
        cursor: _cursor(active),
        onHover: (e) {
          // Browsers report a hover before a touch, but nothing when the finger leaves.
          if (e.kind == PointerDeviceKind.touch) return;
          _hover(cropHandleAt(e.localPosition, crop, reach: _reach(e.kind)));
        },
        onExit: (_) => _hover(null),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          // Count the first pixels of a drag too, so the handle stays under the pointer.
          dragStartBehavior: DragStartBehavior.down,
          onPanDown: (d) => setState(() {
            _dragged = cropHandleAt(d.localPosition, crop, reach: _reach(_pressedWith));
            _start = widget.crop;
            _origin = d.localPosition;
          }),
          onPanUpdate: (d) {
            final handle = _dragged;
            if (handle == null || image.width == 0 || image.height == 0) return;
            final delta = d.localPosition - _origin;
            widget.onChanged(dragCrop(
              _start,
              handle,
              delta.dx / image.width,
              delta.dy / image.height,
              aspect: widget.aspect,
              imageAspect: widget.imageSize.width / widget.imageSize.height,
            ));
          },
          onPanEnd: (_) => _endDrag(),
          onPanCancel: _endDrag,
          // Drag details don't say what pressed; this runs just before onPanDown.
          child: Listener(
            onPointerDown: (e) => _pressedWith = e.kind,
            child: CustomPaint(
              size: constraints.biggest,
              painter: _CropPainter(
                image: image,
                crop: crop,
                active: active,
                accent: Theme.of(context).colorScheme.primary,
              ),
            ),
          ),
        ),
      );
    });
  }
}

class _CropPainter extends CustomPainter {
  _CropPainter({
    required this.image,
    required this.crop,
    required this.active,
    required this.accent,
  });

  final Rect image;
  final Rect crop;

  /// The handle being dragged or under the pointer.
  final CropHandle? active;
  final Color accent;

  static const _thickness = 6.0;
  static const _cornerLength = 24.0;
  static const _barLength = 30.0;

  static Paint _stroke(Color color, double width) => Paint()
    ..color = color
    ..style = PaintingStyle.stroke
    ..strokeWidth = width;

  @override
  void paint(Canvas canvas, Size size) {
    final shade = Path()
      ..fillType = PathFillType.evenOdd
      ..addRect(image)
      ..addRect(crop);
    canvas.drawPath(shade, Paint()..color = Colors.black.withValues(alpha: 0.6));

    // White lines with a dark edge show on bright and dark photos alike.
    final grid = Path();
    for (var i = 1; i < 3; i++) {
      final x = crop.left + crop.width * i / 3;
      final y = crop.top + crop.height * i / 3;
      grid
        ..moveTo(x, crop.top)
        ..lineTo(x, crop.bottom)
        ..moveTo(crop.left, y)
        ..lineTo(crop.right, y);
    }
    canvas.drawPath(grid, _stroke(Colors.black.withValues(alpha: 0.3), 3));
    canvas.drawPath(grid, _stroke(Colors.white.withValues(alpha: 0.8), 1));

    canvas.drawRect(crop, _stroke(Colors.black.withValues(alpha: 0.5), 3.5));
    canvas.drawRect(crop, _stroke(Colors.white, 1.5));

    for (final handle in CropHandle.values) {
      final path = _handlePath(handle);
      if (path == null) continue;
      final on = handle == active;
      canvas.drawPath(
        path,
        _stroke(on ? Colors.white : Colors.black.withValues(alpha: 0.6), _thickness + 3)
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round,
      );
      canvas.drawPath(
        path,
        _stroke(on ? accent : Colors.white, _thickness)..strokeCap = StrokeCap.round,
      );
    }
  }

  /// The line of a corner bracket or side bar, just outside the frame. Null if not shown.
  Path? _handlePath(CropHandle handle) {
    final outer = crop.inflate(_thickness / 2);
    final at = Alignment(handle.dx.toDouble(), handle.dy.toDouble()).withinRect(outer);
    if (handle == CropHandle.move) return null;
    if (handle.dx != 0 && handle.dy != 0) {
      return Path()
        ..moveTo(at.dx - handle.dx * math.min(_cornerLength, crop.width / 3), at.dy)
        ..lineTo(at.dx, at.dy)
        ..lineTo(at.dx, at.dy - handle.dy * math.min(_cornerLength, crop.height / 3));
    }
    final along = handle.dx == 0 ? crop.width : crop.height;
    if (along < minFrameForSideHandles) return null;
    final half = handle.dx == 0 ? const Offset(_barLength / 2, 0) : const Offset(0, _barLength / 2);
    return Path()
      ..moveTo(at.dx - half.dx, at.dy - half.dy)
      ..lineTo(at.dx + half.dx, at.dy + half.dy);
  }

  @override
  bool shouldRepaint(_CropPainter old) =>
      old.image != image || old.crop != crop || old.active != active || old.accent != accent;
}
