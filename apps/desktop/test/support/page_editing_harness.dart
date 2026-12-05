import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_editing/controller/clipboard_access.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/model/page_editing_state.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:rg_page/rg_page.dart';

import 'fake_document_session.dart';
import 'fake_resume_core.dart';

/// A clipboard in memory.
final class MemoryClipboard implements ClipboardAccess {
  /// The text on the clipboard.
  String? text;

  @override
  Future<String?> readText() async => text;

  @override
  Future<void> writeText(String text) async => this.text = text;
}

/// The page editor on a [FakeDocumentSession], driven the way the keyboard, the platform's text
/// input and the pointer drive it.
final class PageEditingHarness {
  PageEditingHarness._(
    this.tester,
    this.container,
    this.session,
    this.clipboard,
  );

  final WidgetTester tester;
  final ProviderContainer container;
  final FakeDocumentSession session;
  final MemoryClipboard clipboard;

  /// Opens the editor on a fresh fake document; the platform reads as macOS.
  static Future<PageEditingHarness> open(WidgetTester tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.macOS;
    addTearDown(() => debugDefaultTargetPlatformOverride = null);
    final session = FakeDocumentSession();
    final clipboard = MemoryClipboard();
    final container = ProviderContainer(
      overrides: [
        appConfigProvider.overrideWithValue(
          const AppConfig(dataFolder: '/data', manageWindow: false),
        ),
        resumeCoreProvider.overrideWithValue(FakeResumeCore(session: session)),
        startRouteProvider.overrideWithValue(const EditorRoute('resume000001')),
        clipboardProvider.overrideWithValue(clipboard),
      ],
    );
    addTearDown(container.dispose);
    container.listen(editorControllerProvider, (_, _) {});
    container.listen(pageEditingProvider, (_, _) {});
    await container.read(editorControllerProvider.future);
    return PageEditingHarness._(tester, container, session, clipboard);
  }

  PageEditingController get editing =>
      container.read(pageEditingProvider.notifier);

  PageEditingState get state => container.read(pageEditingProvider);

  /// The text and selection of the field being edited.
  TextEditingValue get value => state.value;

  /// The field being edited.
  String? get field => state.active?.field;

  /// Where page points [offset] characters into [field] are: just inside the character.
  Offset pointIn(String field, int offset) {
    final text = session.texts[field]!;
    final caret = session.caretRect(
      TextTargetView(reference: field),
      Utf8Offsets.fromUnit(text, offset),
    )!;
    return Offset(caret.rect.x + 0.1, caret.rect.y + caret.rect.height / 2);
  }

  /// Clicks [clicks] times [offset] characters into [field].
  Future<void> click(String field, int offset, {int clicks = 1}) async {
    for (var count = 1; count <= clicks; count++) {
      await editing.pointerDown(0, pointIn(field, offset), clicks: count);
      editing.pointerUp();
    }
    await editing.idle();
  }

  /// Types [text] as the platform's text input sends it: one insertion at the selection.
  Future<void> type(String text) async {
    final before = value;
    final selection = before.selection;
    final delta = selection.isCollapsed
        ? TextEditingDeltaInsertion(
            oldText: before.text,
            textInserted: text,
            insertionOffset: selection.extentOffset,
            selection: TextSelection.collapsed(
              offset: selection.extentOffset + text.length,
            ),
            composing: TextRange.empty,
          )
        : TextEditingDeltaReplacement(
            oldText: before.text,
            replacementText: text,
            replacedRange: selection,
            selection: TextSelection.collapsed(
              offset: selection.start + text.length,
            ),
            composing: TextRange.empty,
          );
    editing.inputChanged([delta]);
    await editing.idle();
  }

  /// Types the characters of [text] one by one without waiting for the core in between, and
  /// lets the queued input run as far as it can.
  Future<void> typeFast(String text) async {
    var typed = value.text;
    var at = value.selection.extentOffset;
    for (final character in text.characters) {
      editing.inputChanged([
        TextEditingDeltaInsertion(
          oldText: typed,
          textInserted: character,
          insertionOffset: at,
          selection: TextSelection.collapsed(offset: at + character.length),
          composing: TextRange.empty,
        ),
      ]);
      typed = typed.replaceRange(at, at, character);
      at += character.length;
    }
    await tester.pump();
  }

  /// Presses [key] with the modifiers held; fails when the editor does not handle it.
  Future<void> press(
    LogicalKeyboardKey key, {
    bool shift = false,
    bool command = false,
    bool option = false,
    PhysicalKeyboardKey physicalKey = PhysicalKeyboardKey.keyA,
  }) async {
    final modifiers = [
      if (shift) LogicalKeyboardKey.shiftLeft,
      if (command) LogicalKeyboardKey.metaLeft,
      if (option) LogicalKeyboardKey.altLeft,
    ];
    for (final modifier in modifiers) {
      await simulateKeyDownEvent(modifier);
    }
    final result = editing.handleKey(
      KeyDownEvent(
        physicalKey: physicalKey,
        logicalKey: key,
        timeStamp: Duration.zero,
      ),
    );
    await editing.idle();
    for (final modifier in modifiers.reversed) {
      await simulateKeyUpEvent(modifier);
    }
    expect(result, KeyEventResult.handled, reason: '$key is handled');
  }

  /// Puts the caret [offset] characters into the text of the field being edited.
  Future<void> moveCaretTo(int offset) async {
    final field = this.field!;
    await editing.startEditing(
      field,
      selection: (_) => TextSelection.collapsed(offset: offset),
    );
    await editing.idle();
  }
}
