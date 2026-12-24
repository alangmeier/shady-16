import 'package:flutter/material.dart';

import '../models/recipe.dart';
import 'crop_math.dart';

/// Draws and edits a crop rectangle over an image shown with `BoxFit.contain`.
/// Drag a corner to resize, drag inside to move.
class CropOverlay extends StatefulWidget {
  const CropOverlay({
    super.key,
    required this.imageSize,
    required this.crop,
    required this.aspect,
    required this.onChanged,
  });

  /// Pixel size of the displayed image (used for fitting and aspect locking).
  final Size imageSize;
  final CropRect crop;
  final double? aspect;
  final ValueChanged<CropRect> onChanged;

  @override
  State<CropOverlay> createState() => _CropOverlayState();
}

class _CropOverlayState extends State<CropOverlay> {
  static const _handleReach = 32.0;

  CropHandle? _handle;
  CropRect _start = CropRect.full;
  Offset _origin = Offset.zero;

  Rect _imageRect(Size box) {
    final fitted = applyBoxFit(BoxFit.contain, widget.imageSize, box);
    return Alignment.center.inscribe(fitted.destination, Offset.zero & box);
  }

  Rect _cropRect(Rect image) => Rect.fromLTWH(
        image.left + widget.crop.x * image.width,
        image.top + widget.crop.y * image.height,
        widget.crop.width * image.width,
        widget.crop.height * image.height,
      );

  CropHandle? _hit(Offset p, Rect crop) {
    final corners = {
      CropHandle.topLeft: crop.topLeft,
      CropHandle.topRight: crop.topRight,
      CropHandle.bottomLeft: crop.bottomLeft,
      CropHandle.bottomRight: crop.bottomRight,
    };
    for (final entry in corners.entries) {
      if ((entry.value - p).distance <= _handleReach) return entry.key;
    }
    return crop.contains(p) ? CropHandle.move : null;
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(builder: (context, constraints) {
      final image = _imageRect(constraints.biggest);
      final crop = _cropRect(image);
      return GestureDetector(
        behavior: HitTestBehavior.opaque,
        onPanStart: (d) {
          _handle = _hit(d.localPosition, crop);
          _start = widget.crop;
          _origin = d.localPosition;
        },
        onPanUpdate: (d) {
          final handle = _handle;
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
        onPanEnd: (_) => _handle = null,
        child: CustomPaint(
          size: constraints.biggest,
          painter: _CropPainter(image: image, crop: crop),
        ),
      );
    });
  }
}

class _CropPainter extends CustomPainter {
  _CropPainter({required this.image, required this.crop});

  final Rect image;
  final Rect crop;

  @override
  void paint(Canvas canvas, Size size) {
    final shade = Path()
      ..fillType = PathFillType.evenOdd
      ..addRect(image)
      ..addRect(crop);
    canvas.drawPath(shade, Paint()..color = Colors.black.withValues(alpha: 0.6));

    final thin = Paint()
      ..color = Colors.white.withValues(alpha: 0.45)
      ..strokeWidth = 1;
    for (var i = 1; i < 3; i++) {
      final x = crop.left + crop.width * i / 3;
      final y = crop.top + crop.height * i / 3;
      canvas.drawLine(Offset(x, crop.top), Offset(x, crop.bottom), thin);
      canvas.drawLine(Offset(crop.left, y), Offset(crop.right, y), thin);
    }

    canvas.drawRect(
      crop,
      Paint()
        ..color = Colors.white
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5,
    );

    final handle = Paint()
      ..color = Colors.white
      ..strokeWidth = 4
      ..strokeCap = StrokeCap.square;
    const len = 18.0;
    for (final (corner, sx, sy) in [
      (crop.topLeft, 1.0, 1.0),
      (crop.topRight, -1.0, 1.0),
      (crop.bottomLeft, 1.0, -1.0),
      (crop.bottomRight, -1.0, -1.0),
    ]) {
      canvas.drawLine(corner, corner + Offset(len * sx, 0), handle);
      canvas.drawLine(corner, corner + Offset(0, len * sy), handle);
    }
  }

  @override
  bool shouldRepaint(_CropPainter old) => old.image != image || old.crop != crop;
}
