import 'dart:ui';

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

  test('dragging a side changes only that side', () {
    void same(CropHandle handle, double dx, double dy, CropRect expected) {
      final c = dragCrop(start, handle, dx, dy);
      expect(c.x, closeTo(expected.x, 1e-9), reason: '$handle');
      expect(c.y, closeTo(expected.y, 1e-9), reason: '$handle');
      expect(c.width, closeTo(expected.width, 1e-9), reason: '$handle');
      expect(c.height, closeTo(expected.height, 1e-9), reason: '$handle');
    }

    same(CropHandle.left, 0.1, 0.3, const CropRect(0.3, 0.2, 0.4, 0.5));
    same(CropHandle.right, 0.1, 0.3, const CropRect(0.2, 0.2, 0.6, 0.5));
    same(CropHandle.top, 0.3, -0.1, const CropRect(0.2, 0.1, 0.5, 0.6));
    same(CropHandle.bottom, 0.3, -0.1, const CropRect(0.2, 0.2, 0.5, 0.4));
  });

  test('a side with a fixed ratio resizes around its middle', () {
    final c = dragCrop(start, CropHandle.right, -0.2, 0, aspect: 1);
    expect(c.x, 0.2);
    expect(c.width, closeTo(0.3, 1e-9));
    expect(c.height, closeTo(0.3, 1e-9));
    expect(c.y + c.height / 2, closeTo(0.45, 1e-9));

    // Near the edge of the photo it slides along instead of stopping.
    final edge = dragCrop(const CropRect(0.1, 0, 0.3, 0.3), CropHandle.right, 0.4, 0, aspect: 1);
    expect(edge.width, closeTo(0.7, 1e-9));
    expect(edge.y, 0);
  });

  test('a side or corner cannot cross its anchor or the image edge', () {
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
    final c = largestCrop(1, 3 / 2);
    expect(c.height, 1);
    expect(c.width, closeTo(2 / 3, 1e-9));
    expect(c.x, closeTo(1 / 6, 1e-9));
    expect(largestCrop(null, 2), CropRect.full);
  });

  // Every fixed ratio, both ways, on a landscape and a portrait photo.
  for (final imageAspect in [3 / 2, 2 / 3]) {
    for (final entry in cropAspects.entries.where((e) => e.value != null)) {
      for (final aspect in [entry.value!, 1 / entry.value!]) {
        final name = '${entry.key} as ${aspect.toStringAsFixed(2)} '
            'on a ${imageAspect.toStringAsFixed(2)} photo';

        test('$name: centred and as large as fits', () {
          final c = largestCrop(aspect, imageAspect);
          expectInside(c);
          expect(c.width * imageAspect / c.height, closeTo(aspect, 1e-9));
          expect(c.x + c.width / 2, closeTo(0.5, 1e-9));
          expect(c.y + c.height / 2, closeTo(0.5, 1e-9));
          expect(c.width > c.height ? c.width : c.height, closeTo(1, 1e-9));
        });

        test('$name: dragging a corner or side keeps the ratio', () {
          final from = largestCrop(aspect, imageAspect);
          for (final handle in CropHandle.values.where((h) => h != CropHandle.move)) {
            for (final (dx, dy) in [(-0.2, -0.1), (0.2, 0.3), (0.1, -0.4)]) {
              final c = dragCrop(from, handle, dx, dy,
                  aspect: aspect, imageAspect: imageAspect);
              expectInside(c);
              expect(c.width * imageAspect / c.height, closeTo(aspect, 1e-9));
            }
          }
        });
      }
    }
  }

  test('the largest crop stays near the given centre, inside the image', () {
    // 2:3 on a 3:2 photo is 4/9 wide and full height.
    final near = largestCrop(2 / 3, 3 / 2, around: const CropRect(0.5, 0.2, 0.2, 0.2));
    expect(near.x + near.width / 2, closeTo(0.6, 1e-9));
    expect(near.y, 0);
    final edge = largestCrop(2 / 3, 3 / 2, around: const CropRect(0.9, 0, 0.1, 0.1));
    expectInside(edge);
    expect(edge.x + edge.width, closeTo(1, 1e-9));
  });

  group('cropHandleAt', () {
    const large = Rect.fromLTWH(100, 100, 300, 200);
    CropHandle? at(double x, double y, {double reach = 24, Rect frame = large}) =>
        cropHandleAt(Offset(x, y), frame, reach: reach);

    test('finds corners, sides, the inside and the outside', () {
      expect(at(90, 110), CropHandle.topLeft);
      expect(at(410, 90), CropHandle.topRight);
      expect(at(90, 310), CropHandle.bottomLeft);
      expect(at(390, 290), CropHandle.bottomRight);
      expect(at(250, 80), CropHandle.top);
      expect(at(250, 320), CropHandle.bottom);
      // Sides work along their whole length, not only on the bar.
      expect(at(110, 150), CropHandle.left);
      expect(at(395, 250), CropHandle.right);
      expect(at(250, 200), CropHandle.move);
      expect(at(70, 200), isNull);
      expect(at(250, 330), isNull);
    });

    test('a shorter reach needs a closer grab', () {
      expect(at(80, 200), CropHandle.left);
      expect(at(80, 200, reach: 12), isNull);
      expect(at(118, 200), CropHandle.left);
      expect(at(118, 200, reach: 12), CropHandle.move);
    });

    test('a small frame keeps its middle for moving and every corner', () {
      const small = Rect.fromLTWH(100, 100, 20, 20);
      expect(at(110, 110, frame: small), CropHandle.move);
      for (final (x, y, corner) in [
        (100.0, 100.0, CropHandle.topLeft),
        (119.0, 100.0, CropHandle.topRight),
        (100.0, 119.0, CropHandle.bottomLeft),
        (119.0, 119.0, CropHandle.bottomRight),
      ]) {
        expect(at(x, y, frame: small), corner);
      }
    });
  });
}
