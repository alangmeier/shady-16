import 'package:flutter/material.dart';

/// Draws lines that split [area] into [divisions] equal parts each way.
/// White lines with a dark edge show on bright and dark photos alike.
void paintGridLines(Canvas canvas, Rect area, int divisions) {
  final lines = Path();
  for (var i = 1; i < divisions; i++) {
    final x = area.left + area.width * i / divisions;
    final y = area.top + area.height * i / divisions;
    lines
      ..moveTo(x, area.top)
      ..lineTo(x, area.bottom)
      ..moveTo(area.left, y)
      ..lineTo(area.right, y);
  }
  final paint = Paint()..style = PaintingStyle.stroke;
  canvas.drawPath(
    lines,
    paint
      ..color = Colors.black.withValues(alpha: 0.3)
      ..strokeWidth = 3,
  );
  canvas.drawPath(
    lines,
    paint
      ..color = Colors.white.withValues(alpha: 0.8)
      ..strokeWidth = 1,
  );
}
