import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/shady_api.dart';
import '../models/library.dart';
import '../models/recipe.dart';
import 'crop_math.dart';

/// What the last successful save left on the server. [version] is null after the edit was
/// removed, or when the server doesn't send versions.
typedef SavedEdit = ({bool edited, String? version});

/// State of one editing session: the recipe, undo history, live preview and autosave.
///
/// Previews are requested with at most one request in flight; while one runs, further changes
/// only mark the preview stale, and the newest recipe is sent when it returns. That keeps the
/// server busy with the latest state instead of a queue of outdated ones.
class EditorController extends ChangeNotifier {
  EditorController({
    required this.api,
    required this.library,
    required this.asset,
  });

  final ShadyApi api;
  final String library;
  final Asset asset;

  static const _saveDelay = Duration(milliseconds: 800);
  static const _gridDelay = Duration(milliseconds: 800);
  static const _maxHistory = 100;

  Recipe _recipe = const Recipe();
  Recipe _savedRecipe = const Recipe();
  final List<Recipe> _undo = [];
  final List<Recipe> _redo = [];

  PreviewImage? preview;
  String? error;
  bool loading = true;

  /// While cropping, the preview shows the whole frame and the crop is drafted separately.
  bool cropping = false;
  CropRect draftCrop = CropRect.full;

  /// While true, the photo shows the original (no light, color or detail; same framing).
  bool comparing = false;

  /// While true, a fine level grid shows on the photo to line up horizons and verticals.
  bool straightening = false;
  Timer? _straightenTimer;

  /// Preview of [Recipe.withoutAdjustments], fetched ahead so comparing is instant.
  PreviewImage? _original;
  Recipe? _originalRecipe;
  int _originalSize = 0;
  bool _originalInFlight = false;

  /// Selected key of [cropAspects]; `Free` means no lock.
  String cropAspectName = 'Free';

  /// Direction the user turned fixed ratios to; null follows the photo.
  bool? _cropPortrait;

  /// The last crop kept, with its ratio, so reopening it restores the lock.
  ({CropRect crop, String aspectName, bool? portrait})? _keptCrop;

  /// Whether fixed ratios are applied upright.
  bool get cropPortrait => _cropPortrait ?? _photoPortrait;
  bool get _photoPortrait => imageAspect < 1;

  /// Whether the selected ratio has a direction: not `Free` or `1:1`.
  bool get canTurnCrop => (cropAspects[cropAspectName] ?? 1) != 1;

  /// The locked width / height in pixels, or null for free-form.
  double? get cropAspect {
    final ratio = cropAspects[cropAspectName];
    return ratio != null && cropPortrait ? 1 / ratio : ratio;
  }

  /// Width / height of the current preview, 1 until one has loaded.
  double get imageAspect {
    final p = preview;
    return p == null || p.height == 0 ? 1 : p.width / p.height;
  }

  int _maxSize = 1600;
  bool _previewInFlight = false;
  bool _previewStale = false;
  Timer? _saveTimer;
  Future<void>? _saving;
  SavedEdit? _lastSave;
  bool _disposed = false;

  Recipe get recipe => _recipe;
  bool get canUndo => _undo.isNotEmpty;
  bool get canRedo => _redo.isNotEmpty;
  bool get hasUnsavedChanges => _recipe != _savedRecipe;

  /// Null until something was saved in this session.
  SavedEdit? get lastSave => _lastSave;

  /// Whether there is anything to compare: some light, color or detail edit, outside cropping.
  bool get canCompare => !cropping && _recipe.hasAdjustments;

  /// Whether the original for the current framing and size is loaded.
  bool get _originalReady =>
      _original != null &&
      _originalRecipe == _recipe.withoutAdjustments &&
      _originalSize == _maxSize;

  /// Whether a compare is waiting for the original to load.
  bool get originalLoading => comparing && !_originalReady;

  /// The image to show: the original while comparing (once loaded), else the edit.
  PreviewImage? get shownPreview =>
      comparing && _originalReady ? _original : preview;

  /// Starts showing the original. Call on press; [endCompare] on release.
  void startCompare() {
    if (comparing || !canCompare) return;
    comparing = true;
    _notify();
    _requestOriginal();
  }

  void endCompare() {
    if (!comparing) return;
    comparing = false;
    _notify();
  }

  Future<void> load() async {
    try {
      _recipe = await api.getEdit(library, asset.id);
      _savedRecipe = _recipe;
      error = null;
    } on ShadyException catch (e) {
      error = e.message;
    }
    _notify();
    _requestPreview();
  }

  /// Sets the longest preview side in physical pixels. Rounded so window resizes don't spam.
  void setViewportSize(double longestSide) {
    final size = ((longestSide / 256).ceil() * 256).clamp(256, 2560);
    if (size > _maxSize) {
      _maxSize = size;
      _requestPreview();
    }
  }

  /// Call before a slider drag or any discrete edit, so it can be undone as one step.
  void beginChange() {
    _undo.add(_recipe);
    if (_undo.length > _maxHistory) _undo.removeAt(0);
    _redo.clear();
  }

  /// Like [beginChange], for the Straighten slider; [endStraighten] on release.
  void beginStraighten() {
    beginChange();
    _straightenTimer?.cancel();
    straightening = true;
    _notify();
  }

