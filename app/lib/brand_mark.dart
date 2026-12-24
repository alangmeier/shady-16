import 'package:flutter/material.dart';

/// The Shady 16 logo tile (rays of the EV scale), drawn from `assets/brand/mark.png`.
///
/// Decorative: every place that shows it also shows the name "Shady 16" or
/// the library name in text, so screen readers skip it.
class BrandMark extends StatelessWidget {
  const BrandMark({super.key, this.height = 28});

  /// Height in logical pixels; the tile is square.
  final double height;

  @override
  Widget build(BuildContext context) {
    return Image.asset(
      'assets/brand/mark.png',
      height: height,
      width: height,
      filterQuality: FilterQuality.medium,
      excludeFromSemantics: true,
    );
  }
}
