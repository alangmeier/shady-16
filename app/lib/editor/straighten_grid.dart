import 'package:flutter/material.dart';

import 'grid_lines.dart';

/// A level grid over the visible part of the photo, to line up horizons and vertical lines.
/// It stays fixed on screen while the photo turns underneath.
class StraightenGrid extends StatelessWidget {
  const StraightenGrid({super.key, required this.photoSize, required this.zoom});

  /// Pixel size of the photo.
  final Size photoSize;

  /// Zoom and pan of the photo below.
  final TransformationController zoom;

  /// Three times the crop grid's, so the two share their lines.
  static const divisions = 9;

  @override
  Widget build(BuildContext context) =>
      IgnorePointer(child: CustomPaint(painter: _GridPainter(photoSize, zoom)));
}

/// The part of [box] covered by a photo that is centred in it, never enlarged beyond its own
/// pixels, and then moved by [zoom]. Empty if the photo is out of sight.
Rect visiblePhoto(Size photo, Size box, Matrix4 zoom) {
  final area = Offset.zero & box;
  final fitted = applyBoxFit(BoxFit.scaleDown, photo, box).destination;
  final shown = MatrixUtils.transformRect(zoom, Alignment.center.inscribe(fitted, area));
  return shown.overlaps(area) ? shown.intersect(area) : Rect.zero;
}

class _GridPainter extends CustomPainter {
  _GridPainter(this.photoSize, this.zoom) : super(repaint: zoom);

  final Size photoSize;
  final TransformationController zoom;

  @override
  void paint(Canvas canvas, Size size) {
    final visible = visiblePhoto(photoSize, size, zoom.value);
    if (!visible.isEmpty) paintGridLines(canvas, visible, StraightenGrid.divisions);
  }

  @override
  bool shouldRepaint(_GridPainter old) => old.photoSize != photoSize || old.zoom != zoom;
}
