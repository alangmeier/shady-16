import 'dart:math' as math;
import 'dart:ui';

import '../models/recipe.dart';

/// Smallest crop side, as a fraction of the image.
const minCropSide = 0.05;

/// Frames narrower or lower than this, in logical pixels, show only their corner handles.
const minFrameForSideHandles = 100.0;

/// What a drag changes: a corner, one side, or the position of the whole frame.
enum CropHandle {
  topLeft(-1, -1),
  top(0, -1),
  topRight(1, -1),
  left(-1, 0),
  move(0, 0),
  right(1, 0),
  bottomLeft(-1, 1),
  bottom(0, 1),
  bottomRight(1, 1);

  const CropHandle(this.dx, this.dy);

  /// The sides it drags: -1 for left or top, 1 for right or bottom, 0 for neither.
  final int dx;
  final int dy;
}

/// The handle under [point] for a crop frame shown at [frame], or null outside its reach.
///
/// A side can be grabbed along its whole length. [reach] is how far from the frame a grab
/// still counts, outside and inside. Inside, the middle half always moves the frame.
CropHandle? cropHandleAt(Offset point, Rect frame, {required double reach}) {
  if (!frame.inflate(reach).contains(point)) return null;
  // Corners extend a little further along the sides, to be easy to hit.
  const cornerLength = 28.0;

  // Which end of one axis the point is at, if it is at most [depth] inside the frame.
  int end(double value, double start, double stop, double depth) {
    final inside = math.min(depth, (stop - start) / 4);
    return value < start + inside ? -1 : value > stop - inside ? 1 : 0;
  }

  int dx(double depth) => end(point.dx, frame.left, frame.right, depth);
  int dy(double depth) => end(point.dy, frame.top, frame.bottom, depth);

  if (dx(reach) == 0 && dy(reach) == 0) return CropHandle.move;
  final corner = math.max(reach, cornerLength);
  final (x, y) = dx(corner) != 0 && dy(corner) != 0
      ? (dx(corner), dy(corner))
      : (dx(reach), dy(reach));
  return CropHandle.values.firstWhere((h) => h.dx == x && h.dy == y);
}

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

  final right = start.x + start.width;
  final bottom = start.y + start.height;
  // The opposite corner or side stays fixed. Dragging past it stops at the minimum size
  // instead of flipping the rectangle.
  final maxW = switch (handle.dx) { -1 => right, 1 => 1 - start.x, _ => 1.0 };
  final maxH = switch (handle.dy) { -1 => bottom, 1 => 1 - start.y, _ => 1.0 };
  double w = math.min(math.max(start.width + handle.dx * dx, minCropSide), maxW);
  double h = math.min(math.max(start.height + handle.dy * dy, minCropSide), maxH);

  if (aspect != null) {
    // Ratio in normalized units. A side sets the other dimension; for a corner, shrink the
    // one that is too long. Then re-apply the limits.
    final r = aspect / imageAspect;
    if (handle.dx == 0 || (handle.dy != 0 && w / h > r)) {
      w = h * r;
    } else {
      h = w / r;
    }
    if (w < minCropSide) (w, h) = (minCropSide, minCropSide / r);
    if (h < minCropSide) (w, h) = (minCropSide * r, minCropSide);
    if (w > maxW) (w, h) = (maxW, maxW / r);
    if (h > maxH) (w, h) = (maxH * r, maxH);
  }

  // With a fixed ratio, dragging a side resizes around the middle of the other dimension,
  // or as close to it as fits.
  double centred(double from, double old, double size) =>
      math.min(math.max(from + (old - size) / 2, 0), 1 - size);
  return CropRect(
    switch (handle.dx) { -1 => right - w, 1 => start.x, _ => centred(start.x, start.width, w) },
    switch (handle.dy) { -1 => bottom - h, 1 => start.y, _ => centred(start.y, start.height, h) },
    w,
    h,
  );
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