  /// Hides the grid after a moment, so single key presses don't make it flicker.
  void endStraighten() {
    _straightenTimer?.cancel();
    _straightenTimer = Timer(_gridDelay, () {
      straightening = false;
      _notify();
    });
  }

  void update(Recipe recipe) {
    if (recipe == _recipe) return;
    _recipe = recipe;
    if (!recipe.hasAdjustments) comparing = false;
    _notify();
    _requestPreview();
    _scheduleSave();
  }

  /// A discrete edit: one undo step.
  void apply(Recipe recipe) {
    if (recipe == _recipe) return;
    beginChange();
    update(recipe);
  }

  void undo() {
    if (_undo.isEmpty) return;
    _redo.add(_recipe);
    update(_undo.removeLast());
  }

  void redo() {
    if (_redo.isEmpty) return;
    _undo.add(_recipe);
    update(_redo.removeLast());
  }

  void reset() => apply(const Recipe());

  void startCrop() {
    comparing = false;
    cropping = true;
    draftCrop = _recipe.crop ?? CropRect.full;
    // The ratio isn't stored with the edit, so a crop from elsewhere opens as free-form.
    final kept = _keptCrop;
    final reopened = kept != null && kept.crop == _recipe.crop;
    cropAspectName = reopened ? kept.aspectName : 'Free';
    _cropPortrait = reopened ? kept.portrait : null;
    _notify();
    _requestPreview();
  }

  void updateCrop(CropRect crop) {
    draftCrop = crop;
    _notify();
  }

  void setCropAspect(String name) {
    cropAspectName = name;
    draftCrop = largestCrop(cropAspect, imageAspect);
    _notify();
  }

  /// Swaps a fixed ratio between portrait and landscape, staying near the current crop.
  void turnCrop() {
    if (!canTurnCrop) return;
    final portrait = !cropPortrait;
    _cropPortrait = portrait == _photoPortrait ? null : portrait;
    draftCrop = largestCrop(cropAspect, imageAspect, around: draftCrop);
    _notify();
  }

  void finishCrop({required bool keep}) {
    cropping = false;
    if (keep) {
      _keptCrop = (crop: draftCrop, aspectName: cropAspectName, portrait: _cropPortrait);
      apply(_recipe.copyWith(crop: () => draftCrop));
    } else {
      _notify();
    }
    _requestPreview();
  }

  /// Saves immediately if anything is pending. Call when leaving the editor.
  /// Completes when the newest recipe is saved, or saving it failed.
  Future<void> flush() async {
    _saveTimer?.cancel();
    if (_saving == null && !hasUnsavedChanges) return;
    await (_saving ??= _saveNewest().whenComplete(() => _saving = null));
  }

  void _scheduleSave() {
    _saveTimer?.cancel();
    _saveTimer = Timer(_saveDelay, () => unawaited(flush()));
  }

  /// Saves one recipe at a time, so an older one can't arrive after a newer one.
  Future<void> _saveNewest() async {
    Recipe recipe;
    do {
      recipe = _recipe;
      await _save(recipe);
    } while (recipe != _recipe);
  }

  Future<void> _save(Recipe recipe) async {
    try {
      if (recipe.isIdentity) {
        await api.deleteEdit(library, asset.id);
        _lastSave = (edited: false, version: null);
      } else {
        final version = await api.saveEdit(library, asset.id, asset.name, recipe);
        _lastSave = (edited: true, version: version);
      }
      _savedRecipe = recipe;
      error = null;
    } on ShadyException catch (e) {
      error = 'Not saved: ${e.message}';
    }
    _notify();
  }

  /// The recipe the preview should show: without the crop while cropping.
  Recipe get _previewRecipe =>
      cropping ? _recipe.copyWith(crop: () => null) : _recipe;

  void _requestPreview() {
    if (_previewInFlight) {
      _previewStale = true;
      return;
    }
    unawaited(_fetchPreview());
  }

  Future<void> _fetchPreview() async {
    _previewInFlight = true;
    _previewStale = false;
    loading = true;
    _notify();
    try {
      preview = await api.preview(library, asset.id, _previewRecipe, _maxSize);
      if (error != null && !error!.startsWith('Not saved')) error = null;
    } on ShadyException catch (e) {
      error = e.message;
    }
    _previewInFlight = false;
    loading = _previewStale;
    _notify();
    if (_disposed) return;
    if (_previewStale) {
      unawaited(_fetchPreview());
    } else {
      // The edit is on screen; now fetch the original ahead of a compare.
      _requestOriginal();
    }
  }

  void _requestOriginal() {
    if (_originalInFlight || !canCompare || _originalReady) return;
    unawaited(_fetchOriginal());
  }

  Future<void> _fetchOriginal() async {
    _originalInFlight = true;
    final recipe = _recipe.withoutAdjustments;
    final size = _maxSize;
    var ok = false;
    try {
      _original = await api.preview(library, asset.id, recipe, size);
      _originalRecipe = recipe;
      _originalSize = size;
      ok = true;
    } on ShadyException {
      // Comparing keeps showing the edit; the next finished preview tries again.
    }
    _originalInFlight = false;
    if (_disposed || !comparing) return;
    _notify();
    // Framing or size changed meanwhile: fetch again for the current one.
    if (ok) _requestOriginal();
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _saveTimer?.cancel();
    _straightenTimer?.cancel();
    super.dispose();
  }
}
