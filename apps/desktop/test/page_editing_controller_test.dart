import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/model/page_picker.dart';
import 'package:resume_generator/features/page_editing/model/reading_order.dart';
import 'package:rg_page/rg_page.dart';

import 'support/key_events.dart';
import 'support/page_editing_harness.dart';

const _first = 'bullet01.bullet';
const _second = 'bullet02.bullet';
const _long = 'bullet03.bullet';
const _title = 'entry01.title';
const _summary = 'summary01.prose';

void main() {
  group('starting and stopping', () {
    testWidgets('a click on text starts editing at the clicked offset', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);

      await editor.click(_first, 6);

      expect(editor.field, _first);
      expect(editor.value.text, 'Built the first');
      expect(editor.value.selection, const TextSelection.collapsed(offset: 6));
      expect(editor.state.caret, isNotNull);
      expect(editor.session.editingCalls.last, _first);
    });

    testWidgets('a click on a date stops editing and opens the date picker', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 3);

      await editor.editing.pointerDown(0, const Offset(403, 46));
      await editor.editing.idle();

      expect(editor.state.editing, isFalse);
      final picker = editor.container.read(pageControlsProvider).picker;
      expect(picker, isA<DatesPicker>());
      expect((picker! as DatesPicker).entry, 'entry01');
      expect(editor.editing.isTextAt(0, const Offset(403, 46)), isFalse);
    });

    testWidgets('a click beside the text stops editing', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 3);

      await editor.editing.pointerDown(0, const Offset(580, 700));
      await editor.editing.idle();

      expect(editor.state.editing, isFalse);
      expect(editor.session.editingCalls.last, isNull);
    });

    testWidgets('Esc stops editing and the typed text is in the core by then', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 15);
      await editor.type('!');

      await editor.press(LogicalKeyboardKey.escape);

      expect(editor.state.editing, isFalse);
      expect(editor.session.texts[_first], 'Built the first!');
    });

    testWidgets('clicking another field moves editing there', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 3);
      await editor.type('X');

      await editor.click(_second, 4);

      expect(editor.field, _second);
      expect(editor.session.texts[_first], 'BuiXlt the first');
      expect(editor.value.selection.extentOffset, 4);
    });
  });

  group('selecting with the pointer', () {
    testWidgets(
      'a double click selects the word and a triple click the field',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);

        await editor.click(_second, 6, clicks: 2);
        expect(
          editor.value.selection,
          const TextSelection(baseOffset: 4, extentOffset: 9),
        );
        expect(editor.state.selection, isNotEmpty);

        await editor.click(_second, 6, clicks: 3);
        expect(
          editor.value.selection,
          const TextSelection(baseOffset: 0, extentOffset: 17),
        );
      },
    );

    testWidgets('dragging selects from where the press began', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.editing.pointerDown(0, editor.pointIn(_second, 4));
      await editor.editing.pointerMove(0, editor.pointIn(_second, 9));
      await editor.editing.pointerMove(0, editor.pointIn(_second, 2));
      editor.editing.pointerUp();
      await editor.editing.idle();

      expect(
        editor.value.selection,
        const TextSelection(baseOffset: 4, extentOffset: 2),
      );
    });

    testWidgets(
      'dragging past the end of the field or above it selects to the end',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.editing.pointerDown(0, editor.pointIn(_second, 4));
        await editor.editing.pointerMove(0, const Offset(590, 300));
        await editor.editing.idle();
        expect(editor.value.selection.extentOffset, 17);

        await editor.editing.pointerMove(0, const Offset(10, 5));
        await editor.editing.idle();
        expect(editor.value.selection.extentOffset, 0);
        editor.editing.pointerUp();
      },
    );

    testWidgets('shift and a click extends the selection', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_second, 2);

      await editor.editing.pointerDown(
        0,
        editor.pointIn(_second, 9),
        extend: true,
      );
      await editor.editing.idle();

      expect(
        editor.value.selection,
        const TextSelection(baseOffset: 2, extentOffset: 9),
      );
    });
  });

  group('typing', () {
    testWidgets('typing is one undo step and the page shows the text', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 15);

      await editor.type(' and');
      await editor.type(' second');

      expect(editor.session.texts[_first], 'Built the first and second');
      expect(editor.session.undoDepth, 1);
      final scene = container(editor).requireValue.scene;
      expect(
        scene.pages.first.items.whereType<SceneText>().map((run) => run.text),
        contains('Built the first and'),
        reason: 'the scene that arrived has the new text, wrapped',
      );
    });

    testWidgets(
      'keystrokes typed while the core is busy are sent together, none is lost',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        final busy = Completer<void>();
        editor.session.busy = busy;

        await editor.typeFast('abc');
        await tester.pump();

        expect(
          editor.value.text,
          'Built the firstabc',
          reason: 'the value is local',
        );
        expect(editor.session.sentTexts, ['Built the firsta']);

        busy.complete();
        await editor.editing.idle();

        expect(editor.session.texts[_first], 'Built the firstabc');
        expect(editor.session.sentTexts, [
          'Built the firsta',
          'Built the firstabc',
        ]);
        expect(editor.session.undoDepth, 1);
        expect(editor.state.caret, isNotNull);
      },
    );

    testWidgets(
      'the caret is not drawn for text the core has not laid out yet',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        final caret = editor.state.caret;
        final busy = Completer<void>();
        editor.session.busy = busy;

        await editor.typeFast('xy');

        expect(editor.state.caret, caret, reason: 'the last known caret stays');
        busy.complete();
        await editor.editing.idle();
        expect(editor.state.caret, isNot(caret));
        expect(editor.state.caret!.rect.left, greaterThan(caret!.rect.left));
      },
    );

    testWidgets('typing replaces the selection', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_second, 6, clicks: 2);

      await editor.type('savings');

      expect(editor.session.texts[_second], 'Cut savings by half');
    });

    testWidgets(
      'a composing input method shows an underline and no caret until it commits',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);

        editor.editing.inputChanged([
          const TextEditingDeltaInsertion(
            oldText: 'Built the first',
            textInserted: 'ni',
            insertionOffset: 15,
            selection: TextSelection.collapsed(offset: 17),
            composing: TextRange(start: 15, end: 17),
          ),
        ]);
        await editor.editing.idle();

        expect(editor.value.composing, const TextRange(start: 15, end: 17));
        expect(editor.state.composing, hasLength(1));
        expect(editor.state.caret, isNull);

        editor.editing.inputChanged([
          const TextEditingDeltaReplacement(
            oldText: 'Built the firstni',
            replacementText: 'ni hao',
            replacedRange: TextRange(start: 15, end: 17),
            selection: TextSelection.collapsed(offset: 21),
            composing: TextRange.empty,
          ),
        ]);
        await editor.editing.idle();

        expect(editor.state.composing, isEmpty);
        expect(editor.state.caret, isNotNull);
        expect(editor.session.texts[_first], 'Built the firstni hao');
      },
    );

    testWidgets('keys are left to the input method while it composes', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 15);
      editor.editing.inputChanged([
        const TextEditingDeltaInsertion(
          oldText: 'Built the first',
          textInserted: 'ni',
          insertionOffset: 15,
          selection: TextSelection.collapsed(offset: 17),
          composing: TextRange(start: 15, end: 17),
        ),
      ]);
      await editor.editing.idle();

      final result = editor.editing.handleKey(
        const KeyDownEvent(
          physicalKey: PhysicalKeyboardKey.backspace,
          logicalKey: LogicalKeyboardKey.backspace,
          timeStamp: Duration.zero,
        ),
      );

      expect(result, KeyEventResult.ignored);
    });

    testWidgets(
      'Return in a single-line field ends editing; Shift+Return in prose is a line break',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_title, 3);
        await editor.press(LogicalKeyboardKey.enter, shift: true);
        expect(
          editor.state.editing,
          isFalse,
          reason: 'no line break in a title',
        );

        await editor.click(_summary, 4);
        await editor.press(LogicalKeyboardKey.enter, shift: true);
        expect(editor.value.text, startsWith('Data\n engineer'));
        expect(editor.session.texts[_summary], startsWith('Data\n engineer'));
        await editor.press(LogicalKeyboardKey.enter);
        expect(
          editor.state.editing,
          isFalse,
          reason: 'Return ends editing prose',
        );
      },
    );

    testWidgets('a line break typed into a single-line field becomes a space', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_title, 8);

      await editor.type('\nLead');

      expect(editor.session.texts[_title], 'Engineer Lead');
    });

    testWidgets(
      'a failed edit is shown as state and the text comes back from the core',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        editor.session.failNextSetText = 'The text cannot be stored.';

        await editor.type('!');

        expect(editor.state.failure, 'The text cannot be stored.');
        expect(editor.value.text, 'Built the first');
        await editor.type('?');
        expect(editor.state.failure, isNull);
      },
    );
  });

  group('bullets', () {
    testWidgets(
      'Return at the end makes the next bullet and the caret goes there',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);

        await editor.press(LogicalKeyboardKey.enter);

        expect(editor.session.bulletTexts, [
          'Built the first',
          '',
          'Cut costs by half',
          'Led a team of four people daily',
        ]);
        expect(editor.field, 'bullet04.bullet');
        expect(editor.value.text, isEmpty);
        expect(
          editor.state.caret,
          isNotNull,
          reason: 'the empty bullet keeps a caret',
        );
        expect(editor.state.active!.previousBullet, 'bullet01');
      },
    );

    testWidgets(
      'Return at the start of a bullet with text adds a blank one above',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 0);

        await editor.press(LogicalKeyboardKey.enter);

        expect(editor.session.bulletTexts[1], '');
        expect(editor.session.bulletTexts[2], 'Cut costs by half');
        expect(
          editor.field,
          _second,
          reason: 'the caret stays in the bullet with text',
        );
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 0),
        );
        expect(editor.state.active!.previousBullet, 'bullet04');
      },
    );

    testWidgets('Return in the middle splits the bullet', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_second, 4);

      await editor.press(LogicalKeyboardKey.enter);

      expect(editor.session.bulletTexts.sublist(1, 3), [
        'Cut ',
        'costs by half',
      ]);
      expect(editor.field, 'bullet04.bullet');
      expect(editor.value.selection, const TextSelection.collapsed(offset: 0));
      expect(editor.value.text, 'costs by half');
    });

    testWidgets('⌘Z undoes on a Russian layout, where the key prints я', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 15);
      await editor.press(LogicalKeyboardKey.enter);
      await editor.type('Second');

      await editor.press(
        russianYa,
        command: true,
        physicalKey: PhysicalKeyboardKey.keyZ,
      );
      expect(editor.session.bulletTexts[1], '');
    });

    testWidgets(
      'typing after Return goes into the new bullet and undo takes both steps back',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        await editor.press(LogicalKeyboardKey.enter);

        await editor.type('Second');
        expect(editor.session.bulletTexts[1], 'Second');

        await editor.press(LogicalKeyboardKey.keyZ, command: true);
        expect(editor.session.bulletTexts[1], '');
        expect(editor.value.text, isEmpty);
        expect(editor.field, 'bullet04.bullet');

        await editor.press(LogicalKeyboardKey.keyZ, command: true);
        expect(editor.session.bulletTexts, hasLength(3));
        expect(
          editor.field,
          _first,
          reason: 'the bullet is gone; the one above is edited',
        );
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 15),
        );
      },
    );

    testWidgets(
      'Backspace on an empty bullet removes it and goes to the end of the previous one',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        await editor.press(LogicalKeyboardKey.enter);
        expect(editor.session.bulletTexts, hasLength(4));

        await editor.press(LogicalKeyboardKey.backspace);

        expect(editor.session.bulletTexts, hasLength(3));
        expect(editor.field, _first);
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 15),
        );
      },
    );

    testWidgets('Backspace on the empty first bullet moves to the next one', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 15);
      await editor.press(LogicalKeyboardKey.keyA, command: true);
      await editor.press(LogicalKeyboardKey.backspace);
      expect(editor.value.text, isEmpty);
      expect(editor.state.caret, isNotNull);

      await editor.press(LogicalKeyboardKey.backspace);

      expect(editor.session.bulletTexts.first, 'Cut costs by half');
      expect(editor.field, _second);
      expect(editor.value.selection, const TextSelection.collapsed(offset: 0));
    });

    testWidgets('Backspace at the start of a bullet with text does nothing', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_second, 0);

      await editor.press(LogicalKeyboardKey.backspace);

      expect(editor.session.bulletTexts, hasLength(3));
      expect(editor.value.text, 'Cut costs by half');
    });

    testWidgets('⌥↓ and ⌥↑ move the bullet and editing stays in it', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 5);

      await editor.press(LogicalKeyboardKey.arrowDown, option: true);

      expect(editor.session.bulletIds, ['bullet02', 'bullet01', 'bullet03']);
      expect(editor.field, _first);
      expect(editor.value.selection, const TextSelection.collapsed(offset: 5));
      expect(editor.state.active!.previousBullet, 'bullet02');
      expect(editor.state.caret, isNotNull);

      await editor.press(LogicalKeyboardKey.arrowUp, option: true);
      expect(editor.session.bulletIds, ['bullet01', 'bullet02', 'bullet03']);
    });

    testWidgets('⌥↑ on the first bullet changes nothing', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_first, 5);

      await editor.press(LogicalKeyboardKey.arrowUp, option: true);

      expect(editor.session.bulletIds, ['bullet01', 'bullet02', 'bullet03']);
      expect(editor.session.undoDepth, 0);
    });

    testWidgets(
      'pasting several lines makes a bullet for each and puts the caret after the last',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 4);
        editor.clipboard.text = 'one\r\n• two\n\nthree';

        await editor.press(LogicalKeyboardKey.keyV, command: true);

        expect(editor.session.bulletTexts.sublist(0, 5), [
          'Built the first',
          'Cut one',
          'two',
          'threecosts by half',
          'Led a team of four people daily',
        ]);
        expect(editor.field, 'bullet05.bullet');
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 5),
        );
        expect(editor.session.undoDepth, 1);
      },
    );

    testWidgets(
      'pasting one line goes into the text; in a title the line breaks are spaces',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 4);
        editor.clipboard.text = 'big ';
        await editor.press(LogicalKeyboardKey.keyV, command: true);
        expect(editor.session.texts[_second], 'Cut big costs by half');

        await editor.click(_title, 8);
        editor.clipboard.text = ' Lead\nIII';
        await editor.press(LogicalKeyboardKey.keyV, command: true);
        expect(editor.session.texts[_title], 'Engineer Lead III');
      },
    );

    testWidgets('copy and cut use the clipboard', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_second, 4, clicks: 2);

      await editor.press(LogicalKeyboardKey.keyC, command: true);
      expect(editor.clipboard.text, 'costs');
      expect(editor.session.texts[_second], 'Cut costs by half');

      await editor.press(LogicalKeyboardKey.keyX, command: true);
      expect(editor.session.texts[_second], 'Cut  by half');
    });
  });

  group('moving the caret', () {
    testWidgets(
      'arrows, shift, option and command move and select by character, word and line',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 4);

        await editor.press(LogicalKeyboardKey.arrowRight);
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 5),
        );
        await editor.press(LogicalKeyboardKey.arrowRight, shift: true);
        await editor.press(LogicalKeyboardKey.arrowRight, shift: true);
        expect(
          editor.value.selection,
          const TextSelection(baseOffset: 5, extentOffset: 7),
        );
        expect(editor.state.selection, isNotEmpty);
        await editor.press(LogicalKeyboardKey.arrowLeft);
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 5),
          reason: 'collapses to the start',
        );
        await editor.press(LogicalKeyboardKey.arrowRight, option: true);
        expect(editor.value.selection.extentOffset, 9);
        await editor.press(
          LogicalKeyboardKey.arrowLeft,
          option: true,
          shift: true,
        );
        expect(
          editor.value.selection,
          const TextSelection(baseOffset: 9, extentOffset: 4),
        );
        await editor.press(LogicalKeyboardKey.arrowRight, command: true);
        expect(editor.value.selection.extentOffset, 17);
        await editor.press(LogicalKeyboardKey.arrowLeft, command: true);
        expect(editor.value.selection.extentOffset, 0);
        await editor.press(LogicalKeyboardKey.keyA, command: true);
        expect(
          editor.value.selection,
          const TextSelection(baseOffset: 0, extentOffset: 17),
        );
      },
    );

    testWidgets(
      'up and down find the nearest offset on the neighbouring line and keep their column',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        // 'Led a team of four' / 'people daily': the wrapped third bullet.
        await editor.click(_long, 10);
        expect(editor.value.selection.extentOffset, 10);

        await editor.press(LogicalKeyboardKey.arrowDown);
        expect(
          editor.value.selection.extentOffset,
          29,
          reason: 'column 10 of line two',
        );

        await editor.press(LogicalKeyboardKey.arrowUp);
        expect(editor.value.selection.extentOffset, 10);
      },
    );

    testWidgets(
      'down on the last line goes to the end and up on the first to the start',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_long, 20);

        await editor.press(LogicalKeyboardKey.arrowDown);
        expect(editor.value.selection.extentOffset, editor.value.text.length);

        await editor.press(LogicalKeyboardKey.arrowUp);
        await editor.press(LogicalKeyboardKey.arrowUp);
        expect(editor.value.selection.extentOffset, 0);
      },
    );

    testWidgets('the column is kept across a short line', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      // 'Data engineer with eight' / 'years of pipelines'.
      await editor.click(_summary, 20);
      final column = editor.state.caret!.rect.left;

      await editor.press(LogicalKeyboardKey.arrowDown);
      await editor.press(LogicalKeyboardKey.arrowUp);

      expect(editor.state.caret!.rect.left, column);
      expect(editor.value.selection.extentOffset, 20);
    });

    testWidgets('shift with down extends the selection to the line below', (
      tester,
    ) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_long, 4);

      await editor.press(LogicalKeyboardKey.arrowDown, shift: true);

      expect(editor.value.selection.baseOffset, 4);
      expect(editor.value.selection.extentOffset, greaterThan(18));
      expect(
        editor.state.selection,
        hasLength(2),
        reason: 'one rectangle per line',
      );
    });

    testWidgets(
      'Home and End go to the start and end of the line, not of the field',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_long, 22);

        await editor.press(LogicalKeyboardKey.home);
        expect(editor.value.selection.extentOffset, 19);

        await editor.press(LogicalKeyboardKey.end);
        expect(editor.value.selection.extentOffset, editor.value.text.length);

        await editor.click(_long, 3);
        await editor.press(LogicalKeyboardKey.end);
        expect(editor.value.selection.extentOffset, 18);
        await editor.press(LogicalKeyboardKey.arrowUp, command: true);
        expect(editor.value.selection.extentOffset, 0);
      },
    );

    testWidgets(
      'Tab goes to the next field in reading order and Shift+Tab back',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_title, 3);

        await editor.press(LogicalKeyboardKey.tab);
        expect(editor.field, _first);
        expect(
          editor.value.selection,
          const TextSelection.collapsed(offset: 0),
        );

        await editor.press(LogicalKeyboardKey.tab);
        expect(editor.field, _second);

        await editor.press(LogicalKeyboardKey.tab, shift: true);
        await editor.press(LogicalKeyboardKey.tab, shift: true);
        expect(editor.field, _title);

        await editor.press(LogicalKeyboardKey.tab, shift: true);
        expect(editor.field, _summary);
      },
    );

    testWidgets('Tab at the last field stays where it is', (tester) async {
      final editor = await PageEditingHarness.open(tester);
      await editor.click(_long, 3);

      await editor.press(LogicalKeyboardKey.tab);

      expect(editor.field, _long);
    });

    testWidgets(
      'an emptied field has no line once editing leaves it, but Tab still reaches it',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 0);
        await editor.press(LogicalKeyboardKey.keyA, command: true);
        await editor.press(LogicalKeyboardKey.backspace);
        expect(editor.value.text, isEmpty);

        await editor.press(LogicalKeyboardKey.tab, shift: true);
        expect(editor.field, _first);
        await editor.press(LogicalKeyboardKey.tab);

        expect(editor.field, _second);
        expect(editor.state.caret, isNotNull);
        await editor.press(LogicalKeyboardKey.tab);
        expect(editor.field, _long);
      },
    );
  });

  group('deleting', () {
    testWidgets(
      'Backspace and Delete remove a character, the selection or a word',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 4);

        await editor.press(LogicalKeyboardKey.backspace);
        expect(editor.session.texts[_second], 'Cutcosts by half');
        await editor.press(LogicalKeyboardKey.delete);
        expect(editor.session.texts[_second], 'Cutosts by half');
        await editor.press(LogicalKeyboardKey.backspace, option: true);
        expect(editor.session.texts[_second], 'osts by half');
        await editor.press(LogicalKeyboardKey.delete, option: true);
        expect(editor.session.texts[_second], ' by half');
        await editor.press(LogicalKeyboardKey.backspace, command: true);
        expect(editor.session.texts[_second], ' by half');

        await editor.moveCaretTo(5);
        await editor.press(LogicalKeyboardKey.backspace, command: true);
        expect(editor.session.texts[_second], 'alf');
        expect(editor.session.undoDepth, 1, reason: 'all in one burst');
      },
    );

    testWidgets(
      'emptying a field keeps its line, the caret and Esc takes the line away again',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_second, 0);
        await editor.press(LogicalKeyboardKey.keyA, command: true);

        await editor.press(LogicalKeyboardKey.backspace);

        expect(editor.session.texts[_second], isEmpty);
        expect(editor.state.caret, isNotNull);
        final scene = editor.container
            .read(editorControllerProvider)
            .requireValue
            .scene;
        expect(
          scene.pages.single.items.whereType<SceneText>().where(
            (run) => run.text.isEmpty,
          ),
          isNotEmpty,
          reason: 'an empty run keeps the line',
        );
        expect(editor.session.fieldOrder(), contains(_second));

        await editor.press(LogicalKeyboardKey.escape);
        final after = editor.container
            .read(editorControllerProvider)
            .requireValue
            .scene;
        expect(
          after.pages.single.items.whereType<SceneText>().where(
            (run) => run.text.isEmpty,
          ),
          isEmpty,
        );
        expect(
          editor.session.fieldOrder(),
          contains(_second),
          reason: 'Tab still reaches the empty field',
        );
      },
    );
  });

  group('history', () {
    testWidgets(
      '⌘Z and ⇧⌘Z undo and redo a typing burst and the text follows the core',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        await editor.type(' one');
        await editor.type(' two');

        await editor.press(LogicalKeyboardKey.keyZ, command: true);
        expect(editor.value.text, 'Built the first');
        expect(editor.session.texts[_first], 'Built the first');

        await editor.press(LogicalKeyboardKey.keyZ, command: true, shift: true);
        expect(editor.value.text, 'Built the first one two');
        expect(editor.state.caret, isNotNull);
      },
    );

    testWidgets(
      'an undo from outside, such as the title bar, updates the text being edited',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        await editor.click(_first, 15);
        await editor.type('!');

        await editor.container.read(editorControllerProvider.notifier).undo();
        await editor.editing.idle();

        expect(editor.value.text, 'Built the first');
      },
    );
  });

  group('reading order', () {
    testWidgets(
      'lists each text field once, top to bottom, and leaves values out',
      (tester) async {
        final editor = await PageEditingHarness.open(tester);
        final order = editor.session.fieldOrder();

        expect(order, [
          'header.name',
          _summary,
          _title,
          _first,
          _second,
          _long,
        ]);
        expect(ReadingOrder.after(order, _long), isNull);
        expect(ReadingOrder.before(order, 'header.name'), isNull);
        expect(ReadingOrder.after(order, 'unknown.field'), isNull);
        expect(ReadingOrder.after(order, _title), _first);
      },
    );
  });
}

AsyncValue<EditorState> container(PageEditingHarness editor) =>
    editor.container.read(editorControllerProvider);
