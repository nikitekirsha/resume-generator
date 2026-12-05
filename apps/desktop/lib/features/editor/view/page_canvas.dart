import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/features/agents/view/proposal_banner.dart';
import 'package:resume_generator/features/agents/view/proposal_overlay.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/editor/controller/scene_positions.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/model/page_editing_state.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_scope.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'empty_version_state.dart';
import 'untranslated_banner.dart';

/// The canvas: the pages of the open version one below the other on `bg/canvas`, at the zoom of
/// the status bar, scrolled when they do not fit.
///
/// Scrolling selects the section in view in the outline; a scroll request (a click in the
/// outline, "Open" on a finding) brings a node to the top.
///
/// While an agent's proposal is under review the pages are the proposal's, with its changes
/// marked and the review banner over the top; they cannot be edited.
class PageCanvas extends ConsumerStatefulWidget {
  /// Shows the pages of [editor].
  const PageCanvas({required this.editor, super.key});

  /// The open resume.
  final EditorState editor;

  /// Space above the first page.
  static const double topPadding = 28;

  /// Space below the last page.
  static const double bottomPadding = RgSpacing.x8;

  /// Space between two pages.
  static const double pageGap = RgSpacing.x6;

  /// Space between the banner about untranslated texts and the first page.
  static const double bannerGap = RgSpacing.x3;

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

  /// The zoom when a pinch began; the pinch's scale is relative to it.
  double? _pinchStart;

  /// Whether Space is held outside a text field: dragging then moves the canvas.
  bool _spaceHeld = false;

  /// Where the pointer that moves the canvas was last, while it drags.
  Offset? _panFrom;

  /// Where the canvas scrolls once a zoom asked for since the last frame is laid out.
  Offset? _pendingScroll;

  /// Scrolling this far with ⌘ or Ctrl held scales the page by e (about 2.7 times).
  static const double _wheelZoomDistance = 400;
  ProposalReview? _review;

