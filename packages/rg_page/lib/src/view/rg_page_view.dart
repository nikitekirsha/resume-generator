import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

import '../paint/glyph_outline_source.dart';
import '../paint/scene_page_painter.dart';
import '../scene/scene_document.dart';

/// One page of the resume at a zoom, on a transparent background with the page shadow of the
/// canvas.
///
/// At zoom 1.0 a point is 4/3 logical pixels, so an A4 page is about 794 by 1123. The widget is
/// exactly as large as the paper; the canvas around it belongs to the parent. Screen readers get
/// the page as an image described by [semanticLabel].
class RgPageView extends StatefulWidget {
  /// Shows [page] drawn from [outlines].
  const RgPageView({
    super.key,
    required this.page,
    required this.outlines,
    required this.semanticLabel,
    this.zoom = 1.0,
    this.overlay,
  });

  /// Logical pixels per point at zoom 1.0 (96 dpi against 72 points per inch).
  static const double pixelsPerPoint = 4 / 3;

  /// The page to show.
  final ScenePage page;

  /// Where glyph outlines come from.
  final GlyphOutlineSource outlines;

  /// What the page is, for assistive technology ("Page 1 of 2, Standard theme").
  final String semanticLabel;

  /// Scale relative to 100 %.
  final double zoom;

  /// Drawn over the paper at the paper's size, outside the painted picture: the caret and the
  /// selection of the text being edited, and whatever takes pointer input on the page.
  final Widget? overlay;

  @override
  State<RgPageView> createState() => _RgPageViewState();
}

class _RgPageViewState extends State<RgPageView> {
  late ScenePagePainter _painter = ScenePagePainter(
    page: widget.page,
    outlines: widget.outlines,
  );

  @override
  void didUpdateWidget(RgPageView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.outlines, widget.outlines)) {
      _painter.dispose();
      _painter = ScenePagePainter(page: widget.page, outlines: widget.outlines);
    } else if (!identical(oldWidget.page, widget.page)) {
      final old = _painter;
      _painter = old.withPage(widget.page);
      old.dispose();
    }
  }

  @override
  void dispose() {
    _painter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scale = RgPageView.pixelsPerPoint * widget.zoom;
    final size = Size(
      widget.page.size.width * scale,
      widget.page.size.height * scale,
    );
    return Semantics(
      container: true,
      image: true,
      label: widget.semanticLabel,
      child: ExcludeSemantics(
        child: DecoratedBox(
          decoration: const BoxDecoration(boxShadow: RgShadows.page),
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              RepaintBoundary(
                child: CustomPaint(
                  painter: _painter,
                  size: size,
                  isComplex: true,
                ),
              ),
              if (widget.overlay case final overlay?)
                Positioned.fill(child: overlay),
            ],
          ),
        ),
      ),
    );
  }
}
