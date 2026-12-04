import 'dart:ui';

import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:rg_page/rg_page.dart';

/// Fetches outlines for a batch of glyphs from the core.
typedef GlyphOutlineFetcher = Future<List<GlyphOutline>> Function(
  List<GlyphRequest> requests,
);

/// The verbs of [GlyphOutline.verbs]; see `rg_bridge::api::glyphs`.
abstract final class _Verb {
  static const int moveTo = 0;
  static const int lineTo = 1;
  static const int quadTo = 2;
  static const int cubicTo = 3;
  static const int close = 4;
}

/// A [GlyphOutlineSource] that the painter can read synchronously, filled in batches from the core.
///
/// Call [prepare] with a scene before painting it: the painter asks for every glyph exactly once
/// and keeps the answer, so an outline that is missing then would stay missing.
final class GlyphOutlineCache implements GlyphOutlineSource {
  /// A cache filled through [fetch].
  GlyphOutlineCache(this._fetch);

  /// Most glyphs asked of the core in one call.
  static const int batchSize = 512;

  final GlyphOutlineFetcher _fetch;
  final Map<int, int> _unitsPerEm = {};
  final Map<(int, int), GlyphOutline> _outlines = {};

  /// Fetches the outlines of every glyph in [scene] that this cache does not have yet.
  Future<void> prepare(SceneDocument scene) async {
    final missing = <(int, int)>{};
    for (final page in scene.pages) {
      for (final item in page.items) {
        if (item is! SceneText) continue;
        for (final glyph in item.glyphs) {
          final key = (item.font, glyph.id);
          if (!_outlines.containsKey(key)) missing.add(key);
        }
      }
    }
    final requests = [
      for (final (font, glyph) in missing)
        GlyphRequest(fontId: font, glyphId: glyph),
    ];
    for (var start = 0; start < requests.length; start += batchSize) {
      final end = start + batchSize < requests.length
          ? start + batchSize
          : requests.length;
      final outlines = await _fetch(requests.sublist(start, end));
      for (final outline in outlines) {
        _outlines[(outline.fontId, outline.glyphId)] = outline;
        _unitsPerEm[outline.fontId] = outline.unitsPerEm;
      }
    }
  }

  @override
  int unitsPerEm(int fontId) => _unitsPerEm[fontId] ?? 0;

  @override
  Path? outline(int fontId, int glyphId) {
    final outline = _outlines[(fontId, glyphId)];
    if (outline == null || outline.verbs.isEmpty) return null;
    return _pathOf(outline);
  }

  Path _pathOf(GlyphOutline outline) {
    final path = Path();
    final points = outline.points;
    var at = 0;
    for (final verb in outline.verbs) {
      switch (verb) {
        case _Verb.moveTo:
          path.moveTo(points[at], points[at + 1]);
          at += 2;
        case _Verb.lineTo:
          path.lineTo(points[at], points[at + 1]);
          at += 2;
        case _Verb.quadTo:
          path.quadraticBezierTo(
            points[at],
            points[at + 1],
            points[at + 2],
            points[at + 3],
          );
          at += 4;
        case _Verb.cubicTo:
          path.cubicTo(
            points[at],
            points[at + 1],
            points[at + 2],
            points[at + 3],
            points[at + 4],
            points[at + 5],
          );
          at += 6;
        case _Verb.close:
          path.close();
        default:
          throw FormatException('unknown path verb $verb');
      }
    }
    return path;
  }
}
