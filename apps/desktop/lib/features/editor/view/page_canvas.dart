import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/editor/controller/scene_positions.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/model/page_editing_state.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_scope.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'empty_version_page.dart';
import 'untranslated_banner.dart';

/// The canvas: the pages of the open version one below the other on `bg/canvas`, at the zoom of
/// the status bar, scrolled when they do not fit.
///
/// Scrolling selects the section in view in the outline; a scroll request (a click in the
/// outline, "Open" on a finding) brings a node to the top.
class PageCanvas extends ConsumerStatefulWidget {
  /// Shows the pages of [editor].
  const PageCanvas({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// Space above the first page (design: canvas padding).
  static const double topPadding = 28;

  /// Space below the last page.
  static const double bottomPadding = RgSpacing.x8;

  /// Space between two pages.
  static const double pageGap = RgSpacing.x6;

  /// Space left and right of the page when it is fitted to the width.
  static const double fitMargin = RgSpacing.x8;

  /// Space kept above a node the canvas scrolls to.
  static const double scrollMargin = RgSpacing.x3;

  /// The least and the most the canvas zooms to when fitting.
  static const double minimumZoom = 0.25;
  static const double maximumZoom = 3;

  @override
  ConsumerState<PageCanvas> createState() => _PageCanvasState();
}

class _PageCanvasState extends ConsumerState<PageCanvas> {
  final ScrollController _vertical = ScrollController();
  final ScrollController _horizontal = ScrollController();
  double _zoom = 1;
  bool _jumping = false;

  @override
  void initState() {
    super.initState();
    _vertical.addListener(_selectSectionInView);
  }

  @override
  void dispose() {
    _vertical.dispose();
    _horizontal.dispose();
    super.dispose();
  }

  double get _scale => RgPageView.pixelsPerPoint * _zoom;

  double _pageTop(int index) {
    final pages = widget.editor.scene.pages;
    var top = PageCanvas.topPadding;
    for (var i = 0; i < index; i++) {
      top += pages[i].size.height * _scale + PageCanvas.pageGap;
    }
    return top;
  }

  void _scrollTo(ScrollRequest request) {
    final position = ScenePositions.find(widget.editor.scene, request.nodeId);
    if (position == null || !_vertical.hasClients) return;
    final target =
        _pageTop(position.page) + position.y * _scale - PageCanvas.scrollMargin;
    _jumping = true;
    _vertical.jumpTo(
      target.clamp(0, _vertical.position.maxScrollExtent).toDouble(),
    );
    _jumping = false;
  }

  /// Scrolls just far enough to bring the caret into view.
  void _scrollToCaret(PageRect caret) {
    if (!_vertical.hasClients ||
        caret.page >= widget.editor.scene.pages.length) {
      return;
    }
    final top = _pageTop(caret.page) + caret.rect.top * _scale;
    final bottom = _pageTop(caret.page) + caret.rect.bottom * _scale;
    final position = _vertical.position;
    const margin = PageCanvas.scrollMargin * 6;
    if (top - margin < position.pixels) {
      _vertical.jumpTo(
        (top - margin).clamp(0, position.maxScrollExtent).toDouble(),
      );
    } else if (bottom + margin > position.pixels + position.viewportDimension) {
      _vertical.jumpTo(
        (bottom + margin - position.viewportDimension)
            .clamp(0, position.maxScrollExtent)
            .toDouble(),
      );
    }
  }

  void _selectSectionInView() {
    if (!_vertical.hasClients || _jumping) return;
    final offset = _vertical.offset + PageCanvas.scrollMargin * 2;
    String? inView;
    for (final row in widget.editor.outline.sections) {
      final position = ScenePositions.find(widget.editor.scene, row.id);
      if (position == null) continue;
      if (_pageTop(position.page) + position.y * _scale <= offset) {
        inView = row.id;
      }
    }
    ref
        .read(editorUiProvider.notifier)
        .selectSection(inView ?? ScenePositions.headerId);
  }

  @override
  Widget build(BuildContext context) {
    final ui = ref.watch(editorUiProvider);
    if (ui.selectedSection == null) {
      WidgetsBinding.instance.addPostFrameCallback(
        (_) => _selectSectionInView(),
      );
    }
    ref.listen(pageEditingProvider.select((editing) => editing.caret), (
      _,
      caret,
    ) {
      if (caret != null) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => _scrollToCaret(caret),
        );
      }
    });
    ref.listen(editorUiProvider.select((ui) => ui.scrollRequest), (_, request) {
      if (request != null) {
        WidgetsBinding.instance.addPostFrameCallback((_) => _scrollTo(request));
      }
    });
    final scene = widget.editor.scene;
    final pages = scene.pages;
    final included = widget.editor.views.included;
    final empty =
        included.nodes.isNotEmpty &&
        !included.nodes.any((node) => node.depth == 0 && node.ticked);
    return ColoredBox(
      color: RgColors.bgCanvas,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final pageWidth = pages.isEmpty ? 1.0 : pages.first.size.width;
          final fitZoom =
              ((constraints.maxWidth - 2 * PageCanvas.fitMargin) /
                      (pageWidth * RgPageView.pixelsPerPoint))
                  .clamp(PageCanvas.minimumZoom, PageCanvas.maximumZoom)
                  .toDouble();
          if (ui.fitWidth) {
            WidgetsBinding.instance.addPostFrameCallback(
              (_) => ref.read(editorUiProvider.notifier).reportFitZoom(fitZoom),
            );
          }
          _zoom = ui.fitWidth ? fitZoom : ui.zoom;
          final paperWidth = pageWidth * _scale;
          return RawScrollbar(
            controller: _vertical,
            thumbColor: RgColors.borderDefault,
            radius: const Radius.circular(RgRadii.chipValue),
            thickness: _scrollbarThickness,
            child: PageEditingScope(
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
                          if (widget.editor.views.untranslated
                              case final missing?)
                            UntranslatedBanner(
                              missing: missing,
                              revision: widget.editor.revision,
                              versionKey: widget.editor.openVersion?.id ?? '',
                              width: paperWidth,
                            ),
                          if (empty)
                            EmptyVersionPage(width: paperWidth, zoom: _zoom)
                          else
                            for (var i = 0; i < pages.length; i++) ...[
                              if (i > 0)
                                const SizedBox(height: PageCanvas.pageGap),
                              RgPageView(
                                page: pages[i],
                                outlines: widget.editor.outlines,
                                zoom: _zoom,
                                overlay: PageEditingSurface(
                                  page: i,
                                  scale: _scale,
                                ),
                                semanticLabel:
                                    'Page ${i + 1} of ${pages.length}: ${scene.title}',
                              ),
                            ],
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          );
        },
      ),
    );
  }

  static const double _scrollbarThickness = 8;
}
