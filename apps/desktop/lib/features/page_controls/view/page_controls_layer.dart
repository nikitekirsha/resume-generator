import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import '../controller/page_controls_controller.dart';
import '../controller/page_controls_state.dart';
import '../controller/page_highlight.dart';
import '../model/page_blocks.dart';
import '../model/page_picker.dart';
import 'add_section_menu.dart';
import 'anchored_picker.dart';
import 'block_handle.dart';
import 'block_toolbar.dart';
import 'contact_popover.dart';
import 'controls_hover.dart';
import 'dates_editor.dart';
import 'own_text_chip.dart';
import 'own_text_mark.dart';
import 'pointer_claim.dart';
import 'section_settings_popover.dart';
import 'tag_editor.dart';

/// What the page shows around the block under the pointer, and the pickers that are open on
/// it: the dashed outline, the handle, the toolbar, the "+" of the contact line, the drop line
/// of a drag, the own-text chip of the field being edited and the hints of the values. It sits
/// in the overlay of one page.
class PageControlsLayer extends ConsumerWidget {
  /// The controls of page [page] drawn at [scale] logical pixels per point.
  const PageControlsLayer({required this.page, required this.scale, super.key});

  /// Zero-based page index.
  final int page;

  /// Logical pixels per point.
  final double scale;

  /// Message of the hint over the dates.
  static String get datesHint =>
      tr('Click to choose dates. Typing "3/21" or "Mar 2021" works too');

  /// Message of the hint over a contact.
  static String get contactHint =>
      tr('Click to edit. Phone numbers are formatted as you type');

  Rect _px(Rect points) => Rect.fromLTRB(
    points.left * scale,
    points.top * scale,
    points.right * scale,
    points.bottom * scale,
  );

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controls = ref.watch(pageControlsProvider);
    final controller = ref.read(pageControlsProvider.notifier);
    final scene = ref.watch(
      editorControllerProvider.select((editor) => editor.value?.scene),
    );
    final active = ref.watch(pageEditingProvider.select((s) => s.active));
    final blocks = ref.watch(pageEditingProvider.select((s) => s.blocks));
    final ownBlock = blocks.where((block) => block.page == page).firstOrNull;
    final hovered = controls.hovered;
    final target = controller.target;
    final drag = controls.drag;
    final picker = controls.picker;
    final onPage = hovered != null && hovered.page == page;
    final versionName = controller.versionName;
    final highlight = ref.watch(pageHighlightProvider);

