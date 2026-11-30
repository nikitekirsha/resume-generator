/// Resume pages drawn from the scene the core lays out.
///
/// The scene (`rg_scene` in the Rust core) is the display list the PDF export also consumes. The
/// painter here draws it from glyph outlines, so the screen and the PDF show the same glyphs at
/// the same positions.
library;

export 'src/editing/rg_text_overlay.dart';
export 'src/editing/utf8_offsets.dart';
export 'src/paint/glyph_outline_source.dart';
export 'src/paint/json_glyph_outlines.dart';
export 'src/paint/scene_page_painter.dart';
export 'src/scene/scene_byte_range.dart';
export 'src/scene/scene_document.dart';
export 'src/scene/scene_format_exception.dart';
export 'src/scene/scene_item.dart';
export 'src/scene/scene_stroke.dart';
export 'src/scene/scene_text_source.dart';
export 'src/view/rg_page_view.dart';
