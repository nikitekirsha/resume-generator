import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/page_blocks.dart';
import '../model/page_picker.dart';
import 'page_controls_state.dart';

/// The id of the contact block, which the hint of an empty contact line names.
const String _contactBlock = 'contacts';

/// The on-page controls.
final pageControlsProvider =
    NotifierProvider<PageControlsController, PageControlsState>(
      PageControlsController.new,
    );

/// What the page offers besides typing: the handle and the toolbar of the block under the
/// pointer, the pickers for dates, contacts, tags and section settings, and dragging blocks.
///
/// Every change goes to the core as an intent through [EditorController.edit]; nothing here
/// mutates the document.
class PageControlsController extends Notifier<PageControlsState> {
  @override
  PageControlsState build() {
    ref.onDispose(() {
      _graceTimer?.cancel();
      _outwardTimer?.cancel();
    });
    ref.listen(
      editorControllerProvider.select((editor) => editor.value?.scene),
      (_, _) => refreshBlocks(),
    );
    return PageControlsState(
      blocks: _readBlocks(),
      ownFields: _session?.ownFields() ?? const [],
    );
  }

  CoreSession? get _session =>
      ref.read(editorControllerProvider).value?.session;

  EditorController get _editor => ref.read(editorControllerProvider.notifier);

  PageBlocks _readBlocks() {
    final session = _session;
    return session == null
        ? PageBlocks.empty
        : PageBlocks.of(session.pageBlocks());
  }

  /// Reads the blocks of the current pages again.
  void refreshBlocks() {
    final blocks = _readBlocks();
    final hovered = state.hovered;
    state = state.copyWith(
      blocks: blocks,
      ownFields: _session?.ownFields(),
      hovered: hovered == null ? null : _stillThere(blocks, hovered),
      clearHovered: hovered == null || _stillThere(blocks, hovered) == null,
    );
  }

  PageBlock? _stillThere(PageBlocks blocks, PageBlock block) =>
      blocks.allOf(block.node).where((b) => b.page == block.page).firstOrNull;

  // ---------------------------------------------------------------------------------------
  // Hover

  bool _claimed = false;

  /// A control of the page took the pointer press that is being dispatched, so the page must
  /// not treat it as a click on the text beneath.
  void claimPointer() => _claimed = true;

  /// Whether a control claimed the press since the last call; forgets the claim.
  bool takePointerClaim() {
    final claimed = _claimed;
    _claimed = false;
    return claimed;
  }

  /// How long the controls of a block stay after the pointer left both the block and its
  /// controls, so that the pointer can cross the gap between them. Moving out to the block
  /// around the hovered one (its entry, its section) waits as long: the toolbar sits above the
  /// hovered block, over the block around it.
  static const Duration hoverGrace = Duration(milliseconds: 150);

  Timer? _graceTimer;
  Timer? _outwardTimer;
  PageBlock? _outward;
  bool _overControls = false;

  /// The pointer is at [point] of page [page].
  void hover(int page, Offset point) {
    if (state.picker != null || state.drag != null || _overControls) return;
    final block = state.blocks.at(page, point);
    if (block == null) {
      _leaveAfterGrace();
      return;
    }
    _graceTimer?.cancel();
    _graceTimer = null;
    final hovered = state.hovered;
    if (block == hovered) {
      _cancelOutward();
      return;
    }
    if (hovered != null && _surrounds(block, hovered)) {
      if (block == _outward) return;
      _cancelOutward();
      _outward = block;
      _outwardTimer = Timer(hoverGrace, () {
        final to = _outward;
        _cancelOutward();
        if (to == null || _overControls) return;
        if (state.picker != null || state.drag != null) return;
        state = state.copyWith(hovered: to);
      });
      return;
    }
    _cancelOutward();
    state = state.copyWith(hovered: block);
  }

  /// Whether [outer] is the entry or the section that [inner] belongs to.
  bool _surrounds(PageBlock outer, PageBlock inner) {
    if (outer.page != inner.page || outer.node == inner.node) return false;
    return switch (outer.kind) {
      PageBlockKind.section => inner.section == outer.node,
      PageBlockKind.entry =>
        inner.kind == PageBlockKind.bullet &&
            state.blocks.entryOf(inner)?.node == outer.node,
      _ => false,
    };
  }