    final children = <Widget>[
      if (scene != null) ..._valueHints(scene),
      if (scene != null) ..._ownMarks(controls, controller, scene, versionName),
      if (onPage && target != null && target.page == page)
        Positioned.fromRect(
          key: const ValueKey('outline'),
          rect: _px(target.rect).inflate(3),
          child: const IgnorePointer(
            child: CustomPaint(painter: _DashedOutline(RgColors.accentDefault)),
          ),
        ),
      if (highlight != null && highlight.page == page)
        Positioned.fromRect(
          key: const ValueKey('highlight'),
          rect: _px(highlight.rect).inflate(3),
          child: const IgnorePointer(
            child: CustomPaint(painter: _DashedOutline(RgColors.accentDefault)),
          ),
        ),
      if (onPage && target != null && target.page == page && drag == null)
        _toolbar(context, controller, target, versionName),
      if (onPage) _handle(controller, hovered),
      if (drag != null && drag.indicator != null && drag.indicatorPage == page)
        Positioned(
          key: const ValueKey('drop line'),
          left: drag.indicator!.left * scale,
          top: drag.indicator!.top * scale - 1,
          width: drag.indicator!.width * scale,
          height: 2,
          child: const IgnorePointer(
            child: ColoredBox(color: RgColors.accentDefault),
          ),
        ),
      if (active != null && active.own && ownBlock != null)
        _ownChip(ref, ownBlock.rect, versionName),
      if (picker != null && picker.page == page)
        ..._picker(context, ref, picker, controller),
    ];
    return Stack(clipBehavior: Clip.none, children: children);
  }

  Widget _toolbar(
    BuildContext context,
    PageControlsController controller,
    PageBlock target,
    String versionName,
  ) {
    final rect = _px(target.rect);
    return Positioned(
      key: const ValueKey('toolbar'),
      left: rect.left,
      width: rect.width,
      top: rect.top - BlockToolbar.overlap - BlockToolbar.height + 4,
      child: Align(
        alignment: Alignment.centerRight,
        child: PointerClaim(
          child: ControlsHover(
            child: BlockToolbar(
              block: target,
              versionName: versionName,
              onMoveUp: () => controller.move(target, down: false),
              onMoveDown: () => controller.move(target, down: true),
              onHide: () => controller.hide(target),
              onDuplicate: () => controller.duplicate(target),
              onSettings: () => controller.openSectionSettings(
                controller.blockOf(target.section) ?? target,
              ),
              onDelete: () => controller.confirmDelete(context, target),
              onAdd: () => controller.addTo(
                target.kind == PageBlockKind.entry
                    ? target.section
                    : target.node,
                after: target.kind == PageBlockKind.entry ? target.node : null,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _handle(PageControlsController controller, PageBlock block) {
    final rect = _px(block.rect);
    // The contact line stays where it is: its handle only adds.
    final movable = block.kind != PageBlockKind.contacts;
    final width = movable ? BlockHandle.width : BlockHandle.addOnlyWidth;
    return Positioned(
      key: const ValueKey('handle'),
      left: rect.left - width - 4,
      top: rect.top,
      child: PointerClaim(
        child: ControlsHover(
          child: Builder(
            builder: (context) => BlockHandle(
              message: movable ? null : tr('Add a contact'),
              onAdd: () => controller.addBelow(block),
              onDragStart: movable ? () => controller.startDrag(block) : null,
              onDragUpdate: movable
                  ? (global) {
                      final box = context
                          .findAncestorRenderObjectOfType<RenderStack>();
                      if (box == null) return;
                      controller.dragTo(
                        page,
                        box.globalToLocal(global) / scale,
                      );
                    }
                  : null,
              onDragEnd: movable ? controller.drop : null,
            ),
          ),
        ),
      ),
    );
  }

  Widget _ownChip(WidgetRef ref, Rect block, String versionName) {
    final rect = _px(block);
    return Positioned(
      key: const ValueKey('own text'),
      left: rect.left,
      top: rect.top - OwnTextChip.height - 4,
      child: PointerClaim(
        child: OwnTextChip(
          versionName: versionName,
          onBackToShared: ref.read(pageEditingProvider.notifier).backToShared,
        ),
      ),
    );
  }

  List<Widget> _valueHints(SceneDocument scene) {
    if (page >= scene.pages.length) return const [];
    return [
      for (final item in scene.pages[page].items)
        if (item is SceneText && item.source?.target is SceneValueTarget)
          if (_runRect(item) case final rect)
            Positioned.fromRect(
              rect: rect,
              child: RgTooltip(
                message:
                    (item.source!.target as SceneValueTarget).value ==
                        SceneValueKind.dates
                    ? datesHint
                    : contactHint,
                child: const MouseRegion(
                  cursor: SystemMouseCursors.click,
                  child: ColoredBox(color: Color(0x00000000)),
                ),
              ),
            ),
    ];
  }

  List<Widget> _ownMarks(
    PageControlsState controls,
    PageControlsController controller,
    SceneDocument scene,
    String versionName,
  ) {
    final columns = controls.blocks.columns;
    if (page >= columns.length) return const [];
    return [
      for (final field in controls.ownFields)
        if (SceneRuns.boundsOfField(scene, page, field) case final rect?)
          Positioned(
            key: ValueKey('own $field'),
            left: columns[page].$2 * scale + _ownMarkGap,
            top: _px(rect).top + (_px(rect).height - OwnTextMark.hitSize) / 2,
            child: PointerClaim(
              child: OwnTextMark(
                versionName: versionName,
                onBackToShared: () => controller.backToShared(field),
              ),
            ),
          ),
    ];
  }

  static const double _ownMarkGap = 4;

  Rect _runRect(SceneText run) {
    final left = run.glyphs.isEmpty ? run.origin.dx : run.glyphs.first.x;
    final right = run.glyphs.isEmpty
        ? run.origin.dx
        : run.glyphs.last.x + run.glyphs.last.advance;
    return _px(
      Rect.fromLTRB(
        left,
        run.origin.dy - run.ascent,
        right,
        run.origin.dy + run.descent,
      ),
    );
  }

  static const double _tagEditorInset = 4;

  /// The left and right edge of the text column of this page, in points.
  (double, double) _column(WidgetRef ref) {
    final columns = ref.read(pageControlsProvider).blocks.columns;
    return page < columns.length ? columns[page] : (0, 0);
  }

  List<Widget> _picker(
    BuildContext context,
    WidgetRef ref,
    PagePicker picker,
    PageControlsController controller,
  ) {
    final anchor = _px(picker.anchor);
    // The children above the picker come and go (hints, the toolbar, the draft contact), so
    // the key keeps the open picker and what was typed into it in place.
    return [
      KeyedSubtree(
        key: ObjectKey(picker),
        child: switch (picker) {
          DatesPicker(:final entry, :final end) => Positioned(
            left: anchor.left - 2,
            top: anchor.top - 1,
            child: PointerClaim(
              child: DatesEditor(
                entry: entry,
                end: end,
                fontSize: anchor.height / 1.3,
                onClose: controller.closePicker,
              ),
            ),
          ),
          ContactPicker(:final contact) => AnchoredPicker(
            anchor: anchor,
            onClose: controller.closePicker,
            builder: (_) => ContactPopover(
              contact: contact,
              onDone: controller.closePicker,
            ),
          ),
          SectionSettingsPicker(:final section) => AnchoredPicker(
            anchor: anchor,
            onClose: controller.closePicker,
            builder: (_) => SectionSettingsPopover(
              section: section,
              onClose: controller.closePicker,
            ),
          ),
          AddSectionPicker(:final after) => AnchoredPicker(
            anchor: anchor,
            framed: false,
            onClose: controller.closePicker,
            builder: (_) => AddSectionMenu(
              onPick: (kind) => controller.insertSection(kind, after: after),
              onClose: controller.closePicker,
            ),
          ),
          TagsPicker(:final node) => Positioned(
            left: _column(ref).$1 * scale - _tagEditorInset,
            top: anchor.top - _tagEditorInset,
            width:
                (_column(ref).$2 - _column(ref).$1) * scale +
                2 * _tagEditorInset,
            child: PointerClaim(
              child: TagEditor(
                node: node,
                scale: scale,
                onClose: controller.closePicker,
              ),
            ),
          ),
        },
      ),
    ];
  }
}

/// A dashed rounded rectangle around the block the toolbar acts on.
class _DashedOutline extends CustomPainter {
  const _DashedOutline(this.color);

  final Color color;

  static const double _dash = 4;
  static const double _gap = 3;

  @override
  void paint(Canvas canvas, Size size) {
    final path = Path()
      ..addRRect(
        RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(3)),
      );
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1;
    for (final metric in path.computeMetrics()) {
      for (var at = 0.0; at < metric.length; at += _dash + _gap) {
        canvas.drawPath(metric.extractPath(at, at + _dash), paint);
      }
    }
  }

  @override
  bool shouldRepaint(_DashedOutline oldDelegate) => oldDelegate.color != color;
}
