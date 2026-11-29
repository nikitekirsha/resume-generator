import 'package:flutter/widgets.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

/// The canvas: the pages of the open version one below the other at 100 % on `bg/canvas`,
/// scrolled when they do not fit.
class PageCanvas extends StatefulWidget {
  /// Shows [scene] with glyphs from [outlines].
  const PageCanvas({required this.scene, required this.outlines, super.key});

  /// The laid-out pages.
  final SceneDocument scene;

  /// The outlines of every glyph of [scene].
  final GlyphOutlineCache outlines;

  /// Space above the first page (design: canvas padding).
  static const double topPadding = 28;

  /// Space below the last page.
  static const double bottomPadding = RgSpacing.x8;

  /// Space between two pages.
  static const double pageGap = RgSpacing.x6;

  @override
  State<PageCanvas> createState() => _PageCanvasState();
}

class _PageCanvasState extends State<PageCanvas> {
  final ScrollController _vertical = ScrollController();
  final ScrollController _horizontal = ScrollController();

  @override
  void dispose() {
    _vertical.dispose();
    _horizontal.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final pages = widget.scene.pages;
    return ColoredBox(
      color: RgColors.bgCanvas,
      child: LayoutBuilder(
        builder: (context, constraints) => RawScrollbar(
          controller: _vertical,
          thumbColor: RgColors.borderDefault,
          radius: const Radius.circular(RgRadii.chipValue),
          thickness: _scrollbarThickness,
          child: SingleChildScrollView(
            controller: _vertical,
            child: SingleChildScrollView(
              controller: _horizontal,
              scrollDirection: Axis.horizontal,
              child: ConstrainedBox(
                constraints: BoxConstraints(minWidth: constraints.maxWidth),
                child: Padding(
                  padding: const EdgeInsets.only(
                    top: PageCanvas.topPadding,
                    bottom: PageCanvas.bottomPadding,
                  ),
                  child: Column(
                    children: [
                      for (var index = 0; index < pages.length; index++) ...[
                        if (index > 0)
                          const SizedBox(height: PageCanvas.pageGap),
                        RgPageView(
                          page: pages[index],
                          outlines: widget.outlines,
                          semanticLabel:
                              'Page ${index + 1} of ${pages.length}: ${widget.scene.title}',
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  static const double _scrollbarThickness = 8;
}