  void _cancelOutward() {
    _outwardTimer?.cancel();
    _outwardTimer = null;
    _outward = null;
  }

  /// The pointer left the page.
  void leave() => _leaveAfterGrace();

  /// The pointer is on the handle or the toolbar of the hovered block: they stay, and the
  /// block under the pointer does not change while it is there.
  void enterControls() {
    _overControls = true;
    _graceTimer?.cancel();
    _graceTimer = null;
    _cancelOutward();
  }

  /// The pointer left the handle or the toolbar.
  void exitControls() {
    _overControls = false;
    _leaveAfterGrace();
  }

  void _leaveAfterGrace() {
    _cancelOutward();
    if (state.picker != null || state.drag != null || state.hovered == null) {
      return;
    }
    _graceTimer ??= Timer(hoverGrace, () {
      _graceTimer = null;
      if (_overControls || state.picker != null || state.drag != null) return;
      state = state.copyWith(clearHovered: true);
    });
  }

  /// The block of [node] on its first page.
  PageBlock? blockOf(String node) => state.blocks.of(node);

  /// The block the toolbar acts on: the hovered one's entry or section.
  PageBlock? get target {
    final hovered = state.hovered;
    return hovered == null ? null : state.blocks.targetOf(hovered);
  }

  /// The block the keyboard shortcuts act on: the block of the field being edited, else the
  /// hovered one.
  PageBlock? get activeTarget {
    final field = ref.read(pageEditingProvider).active?.field;
    if (field != null) {
      final node = field.split('.').first;
      final block = state.blocks.of(node);
      if (block != null) return state.blocks.targetOf(block);
    }
    return target;
  }

  String get _versionName =>
      ref
          .read(editorControllerProvider)
          .value
          ?.views
          .outline
          .versions
          .where((version) => version.open)
          .firstOrNull
          ?.name ??
      '';

  /// The name of the open version, for "Hide in "Senior" only".
  String get versionName => _versionName;

  // ---------------------------------------------------------------------------------------
  // Toolbar and handle

  /// Moves the block one place up or down.
  Future<void> move(PageBlock block, {required bool down}) =>
      _editor.edit((session) {
        return down ? session.moveDown(block.node) : session.moveUp(block.node);
      });

  /// Hides the block in the open version.
  Future<void> hide(PageBlock block) {
    state = state.copyWith(clearHovered: true);
    return _editor.edit(
      (session) => session.setIncluded(block.node, included: false),
    );
  }

  /// Copies the entry below itself and starts editing its title.
  Future<void> duplicate(PageBlock block) async {
    if (block.kind != PageBlockKind.entry) return;
    final change = await _editor.edit(
      (session) => session.duplicate(block.node),
    );
    _afterBlocksChanged(change, field: 'title');
  }

  /// What the delete dialog calls [block]: "Senior Data Engineer · Northwind Logistics".
  String describe(PageBlock block) {
    final session = _session;
    if (session == null) return '';
    String text(String field) =>
        session.editableField('${block.node}.$field')?.text.trim() ?? '';
    final parts = switch (block.kind) {
      PageBlockKind.section => [text('section_title')],
      _ => [text('title'), text('organization')],
    }..removeWhere((part) => part.isEmpty);
    return parts.join(' · ');
  }

