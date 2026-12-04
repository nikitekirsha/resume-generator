import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/view/page_controls_layer.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/model/page_editing_state.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:rg_page/rg_page.dart';

import 'bullet_keyboard_hints.dart';

/// What happens on one page of the canvas: the pointer starts editing, selects and drags, and
/// the caret, the selection, the composing underline, the block outline and the keyboard hints
/// of the field being edited are drawn over the paper. It is the `overlay` of an [RgPageView].
class PageEditingSurface extends ConsumerStatefulWidget {
  /// The surface of page [page] drawn at [scale] logical pixels per point.
  const PageEditingSurface({
    required this.page,
    required this.scale,
    super.key,
  });

  /// Zero-based page index.
  final int page;

  /// Logical pixels per point.
  final double scale;

  /// How soon the next press counts as a double or triple click.
  static const Duration multiClickTime = Duration(milliseconds: 400);

  /// How far, in logical pixels, a press may be from the previous one to count as the next click.
  static const double multiClickDistance = 6;

  /// Space between the block outline and the keyboard hints, in logical pixels.
  static const double hintsGap = 7;

  /// How far the hints sit in from the left edge of the block, in logical pixels.
  static const double hintsInset = 6;

  @override
  ConsumerState<PageEditingSurface> createState() => _PageEditingSurfaceState();
}

class _PageEditingSurfaceState extends ConsumerState<PageEditingSurface> {
  Duration? _lastPress;
  Offset? _lastPressAt;
  int _clicks = 0;
  bool _overText = false;

  Offset _points(Offset local) => local / widget.scale;

  PageEditingController get _controller =>
      ref.read(pageEditingProvider.notifier);

  void _press(PointerDownEvent event) {
    if (ref.read(pageControlsProvider.notifier).takePointerClaim()) return;
    if (event.buttons != kPrimaryButton) return;
    final last = _lastPress;
    final at = _lastPressAt;
    final repeated =
        last != null &&
        at != null &&
        event.timeStamp - last <= PageEditingSurface.multiClickTime &&
        (event.localPosition - at).distance <=
            PageEditingSurface.multiClickDistance;
    _clicks = repeated ? math.min(_clicks + 1, 3) : 1;
    _lastPress = event.timeStamp;
    _lastPressAt = event.localPosition;
    _controller.pointerDown(
      widget.page,
      _points(event.localPosition),
      clicks: _clicks,
      extend: HardwareKeyboard.instance.isShiftPressed,
    );
  }

  void _hover(PointerHoverEvent event) {
    ref
        .read(pageControlsProvider.notifier)
        .hover(widget.page, _points(event.localPosition));
    final over = _controller.isTextAt(
      widget.page,
      _points(event.localPosition),
    );
    if (over != _overText) setState(() => _overText = over);
  }

  void _reportCaretOnScreen(PageRect? caret) {
    if (caret == null || caret.page != widget.page) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final box = context.findRenderObject();
      if (box is! RenderBox || !box.attached) return;
      final top = box.localToGlobal(caret.rect.topLeft * widget.scale);
      _controller.reportCaretOnScreen(top & (caret.rect.size * widget.scale));
    });
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(
      pageEditingProvider.select((state) => state.caret),
      (_, caret) => _reportCaretOnScreen(caret),
    );
    final state = ref.watch(pageEditingProvider);
    final showHints = ref.watch(
      currentSettingsProvider.select(
        (settings) => settings.editing.showBulletHints,
      ),
    );
    final scale = widget.scale;
    List<Rect> onThisPage(List<PageRect> rects) => [
      for (final rect in rects)
        if (rect.page == widget.page) rect.rect,
    ];
    final block = onThisPage(state.blocks).firstOrNull;
    final caret = state.caret;
    return MouseRegion(
      cursor: _overText ? SystemMouseCursors.text : MouseCursor.defer,
      onHover: _hover,
      onExit: (_) => ref.read(pageControlsProvider.notifier).leave(),
      child: Listener(
        behavior: HitTestBehavior.opaque,
        onPointerDown: _press,
        onPointerMove: (event) =>
            _controller.pointerMove(widget.page, _points(event.localPosition)),
        onPointerUp: (_) => _controller.pointerUp(),
        onPointerCancel: (_) => _controller.pointerUp(),
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              child: RgTextOverlay(
                scale: scale,
                block: block,
                selection: onThisPage(state.selection),
                composing: onThisPage(state.composing),
                caret: caret != null && caret.page == widget.page
                    ? caret.rect
                    : null,
              ),
            ),
            Positioned.fill(
              child: PageControlsLayer(page: widget.page, scale: scale),
            ),
            if (showHints && block != null && (state.active?.isBullet ?? false))
              Positioned(
                left: block.left * scale + PageEditingSurface.hintsInset,
                top: block.bottom * scale + PageEditingSurface.hintsGap,
                child: const BulletKeyboardHints(),
              ),
          ],
        ),
      ),
    );
  }
}
