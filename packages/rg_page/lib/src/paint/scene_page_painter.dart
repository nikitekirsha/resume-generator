import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:rg_ui/rg_ui.dart';

import '../scene/scene_document.dart';
import '../scene/scene_item.dart';
import '../scene/scene_stroke.dart';
import 'glyph_outline_source.dart';

/// Paints one scene page: white paper, then the items in order.
///
/// Text is drawn from glyph outlines, scaled by `size / unitsPerEm` with y flipped and placed at
/// `(glyph.x, origin.y + glyph.dy)`, so it matches the PDF glyph for glyph. The page is recorded
/// into a [ui.Picture] in points once and replayed scaled to the paint size, so painting costs a
/// replay until the [page] object is replaced. Pages are compared by identity: a scene change
/// produces a new [ScenePage].
///
/// The painter keeps a [ui.Picture]; call [dispose] when it is no longer used.
final class ScenePagePainter extends CustomPainter {
  /// A painter for [page] with outlines from [outlines].
  ScenePagePainter({required this.page, required this.outlines})
    : _paths = _GlyphPaths(outlines);

  ScenePagePainter._shared(this.page, this.outlines, this._paths);

  /// The page to draw.
  final ScenePage page;

  /// Where glyph outlines come from.
  final GlyphOutlineSource outlines;

  final _GlyphPaths _paths;
  ui.Picture? _picture;

  /// A painter for another [page] of the same source that keeps the glyph paths already built.
  ScenePagePainter withPage(ScenePage page) =>
      ScenePagePainter._shared(page, outlines, _paths);

  /// Paints at `size / page.size` pixels per point.
  @override
  void paint(Canvas canvas, Size size) {
    final picture = _picture ??= _record();
    canvas
      ..save()
      ..scale(size.width / page.size.width, size.height / page.size.height)
      ..drawPicture(picture)
      ..restore();
  }

  @override
  bool shouldRepaint(ScenePagePainter oldDelegate) =>
      !identical(oldDelegate.page, page) ||
      !identical(oldDelegate.outlines, outlines);

  /// Releases the recorded picture.
  void dispose() {
    _picture?.dispose();
    _picture = null;
  }

  ui.Picture _record() {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    final paper = Offset.zero & page.size;
    canvas
      ..clipRect(paper)
      ..drawRect(paper, Paint()..color = const Color(0xFFFFFFFF));
    for (final item in page.items) {
      switch (item) {
        case SceneText():
          _paintText(canvas, item);
        case SceneRectItem():
          _paintRect(canvas, item);
        case SceneLine():
          _paintLine(canvas, item);
        case SceneEllipse():
          _paintEllipse(canvas, item);
        case SceneLink():
          break;
      }
    }
    return recorder.endRecording();
  }

  void _paintText(Canvas canvas, SceneText run) {
    final unitsPerEm = outlines.unitsPerEm(run.font);
    if (unitsPerEm <= 0) return;
    final factor = run.size / unitsPerEm;
    // The hint of an empty field is the field's own text style in the interface's hint colour.
    final paint = _fillPaint(
      run.source?.placeholder ?? false ? RgColors.textTertiary : run.color,
    );
    for (final glyph in run.glyphs) {
      final path = _paths.get(run.font, glyph.id);
      if (path == null) continue;
      canvas
        ..save()
        ..translate(glyph.x, run.origin.dy + glyph.dy)
        ..scale(factor, -factor)
        ..drawPath(path, paint)
        ..restore();
    }
  }

  void _paintRect(Canvas canvas, SceneRectItem item) {
    final fill = item.fill;
    if (fill != null) {
      canvas.drawPath(_roundedRect(item.rect, item.radius), _fillPaint(fill));
    }
    final stroke = item.stroke;
    if (stroke != null) {
      // The outline lies inside the rectangle: inset by half its width.
      final inset = stroke.width / 2;
      final inner = Rect.fromLTWH(
        item.rect.left + inset,
        item.rect.top + inset,
        math.max(item.rect.width - stroke.width, 0),
        math.max(item.rect.height - stroke.width, 0),
      );
      _strokePath(
        canvas,
        _roundedRect(inner, math.max(item.radius - inset, 0)),
        stroke,
      );
    }
  }

  void _paintLine(Canvas canvas, SceneLine item) {
    final path = Path()
      ..moveTo(item.from.dx, item.from.dy)
      ..lineTo(item.to.dx, item.to.dy);
    _strokePath(canvas, path, item.stroke);
  }

  void _paintEllipse(Canvas canvas, SceneEllipse item) {
    final path = Path()..addOval(item.rect);
    final fill = item.fill;
    if (fill != null) canvas.drawPath(path, _fillPaint(fill));
    final stroke = item.stroke;
    if (stroke != null) _strokePath(canvas, path, stroke);
  }

  static Path _roundedRect(Rect rect, double radius) {
    final corner = math.min(radius, math.min(rect.width, rect.height) / 2);
    return Path()..addRRect(
      corner > 0
          ? RRect.fromRectAndRadius(rect, Radius.circular(corner))
          : RRect.fromRectXY(rect, 0, 0),
    );
  }

  static Paint _fillPaint(Color color) => Paint()
    ..color = color
    ..isAntiAlias = true;

  static void _strokePath(Canvas canvas, Path path, SceneStroke stroke) {
    final paint = Paint()
      ..color = stroke.color
      ..style = PaintingStyle.stroke
      ..strokeWidth = stroke.width
      ..strokeCap = StrokeCap.butt
      ..isAntiAlias = true;
    final on = stroke.dashOn;
    final off = stroke.dashOff;
    if (on != null && off != null && _isUsableDash(on, off)) {
      canvas.drawPath(_dashed(path, on, off), paint);
    } else {
      canvas.drawPath(path, paint);
    }
  }

  /// A dash pattern the rasterizer would draw: not all zero. An unusable pattern draws solid.
  static bool _isUsableDash(double on, double off) => on + off > 0;

  /// The dashes of every contour of [path], each contour starting with a dash.
  static Path _dashed(Path path, double on, double off) {
    final dashes = Path();
    for (final contour in path.computeMetrics()) {
      var distance = 0.0;
      while (distance < contour.length) {
        final end = math.min(distance + on, contour.length);
        if (end > distance) {
          dashes.addPath(contour.extractPath(distance, end), Offset.zero);
        }
        distance += on + off;
      }
    }
    return dashes;
  }
}

/// Glyph outlines asked from the source once per (font, glyph).
final class _GlyphPaths {
  _GlyphPaths(this._source);

  final GlyphOutlineSource _source;
  final Map<int, Path?> _cache = {};

  Path? get(int font, int glyph) {
    final key = (font << 16) | glyph;
    if (_cache.containsKey(key)) return _cache[key];
    return _cache[key] = _source.outline(font, glyph);
  }
}
