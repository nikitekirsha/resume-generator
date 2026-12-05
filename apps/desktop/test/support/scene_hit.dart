import 'dart:math' as math;
import 'dart:ui';

import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:rg_page/rg_page.dart';

/// `rg_scene::hit` in Dart, over a parsed scene, for the fake core: the same rules as the real
/// one (the integration test runs against the real one).
abstract final class SceneHit {
  /// The text position under [point] on page [page]; beside a line of text, the nearest end of
  /// that line.
  static TextHitView? hitTest(SceneDocument scene, int page, Offset point) {
    if (page < 0 || page >= scene.pages.length) return null;
    final runs = [
      for (final item in scene.pages[page].items)
        if (item is SceneText && item.source != null) item,
    ];
    for (final run in runs) {
      if (!_area(run).contains(point)) continue;
      return TextHitView(
        page: page,
        target: _target(run.source!.target),
        offset:
            run.source!.range.start +
            (run.source!.placeholder ? 0 : _runOffsetAt(run, point.dx)),
      );
    }
    final onLine = runs.where((run) {
      final bounds = _bounds(run);
      return point.dy >= bounds.top && point.dy <= bounds.bottom;
    }).toList();
    if (onLine.isEmpty) return null;
    double gap(SceneText run) {
      final bounds = _bounds(run);
      return math.max(
        math.max(bounds.left - point.dx, point.dx - bounds.right),
        0,
      );
    }

    final nearest = onLine.reduce((a, b) => gap(b) < gap(a) ? b : a);
    final source = nearest.source!;
    return TextHitView(
      page: page,
      target: _target(source.target),
      offset: point.dx <= _bounds(nearest).left
          ? source.range.start
          : source.range.end,
    );
  }

  /// The caret rectangle before byte [offset] of [field].
  static PageRectView? caret(SceneDocument scene, String field, int offset) {
    for (final (page, run) in _runsOf(scene, field)) {
      final range = run.source!.range;
      if (offset < range.start || offset > range.end) continue;
      final x = _xAtRunOffset(run, offset - range.start);
      return _view(
        page,
        Rect.fromLTWH(
          x,
          run.origin.dy - run.ascent,
          0,
          run.ascent + run.descent,
        ),
      );
    }
    return null;
  }

  /// The rectangles covering bytes [start] to [end] of [field], one per run.
  static List<PageRectView> selection(
    SceneDocument scene,
    String field,
    int start,
    int end,
  ) {
    final rects = <PageRectView>[];
    for (final (page, run) in _runsOf(scene, field)) {
      final range = run.source!.range;
      final from = math.max(start, range.start);
      final to = math.min(end, range.end);
      if (from >= to) continue;
      final left = _xAtRunOffset(run, from - range.start);
      final right = _xAtRunOffset(run, to - range.start);
      rects.add(
        _view(
          page,
          Rect.fromLTWH(
            left,
            run.origin.dy - run.ascent,
            right - left,
            run.ascent + run.descent,
          ),
        ),
      );
    }
    return rects;
  }

  static Iterable<(int, SceneText)> _runsOf(
    SceneDocument scene,
    String field,
  ) sync* {
    for (var page = 0; page < scene.pages.length; page++) {
      for (final item in scene.pages[page].items) {
        if (item is SceneText &&
            item.source?.target is SceneFieldTarget &&
            (item.source!.target as SceneFieldTarget).field == field) {
          yield (page, item);
        }
      }
    }
  }

  static TextTargetView _target(SceneSourceTarget target) => switch (target) {
    SceneFieldTarget(:final field) => TextTargetView(reference: field),
    SceneValueTarget(:final node, :final value) => TextTargetView(
      reference: node,
      value: ValueKindView.values.byName(value.name),
    ),
  };

  static PageRectView _view(int page, Rect rect) => PageRectView(
    page: page,
    rect: RectView(
      x: rect.left,
      y: rect.top,
      width: rect.width,
      height: rect.height,
    ),
  );

  static double _width(SceneText run) =>
      run.glyphs
          .map((glyph) => glyph.x + glyph.advance)
          .fold(run.origin.dx, math.max) -
      run.origin.dx;

  static Rect _bounds(SceneText run) => Rect.fromLTWH(
    run.origin.dx,
    run.origin.dy - run.ascent,
    _width(run),
    run.ascent + run.descent,
  );

  static Rect _area(SceneText run) => Rect.fromLTWH(
    run.origin.dx,
    run.origin.dy - run.ascent,
    run.text.isEmpty ? 1e9 : _width(run),
    run.ascent + run.descent,
  );

  static int _runOffsetAt(SceneText run, double x) {
    var offset = 0;
    for (final glyph in run.glyphs) {
      if (x < glyph.x + glyph.advance / 2) return glyph.cluster.start;
      offset = glyph.cluster.end;
    }
    return offset;
  }

  static double _xAtRunOffset(SceneText run, int offset) {
    for (final glyph in run.glyphs) {
      if (offset <= glyph.cluster.start) return glyph.x;
    }
    return run.origin.dx + _width(run);
  }
}
