import 'dart:async';
import 'dart:ui';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';

import 'page_controls_controller.dart';

/// A place on a page shown for a moment, in points.
typedef PageHighlightPlace = ({int page, Rect rect});

/// The place on the page that "Open" of a check finding points at, outlined for a moment.
final pageHighlightProvider =
    NotifierProvider<PageHighlight, PageHighlightPlace?>(PageHighlight.new);

/// Outlines the block of a node, or the lines of a node without a block, for [duration].
class PageHighlight extends Notifier<PageHighlightPlace?> {
  /// How long the outline stays.
  static const Duration duration = Duration(milliseconds: 1500);

  Timer? _timer;

  @override
  PageHighlightPlace? build() {
    ref.onDispose(() => _timer?.cancel());
    return null;
  }

  /// Outlines [node]: its block, else the lines that show it. Nothing when it is not shown.
  void show(String node) {
    final place = _placeOf(node);
    _timer?.cancel();
    state = place;
    if (place == null) return;
    _timer = Timer(duration, () => state = null);
  }

  PageHighlightPlace? _placeOf(String node) {
    final block = ref.read(pageControlsProvider).blocks.of(node);
    if (block != null) return (page: block.page, rect: block.rect);
    final scene = ref.read(editorControllerProvider).value?.scene;
    if (scene == null) return null;
    for (var page = 0; page < scene.pages.length; page++) {
      final rect = SceneRuns.boundsOfNodes(scene, page, {node});
      if (rect != null) return (page: page, rect: rect);
    }
    return null;
  }
}
