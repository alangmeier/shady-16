import 'dart:convert';

import 'package:flutter/foundation.dart';

/// One slider in the editor. The table of specs below drives both the UI and the JSON.
@immutable
class SliderSpec {
  const SliderSpec(
    this.group,
    this.key,
    this.label, {
    required this.min,
    required this.max,
    this.defaultValue = 0,
    this.decimals = 0,
  });

  /// JSON group: `light`, `color`, `detail` or `geometry`.
  final String group;

  /// JSON key inside the group (matches docs/edit-format.md).
  final String key;
  final String label;
  final double min;
  final double max;
  final double defaultValue;

  /// Decimals shown next to the slider.
  final int decimals;

  String get id => '$group.$key';
}

const lightSliders = [
  SliderSpec('light', 'exposure', 'Exposure', min: -5, max: 5, decimals: 2),
  SliderSpec('light', 'contrast', 'Contrast', min: -100, max: 100),
  SliderSpec('light', 'highlights', 'Highlights', min: -100, max: 100),
  SliderSpec('light', 'shadows', 'Shadows', min: -100, max: 100),
  SliderSpec('light', 'whites', 'Whites', min: -100, max: 100),
  SliderSpec('light', 'blacks', 'Blacks', min: -100, max: 100),
];

const colorSliders = [
  SliderSpec('color', 'temperature', 'Temperature', min: -100, max: 100),
  SliderSpec('color', 'tint', 'Tint', min: -100, max: 100),
  SliderSpec('color', 'vibrance', 'Vibrance', min: -100, max: 100),
  SliderSpec('color', 'saturation', 'Saturation', min: -100, max: 100),
];

const detailSliders = [
  SliderSpec('detail', 'sharpness', 'Sharpness', min: 0, max: 100),
  SliderSpec('detail', 'sharpen_radius', 'Radius',
      min: 0.5, max: 3, defaultValue: 1, decimals: 1),
];

const straightenSlider = SliderSpec(
    'geometry', 'straighten', 'Straighten',
    min: -45, max: 45, decimals: 1);

const allSliders = [
  ...lightSliders,
  ...colorSliders,
  ...detailSliders,
  straightenSlider,
];

/// A crop in normalized coordinates (0..1 of the oriented, straightened image).
@immutable
class CropRect {
  const CropRect(this.x, this.y, this.width, this.height);

  static const full = CropRect(0, 0, 1, 1);

  final double x;
  final double y;
  final double width;
  final double height;

  bool get isFull => x <= 0 && y <= 0 && width >= 1 && height >= 1;

  Map<String, dynamic> toJson() =>
      {'x': x, 'y': y, 'width': width, 'height': height};

  static CropRect? fromJson(Object? json) {
    if (json is! Map<String, dynamic>) return null;
    double v(String k, double d) => (json[k] as num?)?.toDouble() ?? d;
    return CropRect(v('x', 0), v('y', 0), v('width', 1), v('height', 1));
  }

  @override
  bool operator ==(Object other) =>
      other is CropRect &&
      other.x == x &&
      other.y == y &&
      other.width == width &&
      other.height == height;

  @override
  int get hashCode => Object.hash(x, y, width, height);
}

/// Every edit on one photo. Immutable; edit with [withValue] and [copyWith].
@immutable
class Recipe {
  const Recipe({
    this.values = const {},
    this.quarterTurns = 0,
    this.flipHorizontal = false,
    this.flipVertical = false,
    this.crop,
  });

  /// Slider values by [SliderSpec.id]. Missing entries are at their default.
  final Map<String, double> values;

  /// Clockwise quarter turns, 0..3.
  final int quarterTurns;
  final bool flipHorizontal;
  final bool flipVertical;
  final CropRect? crop;

  double value(SliderSpec spec) => values[spec.id] ?? spec.defaultValue;

  Recipe withValue(SliderSpec spec, double v) {
    final next = Map<String, double>.of(values);
    if (v == spec.defaultValue) {
      next.remove(spec.id);
    } else {
      next[spec.id] = v.clamp(spec.min, spec.max).toDouble();
    }
    return copyWith(values: next);
  }