  /// Asks, then deletes the entry or section from every version.
  Future<void> confirmDelete(BuildContext context, PageBlock block) async {
    if (block.kind != PageBlockKind.entry &&
        block.kind != PageBlockKind.section) {
      return;
    }
    final isEntry = block.kind == PageBlockKind.entry;
    final name = describe(block);
    final confirmed = await showRgConfirmDialog(
      context,
      title: isEntry ? tr('Delete this entry?') : tr('Delete this section?'),
      message: name.isEmpty
          ? tr('It disappears from every version. You can undo this with ⌘Z.')
          : tr(
              '"{name}" disappears from every version. You can undo this with ⌘Z.',
              {'name': name},
            ),
      confirmLabel: tr('Delete'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed) return;
    await ref.read(pageEditingProvider.notifier).stopEditing();
    state = state.copyWith(clearHovered: true);
    await _editor.edit((session) => session.removeNode(block.node));
  }

  /// The handle's plus: a bullet gets a new bullet below it, an entry a new entry, a section
  /// a menu of sections to add.
  Future<void> addBelow(PageBlock block) async {
    switch (block.kind) {
      case PageBlockKind.bullet:
        final change = await _editor.edit(
          (session) =>
              session.insertBullet(block.node, BulletPlacementView.after, ''),
        );
        _afterBlocksChanged(change, field: 'bullet');
      case PageBlockKind.entry:
        await addTo(block.section, after: block.node);
      case PageBlockKind.section:
        state = state.copyWith(
          picker: AddSectionPicker(
            page: block.page,
            anchor: block.rect,
            after: block.node,
          ),
        );
      case PageBlockKind.contacts:
        openAddContact(block);
    }
  }

  /// Adds an empty entry, group, language or item to [section] below [after] (at the end
  /// without it) and starts editing it.
  Future<void> addTo(String section, {String? after}) async {
    final body = state.blocks.of(section)?.body;
    final change = await _editor.edit(
      (session) => session.addToSection(section, after: after),
    );
    _afterBlocksChanged(
      change,
      field: switch (body) {
        BodyKindView.skillGroups => 'group_label',
        BodyKindView.languages => 'language',
        BodyKindView.items => 'item',
        _ => 'title',
      },
    );
  }

  /// Adds a section of [kind] below [after] and starts editing it when it is prose.
  Future<void> insertSection(SectionKindView kind, {String? after}) async {
    closePicker();
    final change = await _editor.edit(
      (session) => session.insertSection(kind, after: after),
    );
    if (kind == SectionKindView.textBlock) {
      _afterBlocksChanged(change, field: 'prose');
    }
  }

  void _afterBlocksChanged(ChangeView? change, {required String field}) {
    final created = change?.created.firstOrNull;
    if (created == null) return;
    unawaited(
      ref.read(pageEditingProvider.notifier).startEditing('$created.$field'),
    );
  }

  /// The own-text mark of [field] was pressed: the text goes back to the shared one, and the
  /// field is edited with it when it was being edited.
  Future<void> backToShared(String field) async {
    final editing = ref.read(pageEditingProvider.notifier);
    if (ref.read(pageEditingProvider).active?.field == field) {
      return editing.backToShared();
    }
    await _editor.edit((session) => session.setText(field, '', own: true));
  }

  // ---------------------------------------------------------------------------------------
  // Dragging

  /// The grip of [block] was pressed.
  void startDrag(PageBlock block) {
    state = state.copyWith(
      drag: BlockDrag(block: block, before: null),
      hovered: block,
    );
    unawaited(ref.read(pageEditingProvider.notifier).stopEditing());
  }

  /// The grip is dragged to [point] of page [page]: the drop goes in front of the first
  /// sibling whose middle is below the pointer.
  void dragTo(int page, Offset point) {
    final drag = state.drag;
    if (drag == null) return;
    final siblings = state.blocks
        .siblings(drag.block)
        .where((block) => block.node != drag.block.node)
        .toList();
    PageBlock? before;
    for (final sibling in siblings) {
      final below =
          sibling.page > page ||
          (sibling.page == page && sibling.rect.center.dy > point.dy);
      if (below) {
        before = sibling;
        break;
      }
    }
    final last = siblings.lastOrNull;
    final line = before != null
        ? Rect.fromLTWH(before.rect.left, before.rect.top, before.rect.width, 0)
        : last == null
        ? null
        : Rect.fromLTWH(last.rect.left, last.rect.bottom, last.rect.width, 0);
    state = state.copyWith(
      drag: BlockDrag(
        block: drag.block,
        before: before,
        indicator: line,
        indicatorPage: before?.page ?? last?.page ?? drag.block.page,
      ),
    );
  }

  /// The grip was released: the block goes where the indicator is.
  Future<void> drop() async {
    final drag = state.drag;
    state = state.copyWith(clearDrag: true);
    if (drag == null) return;
    await _editor.edit(
      (session) => session.moveBefore(drag.block.node, drag.before?.node),
    );
  }

  /// The drag was cancelled.
  void cancelDrag() => state = state.copyWith(clearDrag: true);

  // ---------------------------------------------------------------------------------------
  // Pickers

  /// Opens [picker] and stops editing text.
  void open(PagePicker picker) {
    unawaited(ref.read(pageEditingProvider.notifier).stopEditing());
    _commitContactDraft(state.picker);
    state = state.copyWith(picker: picker);
  }

  ContactInput? _contactDraft;

  /// The contact popover of a new contact reports what is typed in it ([draft] is `null` while
  /// the field is empty); closing the popover any way but Remove adds it.
  void draftContact(ContactInput? draft) => _contactDraft = draft;

  /// Closes the open picker. A new contact that was typed but not confirmed is added; with an
  /// empty field nothing is.
  void closePicker() {
    final picker = state.picker;
    _commitContactDraft(picker);
    if (picker != null) state = state.copyWith(clearPicker: true);
  }

  void _commitContactDraft(PagePicker? closing) {
    final draft = _contactDraft;
    _contactDraft = null;
    if (closing is ContactPicker && closing.contact == null && draft != null) {
      unawaited(_editor.edit((session) => session.addContact(draft)));
    }
  }

  /// A click at [point] on a value of the page (dates, email, phone, link): opens its picker
  /// at the run. On the dates it is the picker of the start or of the end, whichever part of
  /// "Mar 2021 – Present" the click is on.
  bool openValue(
    int page,
    String node,
    ValueKindView kind,
    SceneDocument scene,
    Offset point,
  ) {
    if (kind == ValueKindView.dates) {
      final session = _session;
      final dates = session?.entryDates(node);
      final parts = SceneRuns.dateParts(
        scene,
        page,
        node,
        endOnly:
            dates != null &&
            dates.start == null &&
            dates.endKind != DateEndView.none,
      );
      if (parts == null) return false;
      final end =
          parts.end != null &&
          (parts.start == null || point.dx > parts.start!.right);
      open(
        DatesPicker(
          entry: node,
          end: end,
          page: page,
          anchor: (end ? parts.end : parts.start)!,
        ),
      );
      return true;
    }
    final rect = SceneRuns.boundsOfValue(scene, page, node, kind);
    if (rect == null) return false;
    // The hint of an empty contact line stands for the contact block: it adds the first one.
    open(
      ContactPicker(
        contact: node == _contactBlock ? null : node,
        page: page,
        anchor: rect,
      ),
    );
    return true;
  }

  /// A click on a skill, keyword or list item: turns its line into tags. Returns whether the
  /// field belongs to a line of tags.
  bool openTagsFor(String field, int page, SceneDocument scene) {
    final session = _session;
    if (session == null) return false;
    final node = field.split('.').first;
    final line = session.tagLine(node);
    if (line == null) return false;
    if (line.kind == TagKindView.items &&
        session.sectionInfo(_sectionOf(node) ?? '')?.itemsInRow == false) {
      return false;
    }
    final ids = {line.owner, for (final tag in line.tags) tag.id};
    final rect = SceneRuns.boundsOfNodes(scene, page, ids);
    if (rect == null) return false;
    open(TagsPicker(node: node, page: page, anchor: rect));
    return true;
  }

  String? _sectionOf(String node) => state.blocks.of(node)?.section;

  /// The section settings of [section], opened at its title.
  void openSectionSettings(PageBlock section) => open(
    SectionSettingsPicker(
      section: section.node,
      page: section.page,
      anchor: Rect.fromLTWH(section.rect.right - 24, section.rect.top, 24, 24),
    ),
  );

  /// A click on "Contacts" in the outline: while the resume has no contact, the popover that
  /// adds the first one opens at the hint of the empty contact line.
  void addFirstContactIfNone() {
    final block = state.blocks.of(_contactBlock);
    final outline = ref.read(editorControllerProvider).value?.views.outline;
    if (block == null || outline == null || outline.contactsCount > 0) return;
    openAddContact(block);
  }

  /// Adds a contact: opens the contact popover for a new one below the contact line.
  void openAddContact(PageBlock contacts) => open(
    ContactPicker(
      page: contacts.page,
      anchor: Rect.fromLTWH(
        contacts.rect.right - 24,
        contacts.rect.top,
        24,
        contacts.rect.height,
      ),
    ),
  );
}

/// Finds the rectangles of runs on a scene.
abstract final class SceneRuns {
  /// The rectangle around the runs of the value [kind] of [node] on [page], in points.
  static Rect? boundsOfValue(
    SceneDocument scene,
    int page,
    String node,
    ValueKindView kind,
  ) => _bounds(scene, page, (target) {
    if (target is! SceneValueTarget || target.node != node) return false;
    return target.value.name == kind.name;
  });

