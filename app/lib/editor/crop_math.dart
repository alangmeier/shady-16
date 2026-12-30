import 'dart:math' as math;

import '../models/recipe.dart';

/// Smallest crop side, as a fraction of the image.
const minCropSide = 0.05;

enum CropHandle { topLeft, topRight, bottomLeft, bottomRight, move }

/// Common aspect ratios, longest side : shortest side. `null` is free-form.
/// Portrait crops use the inverse.
const cropAspects = <String, double?>{
  'Free': null,
  '1:1': 1,
  '5:4': 5 / 4,
  '4:3': 4 / 3,
  '3:2': 3 / 2,
  '16:9': 16 / 9,
};

/// Moves or resizes [start] by a drag of ([dx], [dy]) in normalized units.
///
/// [aspect] locks width/height in pixels; [imageAspect] is the image's width/height.
/// The result always stays inside the image and respects [minCropSide].
CropRect dragCrop(
  CropRect start,
  CropHandle handle,
  double dx,
  double dy, {
  double? aspect,
  double imageAspect = 1,
}) {
  if (handle == CropHandle.move) {
    return CropRect(
      (start.x + dx).clamp(0.0, 1 - start.width).toDouble(),
      (start.y + dy).clamp(0.0, 1 - start.height).toDouble(),
      start.width,
      start.height,
    );
  }

  final left = handle == CropHandle.topLeft || handle == CropHandle.bottomLeft;
  final top = handle == CropHandle.topLeft || handle == CropHandle.topRight;
  // The corner opposite the handle stays fixed.
  final anchorX = left ? start.x + start.width : start.x;
  final anchorY = top ? start.y + start.height : start.y;
  final double pointX =
      ((left ? start.x : start.x + start.width) + dx).clamp(0.0, 1.0).toDouble();
  final double pointY =
      ((top ? start.y : start.y + start.height) + dy).clamp(0.0, 1.0).toDouble();

  final maxW = left ? anchorX : 1 - anchorX;
  final maxH = top ? anchorY : 1 - anchorY;
  // Dragging past the anchor stops at the minimum size instead of flipping the rectangle.
  double w = math.min(math.max(left ? anchorX - pointX : pointX - anchorX, minCropSide), maxW);
  double h = math.min(math.max(top ? anchorY - pointY : pointY - anchorY, minCropSide), maxH);

  if (aspect != null) {
    // Ratio in normalized units: shrink the side that is too long, then re-apply the limits.
    final r = aspect / imageAspect;
    if (w / h > r) {
      w = h * r;
    } else {
      h = w / r;
    }
    if (w < minCropSide) (w, h) = (minCropSide, minCropSide / r);
    if (h < minCropSide) (w, h) = (minCropSide * r, minCropSide);
    if (w > maxW) (w, h) = (maxW, maxW / r);
    if (h > maxH) (w, h) = (maxH * r, maxH);
  }

  return CropRect(left ? anchorX - w : anchorX, top ? anchorY - h : anchorY, w, h);
}

/// The largest crop with [aspect] (pixels width/height), or the full image if `null`.
///
/// It is centred in the image, or as close to the centre of [around] as fits.
CropRect largestCrop(double? aspect, double imageAspect, {CropRect around = CropRect.full}) {
  if (aspect == null) return CropRect.full;
  final r = aspect / imageAspect;
  final w = r >= 1 ? 1.0 : r;
  final h = r >= 1 ? 1 / r : 1.0;
  return CropRect(
    (around.x + (around.width - w) / 2).clamp(0.0, 1 - w).toDouble(),
    (around.y + (around.height - h) / 2).clamp(0.0, 1 - h).toDouble(),
    w,
    h,
  );
}
