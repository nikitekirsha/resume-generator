import 'dart:convert';
import 'dart:ui';

import '../scene/scene_format_exception.dart';
import '../scene/scene_json.dart';
import 'glyph_outline_source.dart';

/// Glyph outlines read from the `glyphs.json` that `scene-fixtures` writes:
/// `{fonts: {"<font id>": {units_per_em, glyphs: {"<glyph id>": [[op, ...coordinates], ...]}}}}`
/// with the operations `M`, `L`, `Q`, `C` and `Z` in font units, y up.
final class JsonGlyphOutlines implements GlyphOutlineSource {
  JsonGlyphOutlines._(this._fonts);

  /// Reads outlines from decoded JSON; throws [SceneFormatException] when the shape is wrong.
  factory JsonGlyphOutlines.fromJson(Object? json) {
    final fonts = <int, _Font>{};
    final members = SceneJson.root(json).field('fonts').entries();
    for (final MapEntry(:key, :value) in members) {
      final id = int.tryParse(key);
      if (id == null) {
        throw value.error('the font id "$key" is not a number');
      }
      fonts[id] = _Font.read(value);
    }
    return JsonGlyphOutlines._(fonts);
  }

  /// Reads outlines from JSON text.
  factory JsonGlyphOutlines.parse(String source) {
    final Object? decoded;
    try {
      decoded = jsonDecode(source);
    } on FormatException catch (error) {
      throw SceneFormatException(r'$', 'not JSON: ${error.message}');
    }
    return JsonGlyphOutlines.fromJson(decoded);
  }

  final Map<int, _Font> _fonts;

  @override
  int unitsPerEm(int fontId) => _fonts[fontId]?.unitsPerEm ?? 0;

  @override
  Path? outline(int fontId, int glyphId) {
    final operations = _fonts[fontId]?.glyphs[glyphId];
    if (operations == null || operations.isEmpty) return null;
    final path = Path();
    for (final operation in operations) {
      operation.applyTo(path);
    }
    return path;
  }

  /// Whether the file has an outline entry (possibly empty) for the glyph.
  bool contains(int fontId, int glyphId) =>
      _fonts[fontId]?.glyphs.containsKey(glyphId) ?? false;
}

final class _Font {
  _Font(this.unitsPerEm, this.glyphs);

  factory _Font.read(SceneJson json) {
    final glyphs = <int, List<_Operation>>{};
    for (final MapEntry(:key, :value) in json.field('glyphs').entries()) {
      final id = int.tryParse(key);
      if (id == null) throw value.error('the glyph id "$key" is not a number');
      glyphs[id] = value.list().map(_Operation.read).toList();
    }
    return _Font(
      json.field('units_per_em').integer(min: 1, max: 0xFFFF),
      glyphs,
    );
  }

  final int unitsPerEm;
  final Map<int, List<_Operation>> glyphs;
}

final class _Operation {
  const _Operation(this.name, this.c);

  factory _Operation.read(SceneJson json) {
    final parts = json.list();
    if (parts.isEmpty) throw json.error('expected [op, ...coordinates]');
    final name = parts.first.string();
    final expected = _coordinateCounts[name];
    if (expected == null) {
      throw parts.first.error(
        'unknown operation "$name", expected M, L, Q, C or Z',
      );
    }
    if (parts.length - 1 != expected) {
      throw json.error(
        '$name takes $expected coordinates, found ${parts.length - 1}',
      );
    }
    return _Operation(name, [for (final part in parts.skip(1)) part.number()]);
  }

  static const _coordinateCounts = {'M': 2, 'L': 2, 'Q': 4, 'C': 6, 'Z': 0};

  final String name;
  final List<double> c;

  void applyTo(Path path) {
    switch (name) {
      case 'M':
        path.moveTo(c[0], c[1]);
      case 'L':
        path.lineTo(c[0], c[1]);
      case 'Q':
        path.quadraticBezierTo(c[0], c[1], c[2], c[3]);
      case 'C':
        path.cubicTo(c[0], c[1], c[2], c[3], c[4], c[5]);
      default:
        path.close();
    }
  }
}