  /// The rectangle around the runs that show a field or a value of any of [nodes] on [page].
  static Rect? boundsOfNodes(
    SceneDocument scene,
    int page,
    Set<String> nodes,
  ) => _bounds(scene, page, (target) {
    final node = switch (target) {
      SceneFieldTarget(:final field) => field.split('.').first,
      SceneValueTarget(:final node) => node,
    };
    return nodes.contains(node);
  });

  /// The rectangle around the runs of the text field [field] on [page], in points.
  static Rect? boundsOfField(SceneDocument scene, int page, String field) =>
      _bounds(
        scene,
        page,
        (target) => target is SceneFieldTarget && target.field == field,
      );

  /// The start and the end part of the dates of [node] on [page], in points; the part of the
  /// dates that is not shown is `null`. The run reads "Mar 2021 – Present": the parts are
  /// either side of the dash. With no dash the whole run is the start unless [endOnly].
  static ({Rect? start, Rect? end})? dateParts(
    SceneDocument scene,
    int page,
    String node, {
    required bool endOnly,
  }) {
    if (page >= scene.pages.length) return null;
    for (final item in scene.pages[page].items) {
      if (item is! SceneText || item.glyphs.isEmpty) continue;
      final target = item.source?.target;
      if (target is! SceneValueTarget ||
          target.node != node ||
          target.value != SceneValueKind.dates) {
        continue;
      }
      Rect part(double left, double right) => Rect.fromLTRB(
        left,
        item.origin.dy - item.ascent,
        right,
        item.origin.dy + item.descent,
      );
      final last = item.glyphs.last;
      final left = item.glyphs.first.x;
      final right = last.x + last.advance;
      final at = item.text.contains('–')
          ? item.text.indexOf('–')
          : item.text.indexOf(' - ') + 1;
      if (at <= 0 && !item.text.contains('–')) {
        return endOnly
            ? (start: null, end: part(left, right))
            : (start: part(left, right), end: null);
      }
      final dashByte = Utf8Offsets.fromUnit(item.text, at);
      final glyph = item.glyphs.firstWhere(
        (g) => g.cluster.start >= dashByte,
        orElse: () => last,
      );
      final dashEnd = glyph.x + glyph.advance;
      return (
        start: part(left, math.max(left, glyph.x - _dateGap)),
        end: part(math.min(right, dashEnd + _dateGap), right),
      );
    }
    return null;
  }

  static const double _dateGap = 3;

  static Rect? _bounds(
    SceneDocument scene,
    int page,
    bool Function(SceneSourceTarget target) wanted,
  ) {
    if (page >= scene.pages.length) return null;
    Rect? found;
    for (final item in scene.pages[page].items) {
      if (item is! SceneText) continue;
      final target = item.source?.target;
      if (target == null || !wanted(target)) continue;
      final left = item.glyphs.isEmpty ? item.origin.dx : item.glyphs.first.x;
      final right = item.glyphs.isEmpty
          ? item.origin.dx
          : item.glyphs.last.x + item.glyphs.last.advance;
      final rect = Rect.fromLTRB(
        left,
        item.origin.dy - item.ascent,
        right,
        item.origin.dy + item.descent,
      );
      found = found == null ? rect : found.expandToInclude(rect);
    }
    return found;
  }
}
