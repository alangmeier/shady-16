import 'package:flutter_test/flutter_test.dart';
import 'package:shady/editor/crop_math.dart';
import 'package:shady/models/recipe.dart';

void main() {
  const start = CropRect(0.2, 0.2, 0.5, 0.5);

  void expectInside(CropRect c) {
    expect(c.x, greaterThanOrEqualTo(0));
    expect(c.y, greaterThanOrEqualTo(0));
    expect(c.x + c.width, lessThanOrEqualTo(1 + 1e-9));
    expect(c.y + c.height, lessThanOrEqualTo(1 + 1e-9));
    expect(c.width, greaterThanOrEqualTo(minCropSide - 1e-9));
    expect(c.height, greaterThanOrEqualTo(minCropSide - 1e-9));
  }

  test('moving is clamped to the image', () {
    final c = dragCrop(start, CropHandle.move, 0.9, -0.9);
    expect(c.x, closeTo(0.5, 1e-9));
    expect(c.y, 0);
    expect(c.width, 0.5);
  });

  test('dragging a corner keeps the opposite corner fixed', () {
    final c = dragCrop(start, CropHandle.bottomRight, 0.1, 0.1);
    expect(c.x, 0.2);
    expect(c.y, 0.2);
    expect(c.width, closeTo(0.6, 1e-9));
    expect(c.height, closeTo(0.6, 1e-9));
  });

  test('a corner cannot cross its anchor or the image edge', () {
    for (final handle in CropHandle.values) {
      for (final (dx, dy) in [(-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (0.0, 0.0)]) {
        expectInside(dragCrop(start, handle, dx, dy, aspect: 16 / 9, imageAspect: 1.5));
        expectInside(dragCrop(start, handle, dx, dy));
      }
    }
  });

  test('aspect lock holds in pixels', () {
    const imageAspect = 3 / 2;
    final c = dragCrop(start, CropHandle.topLeft, -0.3, -0.05,
        aspect: 1, imageAspect: imageAspect);
    // width_px / height_px = (w * 3) / (h * 2) should be 1.
    expect(c.width * imageAspect / c.height, closeTo(1, 1e-9));
  });

  test('centered crop fits the requested aspect', () {
    final c = centeredCrop(1, 3 / 2);
    expect(c.height, 1);
    expect(c.width, closeTo(2 / 3, 1e-9));
    expect(c.x, closeTo(1 / 6, 1e-9));
    expect(centeredCrop(null, 2), CropRect.full);
  });
}
