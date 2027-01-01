import 'package:flutter/material.dart';

import 'crop_math.dart';

const _controlHeight = 44.0;

/// Drop-down list of the crop ratios in [cropAspects].
class CropAspectMenu extends StatelessWidget {
  const CropAspectMenu({super.key, required this.selected, required this.onSelected});

  final String selected;
  final ValueChanged<String> onSelected;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // The list is as wide as the field it opens from.
    return LayoutBuilder(
      builder: (context, constraints) => MenuAnchor(
        menuChildren: [
          for (final name in cropAspects.keys)
            SizedBox(
              width: constraints.maxWidth,
              child: Semantics(
                selected: name == selected,
                child: MenuItemButton(
                  autofocus: name == selected,
                  style: MenuItemButton.styleFrom(
                    minimumSize: const Size.fromHeight(_controlHeight),
                    backgroundColor: name == selected ? scheme.secondaryContainer : null,
                    foregroundColor: name == selected ? scheme.onSecondaryContainer : null,
                  ),
                  trailingIcon: name == selected ? const Icon(Icons.check, size: 18) : null,
                  onPressed: () => onSelected(name),
                  child: Text(name),
                ),
              ),
            ),
        ],
        builder: (context, menu, _) => OutlinedButton(
          style: OutlinedButton.styleFrom(
            minimumSize: const Size.fromHeight(_controlHeight),
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            padding: const EdgeInsetsDirectional.only(start: 14, end: 10),
            foregroundColor: scheme.onSurface,
            shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
          ),
          onPressed: () => menu.isOpen ? menu.close() : menu.open(),
          child: Row(
            children: [
              Text('Ratio', style: TextStyle(color: scheme.onSurfaceVariant)),
              const SizedBox(width: 12),
              Expanded(child: Text(selected)),
              const Icon(Icons.arrow_drop_down, size: 24),
            ],
          ),
        ),
      ),
    );
  }
}

/// Turns the crop between portrait and landscape. The icon shows both, the current one filled.
class CropDirectionButton extends StatelessWidget {
  const CropDirectionButton({super.key, required this.portrait, required this.onPressed});

  final bool portrait;

  /// Null when the ratio has no direction.
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final enabled = onPressed != null;
    return IconButton.outlined(
      tooltip: !enabled
          ? 'Free and 1:1 have no direction'
          : portrait
              ? 'Portrait. Switch to landscape'
              : 'Landscape. Switch to portrait',
      style: IconButton.styleFrom(
        fixedSize: const Size.square(_controlHeight),
        padding: EdgeInsets.zero,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
      onPressed: onPressed,
      icon: CustomPaint(
        size: const Size.square(32),
        painter: _DirectionPainter(
          portrait: enabled ? portrait : null,
          filled: scheme.primary,
          outline: scheme.onSurface.withValues(alpha: enabled ? 1 : 0.38),
        ),
      ),
    );
  }
}

class _DirectionPainter extends CustomPainter {
  _DirectionPainter({required this.portrait, required this.filled, required this.outline});

  /// Which frame is filled; null for neither.
  final bool? portrait;
  final Color filled;
  final Color outline;

  @override
  void paint(Canvas canvas, Size size) {
    void frame(Rect rect, {required bool current}) {
      final shape = RRect.fromRectAndRadius(rect, const Radius.circular(1.5));
      final paint = Paint()
        ..color = current ? filled : outline
        ..strokeWidth = 1.75
        ..style = PaintingStyle.stroke;
      canvas.drawRRect(shape, paint);
      if (current) canvas.drawRRect(shape, paint..style = PaintingStyle.fill);
    }

    frame(const Rect.fromLTWH(2.5, 8, 9, 15), current: portrait == true);
    frame(const Rect.fromLTWH(14.5, 14, 15, 9), current: portrait == false);
  }

  @override
  bool shouldRepaint(_DirectionPainter old) =>
      old.portrait != portrait || old.filled != filled || old.outline != outline;
}
