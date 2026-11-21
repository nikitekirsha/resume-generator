import 'dart:ui';

/// Where glyph outlines come from: the bundled fonts, through the core or from recorded data.
abstract interface class GlyphOutlineSource {
  /// Font units per em of the font.
  int unitsPerEm(int fontId);

  /// The outline of a glyph in font units with y pointing up, or `null` when it has no contours
  /// (a space) or the font does not have it. The painter calls this once per glyph and keeps the
  /// result.
  Path? outline(int fontId, int glyphId);
}