  /// [crop] uses a function so callers can set it to null: `copyWith(crop: () => null)`.
  Recipe copyWith({
    Map<String, double>? values,
    int? quarterTurns,
    bool? flipHorizontal,
    bool? flipVertical,
    CropRect? Function()? crop,
  }) {
    final newCrop = crop != null ? crop() : this.crop;
    return Recipe(
      values: values ?? this.values,
      quarterTurns: (quarterTurns ?? this.quarterTurns) % 4,
      flipHorizontal: flipHorizontal ?? this.flipHorizontal,
      flipVertical: flipVertical ?? this.flipVertical,
      crop: newCrop == null || newCrop.isFull ? null : newCrop,
    );
  }

  /// Turns the finished photo a quarter clockwise. The crop turns with it, and because
  /// flips apply after rotating, they swap axes so the photo turns the way the button says.
  Recipe rotatedClockwise() {
    final c = crop;
    return copyWith(
      quarterTurns: quarterTurns + 1,
      flipHorizontal: flipVertical,
      flipVertical: flipHorizontal,
      crop: () =>
          c == null ? null : CropRect(1 - c.y - c.height, c.x, c.height, c.width),
    );
  }

  /// Mirrors the finished photo left to right. Crop and straighten mirror with it, so a
  /// cropped photo keeps showing the same part of the picture.
  Recipe flippedHorizontally() {
    final c = crop;
    return copyWith(
      flipHorizontal: !flipHorizontal,
      crop: () =>
          c == null ? null : CropRect(1 - c.x - c.width, c.y, c.width, c.height),
    ).withValue(straightenSlider, -value(straightenSlider));
  }

  /// Mirrors the finished photo top to bottom; see [flippedHorizontally].
  Recipe flippedVertically() {
    final c = crop;
    return copyWith(
      flipVertical: !flipVertical,
      crop: () =>
          c == null ? null : CropRect(c.x, 1 - c.y - c.height, c.width, c.height),
    ).withValue(straightenSlider, -value(straightenSlider));
  }

  bool get isIdentity => this == const Recipe();

  /// This recipe with light, color and detail back at their defaults; rotation, flips,
  /// straighten and crop stay. Used to compare with the original in the same frame.
  Recipe get withoutAdjustments => Recipe(
        values: {
          for (final e in values.entries)
            if (e.key == straightenSlider.id) e.key: e.value,
        },
        quarterTurns: quarterTurns,
        flipHorizontal: flipHorizontal,
        flipVertical: flipVertical,
        crop: crop,
      );

  /// Whether any light, color or detail slider is off its default.
  bool get hasAdjustments => withoutAdjustments != this;

  /// Whether any slider of [specs] differs from its default.
  bool changes(Iterable<SliderSpec> specs) =>
      specs.any((s) => values.containsKey(s.id));

  Map<String, dynamic> toJson() {
    final groups = <String, Map<String, dynamic>>{
      'light': {},
      'color': {},
      'detail': {},
      'geometry': {},
    };
    for (final s in allSliders) {
      groups[s.group]![s.key] = value(s);
    }
    groups['geometry']!
      ..['quarter_turns'] = quarterTurns
      ..['flip_horizontal'] = flipHorizontal
      ..['flip_vertical'] = flipVertical
      ..['crop'] = crop?.toJson();
    return groups;
  }

  factory Recipe.fromJson(Map<String, dynamic> json) {
    final values = <String, double>{};
    for (final s in allSliders) {
      final group = json[s.group];
      if (group is Map<String, dynamic>) {
        final v = (group[s.key] as num?)?.toDouble();
        if (v != null && v != s.defaultValue) values[s.id] = v;
      }
    }
    final g = json['geometry'];
    final geometry = g is Map<String, dynamic> ? g : const <String, dynamic>{};
    return Recipe(
      values: values,
      quarterTurns: ((geometry['quarter_turns'] as num?)?.toInt() ?? 0) % 4,
      flipHorizontal: geometry['flip_horizontal'] == true,
      flipVertical: geometry['flip_vertical'] == true,
      crop: CropRect.fromJson(geometry['crop']),
    );
  }

  @override
  bool operator ==(Object other) =>
      other is Recipe && jsonEncode(other.toJson()) == jsonEncode(toJson());

  @override
  int get hashCode => jsonEncode(toJson()).hashCode;
}
