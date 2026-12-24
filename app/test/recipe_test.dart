import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:shady/models/recipe.dart';

void main() {
  const exposure = SliderSpec('light', 'exposure', 'Exposure', min: -5, max: 5);

  test('default recipe is the identity', () {
    expect(const Recipe().isIdentity, isTrue);
    expect(Recipe.fromJson(const {}).isIdentity, isTrue);
  });

  test('setting a slider back to default removes it', () {
    final edited = const Recipe().withValue(exposure, 1.5);
    expect(edited.isIdentity, isFalse);
    expect(edited.withValue(exposure, 0).isIdentity, isTrue);
  });

  test('values are clamped to the slider range', () {
    expect(const Recipe().withValue(exposure, 99).value(exposure), 5);
  });

  test('JSON round trip keeps everything', () {
    final recipe = const Recipe(quarterTurns: 3, flipHorizontal: true)
        .withValue(lightSliders[1], 25)
        .withValue(detailSliders[1], 2.5)
        .copyWith(crop: () => const CropRect(0.1, 0.2, 0.5, 0.6));
    final decoded =
        Recipe.fromJson(jsonDecode(jsonEncode(recipe.toJson())) as Map<String, dynamic>);
    expect(decoded, recipe);
  });

  test('JSON uses the server field names', () {
    final json = const Recipe().toJson();
    expect((json['light'] as Map).keys, containsAll(['exposure', 'contrast', 'blacks']));
    expect((json['detail'] as Map)['sharpen_radius'], 1.0);
    expect((json['geometry'] as Map).keys,
        containsAll(['quarter_turns', 'flip_horizontal', 'straighten', 'crop']));
  });

  test('a full-frame crop is no crop', () {
    expect(const Recipe().copyWith(crop: () => CropRect.full).crop, isNull);
  });

  test('rotating turns the crop with the photo and wraps around', () {
    final r = const Recipe(quarterTurns: 3)
        .copyWith(crop: () => const CropRect(0.1, 0.2, 0.5, 0.6))
        .rotatedClockwise();
    expect(r.quarterTurns, 0);
    expect(r.crop!.x, closeTo(0.2, 1e-9));
    expect(r.crop!.y, 0.1);
    expect((r.crop!.width, r.crop!.height), (0.6, 0.5));
  });

  test('four rotations give back the same crop', () {
    final start = const Recipe(flipHorizontal: true)
        .copyWith(crop: () => const CropRect(0.1, 0.2, 0.5, 0.6));
    var r = start;
    for (var i = 0; i < 4; i++) {
      r = r.rotatedClockwise();
    }
    expect(r.quarterTurns, 0);
    expect(r.flipHorizontal, isTrue);
    expect(r.crop!.x, closeTo(0.1, 1e-9));
    expect(r.crop!.y, closeTo(0.2, 1e-9));
  });

  test('rotating a mirrored photo swaps the flips', () {
    final r = const Recipe(flipHorizontal: true).rotatedClockwise();
    expect((r.flipHorizontal, r.flipVertical), (false, true));
  });

  test('flipping mirrors the crop and straighten instead of dropping them', () {
    final r = const Recipe()
        .withValue(straightenSlider, 4)
        .copyWith(crop: () => const CropRect(0.1, 0.2, 0.5, 0.6));
    final h = r.flippedHorizontally();
    expect(h.flipHorizontal, isTrue);
    expect(h.value(straightenSlider), -4);
    expect(h.crop!.x, closeTo(0.4, 1e-9));
    expect(h.crop!.y, 0.2);
    expect((h.crop!.width, h.crop!.height), (0.5, 0.6));

    final v = r.flippedVertically();
    expect(v.flipVertical, isTrue);
    expect(v.value(straightenSlider), -4);
    expect(v.crop!.x, 0.1);
    expect(v.crop!.y, closeTo(0.2, 1e-9));

    final back = h.flippedHorizontally();
    expect(back.flipHorizontal, isFalse);
    expect(back.value(straightenSlider), 4);
    expect(back.crop!.x, closeTo(0.1, 1e-9));
  });

  test('withoutAdjustments keeps geometry and drops tone, color and detail', () {
    final recipe = const Recipe(quarterTurns: 1, flipVertical: true)
        .withValue(lightSliders[0], 1.2)
        .withValue(colorSliders[2], 30)
        .withValue(detailSliders[1], 2)
        .withValue(straightenSlider, 4.5)
        .copyWith(crop: () => const CropRect(0.1, 0.1, 0.5, 0.5));
    final original = recipe.withoutAdjustments;
    expect(recipe.hasAdjustments, isTrue);
    expect(original.hasAdjustments, isFalse);
    expect(original.value(lightSliders[0]), 0);
    expect(original.value(detailSliders[1]), 1);
    expect(original.value(straightenSlider), 4.5);
    expect(original.quarterTurns, 1);
    expect(original.flipVertical, isTrue);
    expect(original.crop, const CropRect(0.1, 0.1, 0.5, 0.5));
  });

  test('a geometry-only recipe has no adjustments', () {
    final recipe = const Recipe().rotatedClockwise().withValue(straightenSlider, -3);
    expect(recipe.hasAdjustments, isFalse);
    expect(recipe.withoutAdjustments, recipe);
  });
}
