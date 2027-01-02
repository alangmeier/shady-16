import 'package:flutter/material.dart';

import '../models/recipe.dart';

/// A labelled slider. Once moved off its default, a small arrow after the value resets it
/// (as does double-tapping the label); either is one undo step.
class AdjustmentSlider extends StatelessWidget {
  const AdjustmentSlider({
    super.key,
    required this.spec,
    required this.value,
    required this.onChangeStart,
    required this.onChanged,
    this.onChangeEnd,
  });

  final SliderSpec spec;
  final double value;
  final VoidCallback onChangeStart;
  final ValueChanged<double> onChanged;

  /// Called when a drag, key press or reset is over.
  final VoidCallback? onChangeEnd;

  String get _formatted {
    final text = value.toStringAsFixed(spec.decimals);
    final signed = spec.min < 0 && value > 0;
    return signed ? '+$text' : text;
  }

  void _reset() {
    onChangeStart();
    onChanged(spec.defaultValue);
    onChangeEnd?.call();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final changed = value != spec.defaultValue;
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(16, 0, 16, 0),
      child: Stack(
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              GestureDetector(
                behavior: HitTestBehavior.opaque,
                onDoubleTap: changed ? _reset : null,
                child: SizedBox(
                  height: _labelHeight,
                  child: Row(
                    children: [
                      Expanded(child: Text(spec.label, style: theme.textTheme.bodyMedium)),
                      Text(
                        _formatted,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: changed ? theme.colorScheme.primary : null,
                          fontFeatures: const [FontFeature.tabularFigures()],
                        ),
                      ),
                      // Room for the reset arrow, kept when it is hidden so the value never moves.
                      const SizedBox(width: _resetSlot),
                    ],
                  ),
                ),
              ),
              SliderTheme(
                data: SliderTheme.of(context).copyWith(
                  trackHeight: 2,
                  overlayShape: const RoundSliderOverlayShape(overlayRadius: 16),
                ),
                child: Slider(
                  value: value.clamp(spec.min, spec.max),
                  min: spec.min,
                  max: spec.max,
                  semanticFormatterCallback: (_) => '${spec.label} $_formatted',
                  onChangeStart: (_) => onChangeStart(),
                  onChanged: onChanged,
                  onChangeEnd: (_) => onChangeEnd?.call(),
                ),
              ),
            ],
          ),
          // The arrow sits in the label row; its 44 px target reaches into the slider's
          // empty top margin.
          if (changed)
            PositionedDirectional(
              top: 0,
              end: 0,
              width: 44,
              height: 44,
              child: IconButton(
                tooltip: 'Reset ${spec.label}',
                onPressed: _reset,
                icon: const Icon(Icons.replay, size: 16),
                style: IconButton.styleFrom(
                  padding: const EdgeInsetsDirectional.only(
                    top: (_labelHeight - 16) / 2,
                    end: (_resetSlot - 16) / 2,
                  ),
                  alignment: AlignmentDirectional.topEnd,
                  minimumSize: const Size(44, 44),
                  fixedSize: const Size(44, 44),
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  foregroundColor: theme.colorScheme.onSurfaceVariant,
                  shape: const RoundedRectangleBorder(
                    borderRadius: BorderRadius.all(Radius.circular(8)),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

const _labelHeight = 28.0;
const _resetSlot = 28.0;
