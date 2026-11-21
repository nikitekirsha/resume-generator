import 'dart:ui';

import 'scene_byte_range.dart';
import 'scene_json.dart';
import 'scene_stroke.dart';
import 'scene_text_source.dart';

/// One thing painted on a page, in paint order.
sealed class SceneItem {
  const SceneItem();

  /// Reads an item by its `type`: `text`, `rect`, `line`, `ellipse` or `link`.
  factory SceneItem.read(SceneJson json) {
    final type = json.field('type');
    return switch (type.string()) {
      'text' => SceneText.read(json),
      'rect' => SceneRectItem.read(json),
      'line' => SceneLine.read(json),
      'ellipse' => SceneEllipse.read(json),
      'link' => SceneLink.read(json),
      final other => throw type.error(
        'unknown item type "$other", expected text, rect, line, ellipse or link',
      ),
    };
  }
}

/// One shaped glyph of a text run.
final class SceneGlyph {
  /// A glyph of the font with its position and cluster.
  const SceneGlyph({
    required this.id,
    required this.x,
    required this.dy,
    required this.advance,
    required this.cluster,
  });

  /// Reads `{id, x, dy, advance, cluster}`.
  factory SceneGlyph.read(SceneJson json) => SceneGlyph(
    id: json.field('id').integer(max: 0xFFFF),
    x: json.field('x').number(),
    dy: json.field('dy').number(),
    advance: json.field('advance').number(),
    cluster: SceneByteRange.read(json.field('cluster')),
  );

  /// Glyph index inside the font file.
  final int id;

  /// Absolute page x of the glyph origin, in points.
  final double x;

  /// Vertical offset from the run's baseline in points, positive downwards.
  final double dy;

  /// Horizontal advance in points.
  final double advance;

  /// The bytes of the run's text this glyph stands for.
  final SceneByteRange cluster;
}

/// Shaped text on one baseline in one font, size and color.
final class SceneText extends SceneItem {
  /// A text run; [glyphs] are in visual order.
  SceneText({
    required this.font,
    required this.size,
    required this.color,
    required this.origin,
    required this.ascent,
    required this.descent,
    required this.text,
    required List<SceneGlyph> glyphs,
    this.source,
  }) : glyphs = List.unmodifiable(glyphs);

  /// Reads a `text` item.
  factory SceneText.read(SceneJson json) => SceneText(
    font: json.field('font').integer(max: 0xFFFF),
    size: json.field('size').nonNegativeNumber(),
    color: json.field('color').color(),
    origin: json.field('origin').point(),
    ascent: json.field('ascent').nonNegativeNumber(),
    descent: json.field('descent').nonNegativeNumber(),
    text: json.field('text').string(),
    glyphs: json.field('glyphs').list().map(SceneGlyph.read).toList(),
    source: json.optionalField('source') == null
        ? null
        : SceneTextSource.read(json.field('source')),
  );

  /// The bundled font, by the number `rg_fonts` gives it.
  final int font;

  /// Font size in points.
  final double size;

  /// Fill color.
  final Color color;

  /// Start of the baseline in page points.
  final Offset origin;

  /// Distance from the baseline to the top of the line box, positive.
  final double ascent;

  /// Distance from the baseline to the bottom of the line box, positive.
  final double descent;

  /// The text the glyphs show.
  final String text;

  /// The glyphs in visual order.
  final List<SceneGlyph> glyphs;

  /// Where the text comes from; `null` for decoration such as separators and bullets. Kept as
  /// data for hit testing; painting does not use it.
  final SceneTextSource? source;
}

/// A filled and/or stroked rectangle, optionally with rounded corners.
///
/// The stroke is drawn inside the rectangle, as the PDF and the software rasterizer draw it.
final class SceneRectItem extends SceneItem {
  /// A rectangle.
  const SceneRectItem({
    required this.rect,
    required this.radius,
    this.fill,
    this.stroke,
  });

  /// Reads a `rect` item.
  factory SceneRectItem.read(SceneJson json) => SceneRectItem(
    rect: json.field('rect').rect(),
    radius: json.field('radius').nonNegativeNumber(),
    fill: json.optionalField('fill')?.color(),
    stroke: _optionalStroke(json),
  );

  /// Position and size in page points.
  final Rect rect;

  /// Corner radius in points.
  final double radius;

  /// Fill color, if any.
  final Color? fill;

  /// Outline, if any.
  final SceneStroke? stroke;
}

/// A straight line.
final class SceneLine extends SceneItem {
  /// A line from [from] to [to].
  const SceneLine({required this.from, required this.to, required this.stroke});

  /// Reads a `line` item.
  factory SceneLine.read(SceneJson json) => SceneLine(
    from: json.field('from').point(),
    to: json.field('to').point(),
    stroke: SceneStroke.read(json.field('stroke')),
  );

  /// Start in page points.
  final Offset from;

  /// End in page points.
  final Offset to;

  /// Line style.
  final SceneStroke stroke;
}

/// A filled and/or stroked ellipse inscribed in a rectangle.
final class SceneEllipse extends SceneItem {
  /// An ellipse in [rect].
  const SceneEllipse({required this.rect, this.fill, this.stroke});

  /// Reads an `ellipse` item.
  factory SceneEllipse.read(SceneJson json) => SceneEllipse(
    rect: json.field('rect').rect(),
    fill: json.optionalField('fill')?.color(),
    stroke: _optionalStroke(json),
  );

  /// Bounding box in page points.
  final Rect rect;

  /// Fill color, if any.
  final Color? fill;

  /// Outline, if any, centered on the ellipse's edge.
  final SceneStroke? stroke;
}

/// A clickable area that opens a URL. Paints nothing.
final class SceneLink extends SceneItem {
  /// A link over [rect].
  const SceneLink({required this.rect, required this.url});

  /// Reads a `link` item.
  factory SceneLink.read(SceneJson json) => SceneLink(
    rect: json.field('rect').rect(),
    url: json.field('url').string(),
  );

  /// The clickable area in page points.
  final Rect rect;

  /// Where the link goes.
  final String url;
}

SceneStroke? _optionalStroke(SceneJson json) {
  final stroke = json.optionalField('stroke');
  return stroke == null ? null : SceneStroke.read(stroke);
}
