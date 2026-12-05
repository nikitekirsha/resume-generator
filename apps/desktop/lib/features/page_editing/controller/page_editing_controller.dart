import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart' show RgKeyActivator;

import '../../page_controls/controller/page_controls_controller.dart';
import '../model/page_editing_command.dart';
import '../model/page_editing_state.dart';
import '../model/reading_order.dart';
import '../model/text_navigation.dart';
import 'clipboard_access.dart';
import 'field_text_sender.dart';
import 'page_text_geometry.dart';
import 'page_text_input.dart';

/// Editing text in place on the page.
final pageEditingProvider =
    NotifierProvider<PageEditingController, PageEditingState>(
      PageEditingController.new,
    );

/// The page editor: which field is being edited, its text as the user sees it, and the caret
/// and selection on the pages.
///
/// The loop of a keystroke: the platform (or a key handled here) changes a local
/// [TextEditingValue] at once; the latest text is sent to the core as a set-text intent, one
/// at a time, so keystrokes typed while the core lays out the page are sent together with the
/// next call and none is lost; when the page for a text arrives, the caret, the selection and
/// the block outline are read from the core for that text and drawn. Structural keys (Return,
/// Backspace on an empty bullet, ⌥↑/⌥↓, pasting lines, Tab) wait for the text sent so far,
/// then ask the core for an intent of their own.
///
/// Everything that changes the field goes through one queue, so events are applied in the
/// order they arrived even when one of them waits for the core.
class PageEditingController extends Notifier<PageEditingState>
    implements PageTextInputHost {
  /// The focus the page editor takes while a field is edited; key events reach it from here. A
  /// new node is made each time the provider builds, because the old one goes with it.
  late FocusNode focusNode;

  late final PageTextInput _input = PageTextInput(this);
  TextInputConnection? _connection;

  Future<void> _queue = Future<void>.value();

  late final FieldTextSender _sender = FieldTextSender(_sendText);

  /// The text the core holds for the active field, as far as this editor knows.
  String _coreText = '';

  /// The x the caret keeps while moving up and down through lines of different lengths.
  double? _goalX;

  /// While the pointer drags a selection: the end that stays.
  int? _dragAnchor;

  @override
  PageEditingState build() {
    final node = focusNode = FocusNode(debugLabel: 'Page editing')
      ..addListener(_focusChanged);
    ref.onDispose(() {
      _connection?.close();
      node.dispose();
    });
    ref.listen(
      editorControllerProvider.select((editor) => editor.value?.scene),
      (_, _) => unawaited(_enqueue(_sceneChanged)),
    );
    return const PageEditingState();
  }

  CoreSession? get _session =>
      ref.read(editorControllerProvider).value?.session;

  PageTextGeometry? get _geometry {
    final session = _session;
    return session == null ? null : PageTextGeometry(session);
  }

  EditorController get _editor => ref.read(editorControllerProvider.notifier);

  SceneDocument? get _scene => ref.read(editorControllerProvider).value?.scene;

  /// Runs [action] after everything queued before it. A failure is reported, and the queue
  /// goes on.
  Future<void> _enqueue(Future<void> Function() action) {
    final run = _queue.then((_) => action());
    _queue = run.then(
      (_) {},
      onError: (Object error, StackTrace stack) {
        FlutterError.reportError(
          FlutterErrorDetails(
            exception: error,
            stack: stack,
            library: 'page editing',
          ),
        );
      },
    );
    return run;
  }

  // ---------------------------------------------------------------------------------------
  // Pointer

  /// Whether there is editable text under [point] (points from the top-left of page [page]):
  /// the pointer is a text cursor there.
  bool isTextAt(int page, Offset point) {
    final hit = _session?.hitTest(page, point.dx, point.dy);
    return hit != null && hit.target.value == null;
  }

  /// A press at [point] of page [page]. One click puts the caret there, two select a word,
  /// three the field; with [extend] the selection grows from where it was. A click on something
  /// that is not text ends editing; a click on a value (dates, phone, email, link) or on a
  /// skill, keyword or list item opens its picker.
  Future<void> pointerDown(
    int page,
    Offset point, {
    int clicks = 1,
    bool extend = false,
  }) => _enqueue(() async {
    final session = _session;
    if (session == null) return;
    final hit = session.hitTest(page, point.dx, point.dy);
    if (hit == null) {
      ref.read(pageControlsProvider.notifier).closePicker();
      await _stop();
      return;
    }
    final scene = _scene;
    final controls = ref.read(pageControlsProvider.notifier);
    if (hit.target.value case final value?) {
      await _stop();
      if (scene != null) {
        controls.openValue(page, hit.target.reference, value, scene, point);
      }
      return;
    }
    final field = hit.target.reference;
    if (scene != null &&
        _isTag(field) &&
        controls.openTagsFor(field, page, scene)) {
      await _stop();
      return;
    }
    controls.closePicker();
    if (state.active?.field != field) {
      await flush();
      await _activate(
        field,
        selection: (text) => _clickSelection(text, hit.offset, clicks),
      );
      final text = state.value.text;
      _dragAnchor = state.value.selection.baseOffset.clamp(0, text.length);
      return;
    }
    final text = state.value.text;
    final unit = Utf8Offsets.toUnit(text, hit.offset);
    final selection = extend
        ? TextSelection(
            baseOffset: state.value.selection.baseOffset,
            extentOffset: unit,
          )
        : _clickSelection(text, hit.offset, clicks);
    _dragAnchor = extend ? state.value.selection.baseOffset : unit;
    _select(selection);
  });

  static bool _isTag(String field) =>
      field.endsWith('.skill') ||
      field.endsWith('.keyword') ||
      field.endsWith('.item');

  /// The pointer moved to [point] on page [page] with the button down: the selection runs
  /// from where it started to the nearest text position.
  Future<void> pointerMove(int page, Offset point) => _enqueue(() async {
    final anchor = _dragAnchor;
    final field = state.active?.field;
    if (anchor == null || field == null) return;
    final unit = _unitNear(field, page, point);
    if (unit == null) return;
    _select(TextSelection(baseOffset: anchor, extentOffset: unit));
  });

  /// The button was released.
  void pointerUp() => _dragAnchor = null;

  TextSelection _clickSelection(String text, int byteOffset, int clicks) {
    final unit = Utf8Offsets.toUnit(text, byteOffset);
    return switch (clicks) {
      >= 3 => TextSelection(baseOffset: 0, extentOffset: text.length),
      2 => () {
        final word = TextNavigation.wordAt(text, unit);
        return TextSelection(baseOffset: word.start, extentOffset: word.end);
      }(),
      _ => TextSelection.collapsed(offset: unit),
    };
  }

  /// The index in the text of [field] nearest to [point] on [page].
  int? _unitNear(String field, int page, Offset point) => _geometry?.unitNear(
    field: field,
    text: state.value.text,
    page: page,
    point: point,
  );

  // ---------------------------------------------------------------------------------------
  // Keyboard

  /// Handles a key while a field is edited: movement, deletion, Return, Tab, Esc, the
  /// clipboard, undo and redo and the bullet keys. Printable characters and what an input
  /// method composes reach the field through the text input connection instead.
  KeyEventResult handleKey(KeyEvent event) {
    if (!state.editing || event is KeyUpEvent) return KeyEventResult.ignored;
    final value = state.value;
    if (value.composing.isValid && !value.composing.isCollapsed) {
      return KeyEventResult.ignored;
    }
    final keyboard = HardwareKeyboard.instance;
    final apple =
        defaultTargetPlatform == TargetPlatform.macOS ||
        defaultTargetPlatform == TargetPlatform.iOS;
    if (apple ? keyboard.isControlPressed : keyboard.isMetaPressed) {
      return KeyEventResult.ignored;
    }
    final found = PageEditingKeymap.lookup(
      RgKeyActivator.keyOf(event),
      primary: apple ? keyboard.isMetaPressed : keyboard.isControlPressed,
      option: keyboard.isAltPressed,
      shift: keyboard.isShiftPressed,
      apple: apple,
    );
    if (found == null) return KeyEventResult.ignored;
    unawaited(_enqueue(() => _run(found.command, extend: found.extend)));
    return KeyEventResult.handled;
  }

  Future<void> _run(PageEditingCommand command, {required bool extend}) async {
    final active = state.active;
    if (active == null) return;
    switch (command) {
      case PageEditingCommand.stopEditing:
        await _stop();
      case PageEditingCommand.enter:
        await _enter(shift: extend);
      case PageEditingCommand.nextField:
        await _neighbourField(previous: false);
      case PageEditingCommand.previousField:
        await _neighbourField(previous: true);
      case PageEditingCommand.deleteBackward:
        await _deleteBackward();
      case PageEditingCommand.deleteForward:
        _delete(
          (text, at) => TextNavigation.nextCharacter(text, at),
          forward: true,
        );
      case PageEditingCommand.deleteWordBackward:
        _delete((text, at) => TextNavigation.previousWordStart(text, at));
      case PageEditingCommand.deleteWordForward:
        _delete(
          (text, at) => TextNavigation.nextWordEnd(text, at),
          forward: true,
        );
      case PageEditingCommand.deleteToLineStart:
        _delete((text, at) => _lineEdge(at, end: false) ?? 0);
      case PageEditingCommand.moveLeft:
        _moveHorizontally(forward: false, extend: extend);
      case PageEditingCommand.moveRight:
        _moveHorizontally(forward: true, extend: extend);
      case PageEditingCommand.moveWordLeft:
        _moveBy(TextNavigation.previousWordStart, extend: extend);
      case PageEditingCommand.moveWordRight:
        _moveBy(TextNavigation.nextWordEnd, extend: extend);
      case PageEditingCommand.moveLineStart:
        _moveBy((text, at) => _lineEdge(at, end: false) ?? 0, extend: extend);
      case PageEditingCommand.moveLineEnd:
        _moveBy(
          (text, at) => _lineEdge(at, end: true) ?? text.length,
          extend: extend,
        );
      case PageEditingCommand.moveUp:
        _moveVertically(down: false, extend: extend);
      case PageEditingCommand.moveDown:
        _moveVertically(down: true, extend: extend);
      case PageEditingCommand.moveToStart:
        _moveBy((text, at) => 0, extend: extend);
      case PageEditingCommand.moveToEnd:
        _moveBy((text, at) => text.length, extend: extend);
      case PageEditingCommand.moveBulletUp:
        await _moveBullet(down: false);
      case PageEditingCommand.moveBulletDown:
        await _moveBullet(down: true);
      case PageEditingCommand.selectAll:
        _select(
          TextSelection(baseOffset: 0, extentOffset: state.value.text.length),
        );
      case PageEditingCommand.copy:
        await _copy();
      case PageEditingCommand.cut:
        await _copy();
        _replaceSelection('');
      case PageEditingCommand.paste:
        await _paste();
      case PageEditingCommand.toggleOwnText:
        await (active.own ? _backToShared() : _makeOwn());
      case PageEditingCommand.undo:
        await _history(redo: false);
      case PageEditingCommand.redo:
        await _history(redo: true);
    }
  }

  // ---------------------------------------------------------------------------------------
  // The platform's text input

  @override
  TextEditingValue get editingValue => state.value;

  @override
  void inputChanged(List<TextEditingDelta> deltas) {
    unawaited(
      _enqueue(() async {
        var value = state.value;
        for (final delta in deltas) {
          value = delta.apply(value);
        }
        _applyPlatformValue(value);
      }),
    );
  }

  @override
  void inputReplaced(TextEditingValue value) {
    unawaited(_enqueue(() async => _applyPlatformValue(value)));
  }

  void _applyPlatformValue(TextEditingValue value) {
    if (!state.editing) return;
    var accepted = value;
    if (state.active?.multiline == false && value.text.contains(_lineBreak)) {
      // Same length, so the selection stays where the platform put it.
      accepted = value.copyWith(text: value.text.replaceAll(_lineBreak, ' '));
    }
    _setValue(accepted, toPlatform: false);
  }

  static final RegExp _lineBreak = RegExp('[\r\n]');

  @override
  void inputAction(TextInputAction action) {
    if (action == TextInputAction.newline || action == TextInputAction.done) {
      unawaited(_enqueue(() => _enter(shift: false)));
    }
  }

  @override
  void inputClosed() {
    _connection = null;
  }

  /// Tells the input method where the caret is on screen, so it can place its candidate window.
  void reportCaretOnScreen(Rect caret) {
    _connection?.setCaretRect(caret);
    _connection?.setComposingRect(caret);
  }

  // ---------------------------------------------------------------------------------------
  // Starting and stopping

  /// Starts editing [field] with the caret where [selection] puts it in the field's text; when
  /// the field is not shown, nothing happens.
  Future<void> startEditing(
    String field, {
    TextSelection Function(String text)? selection,
  }) => _enqueue(() async {
    if (state.active?.field != field) await flush();
    await _activate(field, selection: selection);
  });

  /// Stops editing; the text typed so far is in the core by the time this completes.
  Future<void> stopEditing() => _enqueue(_stop);

  /// Completes when every event so far has been applied, the core holds the latest text and
  /// no other call to the core (an undo from a window shortcut, say) is still running.
  Future<void> idle() async {
    Future<void> last;
    do {
      last = _queue;
      await last;
      await flush();
      await _editor.idle();
    } while (!identical(last, _queue));
  }

  Future<void> _activate(
    String field, {
    TextSelection Function(String text)? selection,
  }) async {
    final session = _session;
    if (session == null) return;
    final view = session.editableField(field);
    if (view == null) return;
    final leavingEmpty = state.editing && state.value.text.isEmpty;
    session.setEditingField(field);
    if (view.text.isEmpty || leavingEmpty) await _editor.reloadPage();
    _coreText = view.text;
    _goalX = null;
    _dragAnchor = null;
    final value = TextEditingValue(
      text: view.text,
      selection:
          selection?.call(view.text) ??
          const TextSelection.collapsed(offset: 0),
    );
    state = PageEditingState(active: ActiveField.of(view), value: value);
    _attach(value);
    _refreshRects();
    focusNode.requestFocus();
  }

  void _attach(TextEditingValue value) {
    var connection = _connection;
    if (connection == null || !connection.attached) {
      connection = TextInput.attach(
        _input,
        TextInputConfiguration(
          // The engine routes text input to a view; Windows refuses a client without one.
          viewId:
              WidgetsBinding.instance.platformDispatcher.implicitView?.viewId,
          inputType: TextInputType.multiline,
          inputAction: TextInputAction.newline,
          enableDeltaModel: true,
          autocorrect: false,
        ),
      );
      _connection = connection;
    }
    connection
      ..show()
      ..setEditingState(value);
  }

  Future<void> _stop() async {
    if (!state.editing) return;
    await flush();
    final wasEmpty = state.value.text.isEmpty;
    _connection?.close();
    _connection = null;
    _dragAnchor = null;
    _sender.discard();
    _session?.setEditingField(null);
    state = const PageEditingState();
    if (wasEmpty) await _editor.reloadPage();
  }

  void _focusChanged() {
    if (!focusNode.hasFocus && state.editing) unawaited(_enqueue(_stop));
  }

  // ---------------------------------------------------------------------------------------
  // The text

  void _setValue(TextEditingValue value, {bool toPlatform = true}) {
    final old = state.value;
    final textChanged = value.text != old.text;
    state = state.copyWith(value: value, clearFailure: textChanged);
    if (toPlatform) _connection?.setEditingState(value);
    if (textChanged) {
      _goalX = null;
      _sender.submit(value.text);
    } else if (value.selection != old.selection) {
      _refreshRects();
    }
    if (value.composing != old.composing) _refreshRects();
  }

  void _select(TextSelection selection, {bool keepGoal = false}) {
    if (!keepGoal) _goalX = null;
    _setValue(
      state.value.copyWith(selection: selection, composing: TextRange.empty),
    );
  }

  void _replace(int start, int end, String text) {
    final value = state.value;
    final replaced = value.text.replaceRange(start, end, text);
    _setValue(
      TextEditingValue(
        text: replaced,
        selection: TextSelection.collapsed(offset: start + text.length),
      ),
    );
  }

  void _replaceSelection(String text) {
    final selection = state.value.selection;
    _replace(selection.start, selection.end, text);
  }

  void _delete(
    int Function(String text, int at) target, {
    bool forward = false,
  }) {
    final value = state.value;
    final selection = value.selection;
    if (!selection.isCollapsed) {
      _replaceSelection('');
      return;
    }
    final at = selection.extentOffset;
    final other = target(value.text, at);
    if (other == at) return;
    _replace(math.min(at, other), math.max(at, other), '');
    if (forward) return;
  }

  Future<void> _deleteBackward() async {
    final active = state.active;
    final value = state.value;
    final selection = value.selection;
    if (selection.isCollapsed && selection.extentOffset == 0) {
      if (active != null && active.isBullet && value.text.isEmpty) {
        await _removeEmptyBullet(active);
      }
      return;
    }
    _delete((text, at) => TextNavigation.previousCharacter(text, at));
  }

  // ---------------------------------------------------------------------------------------
  // Movement

  void _moveHorizontally({required bool forward, required bool extend}) {
    final selection = state.value.selection;
    if (!extend && !selection.isCollapsed) {
      _select(
        TextSelection.collapsed(
          offset: forward ? selection.end : selection.start,
        ),
      );
      return;
    }
    _moveBy(
      forward ? TextNavigation.nextCharacter : TextNavigation.previousCharacter,
      extend: extend,
    );
  }

  void _moveBy(
    int Function(String text, int at) target, {
    required bool extend,
  }) {
    final value = state.value;
    final to = target(value.text, value.selection.extentOffset);
    _select(
      extend
          ? TextSelection(
              baseOffset: value.selection.baseOffset,
              extentOffset: to,
            )
          : TextSelection.collapsed(offset: to),
    );
  }

  void _moveVertically({required bool down, required bool extend}) {
    final geometry = _geometry;
    final active = state.active;
    if (geometry == null || active == null) return;
    final value = state.value;
    final target = geometry.vertical(
      field: active.field,
      text: value.text,
      extent: value.selection.extentOffset,
      down: down,
      goal: _goalX,
    );
    _select(
      extend
          ? TextSelection(
              baseOffset: value.selection.baseOffset,
              extentOffset: target.unit,
            )
          : TextSelection.collapsed(offset: target.unit),
      keepGoal: true,
    );
    _goalX = target.goal;
  }

  /// The start or the end of the line that holds index [at] of the active field.
  int? _lineEdge(int at, {required bool end}) {
    final active = state.active;
    if (active == null) return null;
    return _geometry?.lineEdge(
      field: active.field,
      text: state.value.text,
      at: at,
      end: end,
    );
  }

  // ---------------------------------------------------------------------------------------
  // Structure

  Future<void> _enter({required bool shift}) async {
    final active = state.active;
    final session = _session;
    if (active == null || session == null) return;
    final value = state.value;
    final selection = value.selection;
    if (!active.isBullet) {
      if (active.multiline && shift) {
        _replaceSelection('\n');
      } else if (active.field.endsWith('.group_label')) {
        await _openGroupTags(active);
      } else {
        await _stop();
      }
      return;
    }
    final bullet = active.bulletId!;
    final text = value.text;
    final before = text.substring(0, selection.start);
    final after = text.substring(selection.end);
    await flush();
    if (selection.isCollapsed && selection.start == 0 && text.isNotEmpty) {
      final change = await _editor.edit(
        (session) =>
            session.insertBullet(bullet, BulletPlacementView.before, ''),
        focusAfter: (_) => active.field,
      );
      if (change != null) await _syncWithCore(keepSelection: true);
      return;
    }
    final change = await _editor.edit(
      (session) =>
          after.isEmpty &&
              selection.isCollapsed &&
              selection.start == text.length
          ? session.insertBullet(bullet, BulletPlacementView.after, '')
          : session.splitBullet(
              bullet,
              before: before,
              after: after,
              own: active.own,
            ),
      focusAfter: (change) => change.created.isEmpty
          ? active.field
          : ActiveField.bulletField(change.created.first),
    );
    final created = change?.created.firstOrNull;
    if (created == null) {
      await _syncWithCore(keepSelection: true);
      return;
    }
    await _activate(
      ActiveField.bulletField(created),
      selection: (_) => const TextSelection.collapsed(offset: 0),
    );
  }

  /// Return in the label of a skill group goes on to the group's tags.
  Future<void> _openGroupTags(ActiveField active) async {
    final scene = _scene;
    final page = _geometry?.pageOf(active.field);
    await _stop();
    if (scene == null || page == null) return;
    ref
        .read(pageControlsProvider.notifier)
        .openTagsFor(active.field, page, scene);
  }

  Future<void> _removeEmptyBullet(ActiveField active) async {
    final bullet = active.bulletId;
    if (bullet == null) return;
    final previous = active.previousBullet;
    final next = active.nextBullet;
    final focus = previous ?? next;
    await flush();
    final change = await _editor.edit(
      (session) => session.removeNode(bullet),
      focusAfter: (_) => focus == null ? null : ActiveField.bulletField(focus),
    );
    if (change == null) return;
    if (focus == null) {
      _session?.setEditingField(null);
      _connection?.close();
      _connection = null;
      state = const PageEditingState();
      return;
    }
    await _activate(
      ActiveField.bulletField(focus),
      selection: previous != null
          ? (text) => TextSelection.collapsed(offset: text.length)
          : (_) => const TextSelection.collapsed(offset: 0),
    );
  }

  Future<void> _moveBullet({required bool down}) async {
    final active = state.active;
    final bullet = active?.bulletId;
    if (active == null || bullet == null) return;
    await flush();
    await _editor.edit(
      (session) => down ? session.moveDown(bullet) : session.moveUp(bullet),
      focusAfter: (_) => active.field,
    );
    await _syncWithCore(keepSelection: true);
  }

  Future<void> _neighbourField({required bool previous}) async {
    final active = state.active;
    final session = _session;
    if (active == null || session == null) return;
    await flush();
    final order = session.fieldOrder();
    final field = previous
        ? ReadingOrder.before(order, active.field)
        : ReadingOrder.after(order, active.field);
    if (field == null) return;
    await _activate(field);
  }

  /// Makes the text of the active field the open version's own: other versions keep the
  /// shared text.
  Future<void> makeOwn() => _enqueue(_makeOwn);

  /// Gives the active field back to the shared text of every version.
  Future<void> backToShared() => _enqueue(_backToShared);

  Future<void> _makeOwn() async {
    final active = state.active;
    final text = state.value.text;
    if (active == null || active.own || text.isEmpty) return;
    await flush();
    await _editor.edit(
      (session) => session.setText(active.field, text, own: true),
    );
    await _syncWithCore(keepSelection: true);
  }

  Future<void> _backToShared() async {
    final active = state.active;
    if (active == null || !active.own) return;
    await flush();
    await _editor.edit(
      (session) => session.setText(active.field, '', own: true),
    );
    await _syncWithCore(keepSelection: true);
  }

  Future<void> _history({required bool redo}) async {
    await flush();
    await (redo ? _editor.redo() : _editor.undo());
    await _syncWithCore(keepSelection: true);
  }

  // ---------------------------------------------------------------------------------------
  // The clipboard

  Future<void> _copy() async {
    final value = state.value;
    final selection = value.selection;
    if (selection.isCollapsed) return;
    await ref
        .read(clipboardProvider)
        .writeText(value.text.substring(selection.start, selection.end));
  }

  Future<void> _paste() async {
    final pasted = await ref.read(clipboardProvider).readText();
    final active = state.active;
    if (pasted == null || pasted.isEmpty || active == null) return;
    final lines = pasted
        .replaceAll('\r\n', '\n')
        .replaceAll('\r', '\n')
        .split('\n')
        .where((line) => line.trim().isNotEmpty)
        .toList();
    if (active.isBullet && lines.length > 1) {
      await _pasteLines(active, pasted);
      return;
    }
    _replaceSelection(
      active.multiline ? pasted : pasted.replaceAll(_lineBreak, ' '),
    );
  }

  Future<void> _pasteLines(ActiveField active, String pasted) async {
    final bullet = active.bulletId;
    if (bullet == null) return;
    final value = state.value;
    final before = value.text.substring(0, value.selection.start);
    final after = value.text.substring(value.selection.end);
    await flush();
    final change = await _editor.edit(
      (session) => session.pasteIntoBullet(
        bullet,
        before: before,
        pasted: pasted,
        after: after,
        own: active.own,
      ),
      focusAfter: (change) => ActiveField.bulletField(
        change.created.isEmpty ? bullet : change.created.last,
      ),
    );
    final last = change?.created.lastOrNull;
    if (last == null) {
      await _syncWithCore(keepSelection: false);
      return;
    }
    await _activate(
      ActiveField.bulletField(last),
      selection: (text) =>
          TextSelection.collapsed(offset: text.length - after.length),
    );
  }

  // ---------------------------------------------------------------------------------------
  // Sending text to the core

  Future<void> _sendText(String text) async {
    final active = state.active;
    if (active == null) return;
    try {
      await _editor.edit(
        (session) => session.setText(active.field, text, own: active.own),
        viewsLater: true,
      );
      _coreText = text;
      if (state.active?.field == active.field) _refreshRects();
    } on BridgeError catch (error) {
      _sender.discard();
      state = state.copyWith(failure: error.message);
      await _syncWithCore(keepSelection: true, force: true);
    }
  }

  /// Completes when the core holds the latest text typed.
  Future<void> flush() => _sender.flush();

  // ---------------------------------------------------------------------------------------
  // Following the core

  Future<void> _sceneChanged() async {
    if (!state.editing) return;
    if (!_sender.busy) {
      await _syncWithCore(keepSelection: true);
    }
    _refreshRects();
  }

  /// Takes the text the core holds for the active field when it differs from the local one
  /// (after undo, redo or a change from elsewhere), and refreshes what the core tells about it
  /// (the bullets around it). When the page does not show the field any more, editing goes to
  /// the bullet above it, or stops.
  Future<void> _syncWithCore({
    required bool keepSelection,
    bool force = false,
  }) async {
    final active = state.active;
    final session = _session;
    if (active == null || session == null) return;
    if (!force && _sender.busy) return;
    final view = session.editableField(active.field);
    if (view == null) {
      final previous = active.previousBullet;
      if (previous == null) {
        await _stop();
      } else {
        await _activate(
          ActiveField.bulletField(previous),
          selection: (text) => TextSelection.collapsed(offset: text.length),
        );
      }
      return;
    }
    final value = state.value;
    var next = value;
    if (view.text != value.text) {
      final offset = value.selection.extentOffset.clamp(0, view.text.length);
      next = TextEditingValue(
        text: view.text,
        selection: keepSelection
            ? TextSelection.collapsed(offset: offset)
            : TextSelection.collapsed(offset: view.text.length),
      );
      _connection?.setEditingState(next);
    }
    _coreText = view.text;
    state = state.copyWith(active: ActiveField.of(view), value: next);
    _refreshRects();
  }

  // ---------------------------------------------------------------------------------------
  // What to draw

  /// Reads the caret, the selection, the composing range and the block outline from the core.
  /// They are read only for the text the core has laid out; while newer text is on its way the
  /// last ones stay.
  void _refreshRects() {
    final active = state.active;
    final geometry = _geometry;
    if (active == null || geometry == null) return;
    final value = state.value;
    if (_coreText != value.text) return;
    final rects = geometry.rects(
      active.field,
      value,
      wide: active.isBullet || active.multiline,
    );
    state = state.copyWith(
      caret: rects.caret,
      clearCaret: rects.caret == null,
      selection: rects.selection,
      composing: rects.composing,
      blocks: rects.blocks,
    );
  }
}
