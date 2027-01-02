import 'package:flutter/material.dart';

import '../models/recipe.dart';
import '../widgets/adjustment_slider.dart';
import 'crop_aspect_picker.dart';
import 'editor_controller.dart';

/// The editor's sections. Shown stacked on wide screens and as tabs on narrow ones.
enum EditorSection {
  light('Light', Icons.wb_sunny_outlined, lightSliders),
  color('Color', Icons.palette_outlined, colorSliders),
  detail('Detail', Icons.blur_on, detailSliders),
  crop('Crop', Icons.crop_rotate, []);

  const EditorSection(this.label, this.icon, this.sliders);
  final String label;
  final IconData icon;
  final List<SliderSpec> sliders;
}

/// The controls of one section.
class SectionControls extends StatelessWidget {
  const SectionControls({super.key, required this.controller, required this.section});

  final EditorController controller;
  final EditorSection section;

  @override
  Widget build(BuildContext context) {
    if (section == EditorSection.crop) return CropControls(controller: controller);
    final recipe = controller.recipe;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final spec in section.sliders)
          AdjustmentSlider(
            spec: spec,
            value: recipe.value(spec),
            onChangeStart: controller.beginChange,
            onChanged: (v) =>
                controller.update(controller.recipe.withValue(spec, v)),
          ),
      ],
    );
  }
}

class CropControls extends StatelessWidget {
  const CropControls({super.key, required this.controller});

  final EditorController controller;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final recipe = c.recipe;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              if (!c.cropping)
                FilledButton.tonalIcon(
                  onPressed: c.preview == null ? null : c.startCrop,
                  icon: const Icon(Icons.crop),
                  label: Text(recipe.crop == null ? 'Crop' : 'Edit crop'),
                )
              else ...[
                FilledButton.icon(
                  onPressed: () => c.finishCrop(keep: true),
                  icon: const Icon(Icons.check),
                  label: const Text('Done'),
                ),
                OutlinedButton(
                  onPressed: () => c.finishCrop(keep: false),
                  child: const Text('Cancel'),
                ),
              ],
              if (!c.cropping && recipe.crop != null)
                OutlinedButton(
                  onPressed: () => c.apply(recipe.copyWith(crop: () => null)),
                  child: const Text('Remove crop'),
                ),
            ],
          ),
        ),
        if (c.cropping)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Row(
              children: [
                Expanded(
                  child: CropAspectMenu(
                    selected: c.cropAspectName,
                    onSelected: c.setCropAspect,
                  ),
                ),
                const SizedBox(width: 16),
                CropDirectionButton(
                  portrait: c.cropPortrait,
                  onPressed: c.canTurnCrop ? c.turnCrop : null,
                ),
              ],
            ),
          ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
          child: Row(
            children: [
              IconButton(
                tooltip: 'Rotate 90°',
                icon: const Icon(Icons.rotate_90_degrees_cw_outlined),
                onPressed: c.cropping ? null : () => c.apply(recipe.rotatedClockwise()),
              ),
              IconButton(
                tooltip: 'Flip horizontally',
                isSelected: recipe.flipHorizontal,
                icon: const Icon(Icons.flip),
                onPressed:
                    c.cropping ? null : () => c.apply(recipe.flippedHorizontally()),
              ),
              IconButton(
                tooltip: 'Flip vertically',
                isSelected: recipe.flipVertical,
                icon: const RotatedBox(quarterTurns: 1, child: Icon(Icons.flip)),
                onPressed:
                    c.cropping ? null : () => c.apply(recipe.flippedVertically()),
              ),
            ],
          ),
        ),
        AdjustmentSlider(
          spec: straightenSlider,
          value: recipe.value(straightenSlider),
          onChangeStart: c.beginStraighten,
          onChanged: (v) => c.update(c.recipe.withValue(straightenSlider, v)),
          onChangeEnd: c.endStraighten,
        ),
      ],
    );
  }
}