  @override
  void initState() {
    super.initState();
    _vertical.addListener(_selectSectionInView);
    HardwareKeyboard.instance.addHandler(_space);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_space);
    _vertical.dispose();
    _horizontal.dispose();
    super.dispose();
  }

  double get _scale => RgPageView.pixelsPerPoint * _zoom;

  /// The pages on show: the proposal's while it is under review, else the resume's.
  SceneDocument get _scene => _review?.scene ?? widget.editor.scene;

  double _pageTop(int index) {
    final pages = _scene.pages;
    var top = PageCanvas.topPadding;
    if (_review == null && widget.editor.views.untranslated != null) {
      top += UntranslatedBanner.height + PageCanvas.bannerGap;
    }
    for (var i = 0; i < index; i++) {
      top += pages[i].size.height * _scale + PageCanvas.pageGap;
    }
    return top;
  }

  void _scrollTo(ScrollRequest request) {
    final position = ScenePositions.find(_scene, request.nodeId);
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
    if (!_vertical.hasClients || caret.page >= _scene.pages.length) {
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
      final position = ScenePositions.find(_scene, row.id);
      if (position == null) continue;
      if (_pageTop(position.page) + position.y * _scale <= offset) {
        inView = row.id;
      }
    }
    ref
        .read(editorUiProvider.notifier)
        .selectSection(inView ?? ScenePositions.headerId);
  }

  /// Zooms to [zoom], keeping [point] of the content (as laid out now) under the pointer.
  void _zoomAround(Offset point, double zoom) {
    final ui = ref.read(editorUiProvider.notifier);
    final before = ref.read(editorUiProvider).effectiveZoom;
    ui.zoomTo(zoom);
    final after = ref.read(editorUiProvider).effectiveZoom;
    if (after == before) return;
    final laidOut = Offset(
      _horizontal.hasClients ? _horizontal.offset : 0,
      _vertical.hasClients ? _vertical.offset : 0,
    );
    final inViewport = point - laidOut;
    final scheduled = _pendingScroll != null;
    _pendingScroll =
        (inViewport + (_pendingScroll ?? laidOut)) * (after / before) -
        inViewport;
    if (scheduled) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final to = _pendingScroll;
      _pendingScroll = null;
      if (to == null) return;
      for (final (controller, offset) in [
        (_horizontal, to.dx),
        (_vertical, to.dy),
      ]) {
        if (!controller.hasClients) continue;
        controller.jumpTo(
          offset.clamp(0, controller.position.maxScrollExtent).toDouble(),
        );
      }
    });
  }

  /// A mouse wheel with ⌘ or Ctrl held zooms instead of scrolling, and so does a scale
  /// gesture a platform sends as a signal.
  void _wheel(PointerSignalEvent event) {
    if (event is PointerScaleEvent) {
      GestureBinding.instance.pointerSignalResolver.register(event, (event) {
        final scale = event as PointerScaleEvent;
        _zoomAround(
          scale.localPosition,
          ref.read(editorUiProvider).effectiveZoom * scale.scale,
        );
      });
      return;
    }
    final keys = HardwareKeyboard.instance;
    if (event is! PointerScrollEvent ||
        !(keys.isMetaPressed || keys.isControlPressed)) {
      return;
    }
    GestureBinding.instance.pointerSignalResolver.register(event, (event) {
      final scroll = event as PointerScrollEvent;
      _zoomAround(
        scroll.localPosition,
        ref.read(editorUiProvider).effectiveZoom *
            math.exp(-scroll.scrollDelta.dy / _wheelZoomDistance),
      );
    });
  }

  /// Space held while no text is edited turns dragging into moving the canvas, as in design
  /// tools. The canvas then claims the key and its repeats, so that the system does not beep
  /// for a key nobody handled; in a text field or a field on the page Space is left alone.
  bool _space(KeyEvent event) {
    if (event.logicalKey != LogicalKeyboardKey.space) return false;
    if (_editingText()) {
      if (_spaceHeld && mounted) setState(() => _spaceHeld = false);
      return false;
    }
    final held = event is! KeyUpEvent;
    if (held != _spaceHeld && mounted) setState(() => _spaceHeld = held);
    return true;
  }

  /// Whether text is being edited: a field on the page or a text field elsewhere.
  bool _editingText() =>
      ref.read(pageEditingProvider).active != null ||
      FocusManager.instance.primaryFocus?.context
              ?.findAncestorWidgetOfExactType<EditableText>() !=
          null;

  /// A drag with the middle button, or with Space held, moves the canvas.
  void _panStart(PointerDownEvent event) {
    if (_spaceHeld || event.buttons & kMiddleMouseButton != 0) {
      setState(() => _panFrom = event.position);
    }
  }

  void _panMove(PointerMoveEvent event) {
    final from = _panFrom;
    if (from == null) return;
    final delta = event.position - from;
    _panFrom = event.position;
    for (final (controller, by) in [
      (_horizontal, delta.dx),
      (_vertical, delta.dy),
    ]) {
      if (!controller.hasClients) continue;
      controller.jumpTo(
        (controller.offset - by)
            .clamp(0, controller.position.maxScrollExtent)
            .toDouble(),
      );
    }
  }

  void _panEnd(PointerEvent _) {
    if (_panFrom != null) setState(() => _panFrom = null);
  }

  void _pinch(PointerPanZoomUpdateEvent event) {
    final start = _pinchStart;
    if (start == null || event.scale == 1) return;
    _zoomAround(event.localPosition, start * event.scale);
  }

  /// Scrolls just far enough to bring the block of the change under review into view.
  void _scrollToChange() {
    final rect = _review?.currentMark?.rects.firstOrNull;
    if (rect == null || !_vertical.hasClients) return;
    final top = _pageTop(rect.page) + rect.y * _scale;
    final bottom = top + rect.height * _scale;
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

  @override
  Widget build(BuildContext context) {
    final ui = ref.watch(editorUiProvider);
    final review = _review = ref.watch(proposalReviewProvider).value;
    ref.listen(
      proposalReviewProvider.select(
        (review) => (review.value?.proposal.id, review.value?.current),
      ),
      (_, change) {
        if (change.$1 != null) {
          WidgetsBinding.instance.addPostFrameCallback(
            (_) => _scrollToChange(),
          );
        }
      },
    );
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
    final scene = _scene;
    final pages = scene.pages;
    final included = widget.editor.views.included;
    final missing = review == null ? widget.editor.views.untranslated : null;
    final empty =
        review == null &&
        !included.nodes.any((node) => node.depth == 0 && node.ticked);
    final canvas = ColoredBox(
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
                  // Inside the scroll views, so that a wheel with ⌘ or Ctrl zooms before
                  // they scroll.
                  child: Listener(
                    onPointerSignal: _wheel,
                    onPointerDown: _panStart,
                    onPointerMove: _panMove,
                    onPointerUp: _panEnd,
                    onPointerCancel: _panEnd,
                    onPointerPanZoomStart: (_) =>
                        _pinchStart = ref.read(editorUiProvider).effectiveZoom,
                    onPointerPanZoomUpdate: _pinch,
                    onPointerPanZoomEnd: (_) => _pinchStart = null,
                    child: ConstrainedBox(
                      constraints: BoxConstraints(
                        minWidth: constraints.maxWidth,
                      ),
                      child: Padding(
                        padding: const EdgeInsets.only(
                          top: PageCanvas.topPadding,
                          bottom: PageCanvas.bottomPadding,
                        ),
                        child: Column(
                          children: [
                            if (missing != null)
                              UntranslatedBanner(
                                missing: missing,
                                revision: widget.editor.revision,
                                versionKey: widget.editor.openVersion?.id ?? '',
                                width: paperWidth,
                              ),
                            if (missing != null)
                              const SizedBox(height: PageCanvas.bannerGap),
                            for (var i = 0; i < pages.length; i++) ...[
                              if (i > 0)
                                const SizedBox(height: PageCanvas.pageGap),
                              RgPageView(
                                page: pages[i],
                                outlines:
                                    review?.outlines ?? widget.editor.outlines,
                                zoom: _zoom,
                                overlay: review != null
                                    ? ProposalOverlay(
                                        review: review,
                                        page: i,
                                        scale: _scale,
                                      )
                                    : Stack(
                                        clipBehavior: Clip.none,
                                        children: [
                                          Positioned.fill(
                                            child: PageEditingSurface(
                                              page: i,
                                              scale: _scale,
                                            ),
                                          ),
                                          if (empty && i == 0)
                                            EmptyVersionState(
                                              page: pages[i],
                                              scale: _scale,
                                            ),
                                        ],
                                      ),
                                semanticLabel: tr(
                                  'Page {page} of {pages}: {title}',
                                  {
                                    'page': i + 1,
                                    'pages': pages.length,
                                    'title': scene.title,
                                  },
                                ),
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
        },
      ),
    );
    final panning = _spaceHeld || _panFrom != null;
    return Stack(
      children: [
        Positioned.fill(child: canvas),
        // While Space is held the page takes no clicks: a drag moves the canvas.
        if (panning)
          Positioned.fill(
            child: MouseRegion(
              cursor: _panFrom == null
                  ? SystemMouseCursors.grab
                  : SystemMouseCursors.grabbing,
              child: Listener(
                behavior: HitTestBehavior.opaque,
                onPointerSignal: _wheel,
                onPointerDown: _panStart,
                onPointerMove: _panMove,
                onPointerUp: _panEnd,
                onPointerCancel: _panEnd,
              ),
            ),
          ),
        if (review != null)
          Positioned(
            top: 0,
            left: 0,
            right: 0,
            child: ProposalBanner(review: review),
          ),
      ],
    );
  }

  static const double _scrollbarThickness = 8;
}
