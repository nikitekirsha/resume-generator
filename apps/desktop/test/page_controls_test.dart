import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/model/page_picker.dart';
import 'package:resume_generator/features/page_controls/view/add_section_menu.dart';
import 'package:resume_generator/features/page_controls/view/block_handle.dart';
import 'package:resume_generator/features/page_controls/view/block_toolbar.dart';
import 'package:resume_generator/features/page_controls/view/contact_popover.dart';
import 'package:resume_generator/features/page_controls/view/dates_editor.dart';
import 'package:resume_generator/features/page_controls/view/own_text_chip.dart';
import 'package:resume_generator/features/page_controls/view/own_text_mark.dart';
import 'package:resume_generator/features/page_controls/view/page_tag_chip.dart';
import 'package:resume_generator/features/page_controls/view/tag_editor.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_document_session.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

const _scale = RgPageView.pixelsPerPoint;
const _bullet = 'bullet02';

typedef _Open = (FakeDocumentSession, ProviderContainer);

Future<_Open> _open(WidgetTester tester) async {
  final session = FakeDocumentSession();
  final container = await pumpApp(tester, FakeResumeCore(session: session));
  return (session, container);
}

/// The screen position of [points] of the page.
Offset _screen(WidgetTester tester, Offset points) =>
    tester.getTopLeft(find.byType(PageEditingSurface)) + points * _scale;

Offset _centerOf(FakeDocumentSession session, String node) {
  final block = session.pageBlocks().blocks.firstWhere((b) => b.node == node);
  return Offset(
    block.rect.x + block.rect.width / 2,
    block.rect.y + block.rect.height / 2,
  );
}

TestGesture? _mouse;

/// Moves the one mouse of the test to [screen].
Future<TestGesture> _hover(WidgetTester tester, Offset screen) async {
  var mouse = _mouse;
  if (mouse == null) {
    mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(() {
      mouse?.removePointer();
      _mouse = null;
    });
    _mouse = mouse;
  }
  await mouse.moveTo(screen);
  await tester.pump();
  return mouse;
}

Finder _iconButton(String label) => find.byWidgetPredicate(
  (widget) => widget is RgIconButton && widget.label == label,
);

/// The text field that shows [text].
Finder _inHandle(RgIcons icon) => find.descendant(
  of: find.byType(BlockHandle),
  matching: find.byWidgetPredicate((w) => w is RgIcon && w.icon == icon),
);

Finder _field(String text) => find.byWidgetPredicate(
  (widget) => widget is EditableText && widget.controller.text == text,
);

Finder _tooltip(String message) => find.byWidgetPredicate(
  (widget) => widget is RgTooltip && widget.message == message,
);

PageControlsController _controls(ProviderContainer container) =>
    container.read(pageControlsProvider.notifier);

Future<void> _openPicker(
  WidgetTester tester,
  ProviderContainer container,
  PagePicker picker,
) async {
  _controls(container).open(picker);
  await settle(tester);
}

void main() {
  group('hovering a block', () {
    testWidgets(
      'shows the handle beside a bullet and the toolbar above its entry',
      (tester) async {
        final (session, _) = await _open(tester);
        expect(find.byType(BlockHandle), findsNothing);

        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

        expect(find.byType(BlockHandle), findsOneWidget);
        expect(find.byType(BlockToolbar), findsOneWidget);
        expect(
          tester.widget<BlockToolbar>(find.byType(BlockToolbar)).block.node,
          'entry01',
        );
        final handle = tester.getRect(find.byType(BlockHandle));
        final bullet = session.pageBlocks().blocks.firstWhere(
          (b) => b.node == _bullet,
        );
        expect(
          handle.right,
          lessThan(_screen(tester, Offset(bullet.rect.x, bullet.rect.y)).dx),
        );
        expect(
          handle.top,
          closeTo(_screen(tester, Offset(bullet.rect.x, bullet.rect.y)).dy, 1),
        );
      },
    );

    testWidgets('names every button in a tooltip from the catalog', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

      for (final message in const [
        'Click to add below. Drag to move',
        'Move up',
        'Move down',
        'Hide in "Senior" only',
        'Duplicate this entry',
        'Section settings: how the items show, the label before keywords',
        'Delete this entry',
      ]) {
        expect(_tooltip(message), findsOneWidget, reason: message);
      }
      expect(
        tester.widget<RgTooltip>(_tooltip('Move up')).shortcut,
        const RgKeyCombo.special(RgSpecialKey.arrowUp, option: true),
      );
      expect(
        tester.widget<RgTooltip>(_tooltip('Duplicate this entry')).shortcut,
        const RgKeyCombo('D', command: true),
      );
      expect(
        tester.widget<RgTooltip>(_tooltip('Delete this entry')).shortcut,
        const RgKeyCombo.special(RgSpecialKey.backspace, command: true),
      );
      expect(find.text('Add an entry'), findsOneWidget);
      final order = [
        for (final label in const [
          'Move up',
          'Move down',
          'Hide in "Senior" only',
          'Section settings',
          'Duplicate this entry',
          'Delete this entry',
        ])
          tester.getCenter(_iconButton(label)).dx,
      ];
      expect(order, [...order]..sort(), reason: 'top to bottom');
      await tester.tap(_iconButton('Section settings'));
      await settle(tester);
      expect(
        container.read(pageControlsProvider).picker,
        isA<SectionSettingsPicker>().having(
          (picker) => picker.section,
          'section',
          FakeDocumentSession.entriesSection,
        ),
        reason: 'an entry opens the settings of its section',
      );
    });

    testWidgets('moving off the page takes the controls away', (tester) async {
      final (session, _) = await _open(tester);
      final mouse = await _hover(
        tester,
        _screen(tester, _centerOf(session, _bullet)),
      );
      expect(find.byType(BlockToolbar), findsOneWidget);

      await mouse.moveTo(const Offset(20, 450));
      await tester.pump(PageControlsController.hoverGrace);
      await tester.pump();

      expect(find.byType(BlockHandle), findsNothing);
      expect(find.byType(BlockToolbar), findsNothing);
    });

    testWidgets(
      'the handle stays while the pointer travels from the block to it',
      (tester) async {
        final (session, _) = await _open(tester);
        final mouse = await _hover(
          tester,
          _screen(tester, _centerOf(session, _bullet)),
        );
        final handle = tester.getCenter(find.byType(BlockHandle));

        // Along the line from the bullet to the handle, in steps, with time passing.
        final from = _screen(tester, _centerOf(session, _bullet));
        for (var step = 1; step <= 5; step++) {
          await mouse.moveTo(Offset.lerp(from, handle, step / 5)!);
          await tester.pump(const Duration(milliseconds: 100));
          expect(
            find.byType(BlockHandle),
            findsOneWidget,
            reason: 'step $step',
          );
        }

        await tester.pump(const Duration(seconds: 1));
        expect(
          find.byType(BlockHandle),
          findsOneWidget,
          reason: 'while the pointer rests on the handle',
        );
        expect(find.byType(BlockToolbar), findsOneWidget);
      },
    );

    testWidgets(
      'the toolbar stays on its block while the pointer travels up to it',
      (tester) async {
        final (session, container) = await _open(tester);
        final from = _screen(tester, _centerOf(session, _bullet));
        final mouse = await _hover(tester, from);
        final controller = container.read(pageControlsProvider.notifier);
        final entry = controller.target!.node;
        final toolbar = tester.getCenter(find.byType(BlockToolbar));

        for (var step = 1; step <= 6; step++) {
          await mouse.moveTo(Offset.lerp(from, toolbar, step / 6)!);
          await tester.pump(const Duration(milliseconds: 30));
          expect(controller.target?.node, entry, reason: 'step $step');
        }
        await tester.pump(const Duration(seconds: 1));
        expect(controller.target?.node, entry);
      },
    );

    testWidgets(
      'resting on the block around the hovered one moves the hover to it',
      (tester) async {
        final (session, container) = await _open(tester);
        final mouse = await _hover(
          tester,
          _screen(tester, _centerOf(session, _bullet)),
        );
        final controls = container.read(pageControlsProvider);
        final entry = container.read(pageControlsProvider.notifier).target!;
        // A point of the entry outside its bullets: its title line.
        final title = [
          for (var y = entry.rect.top; y < entry.rect.bottom; y += 0.5)
            Offset(entry.rect.left + 4, y),
        ].firstWhere((point) => controls.blocks.at(0, point) == entry);

        await mouse.moveTo(_screen(tester, title));
        await tester.pump();
        expect(container.read(pageControlsProvider).hovered?.node, _bullet);

        await tester.pump(PageControlsController.hoverGrace);
        await tester.pump();
        expect(container.read(pageControlsProvider).hovered, entry);
      },
    );

    testWidgets(
      'the controls go a moment after the pointer left block and handle',
      (tester) async {
        final (session, _) = await _open(tester);
        final mouse = await _hover(
          tester,
          _screen(tester, _centerOf(session, _bullet)),
        );

        await mouse.moveTo(const Offset(20, 450));
        await tester.pump(
          PageControlsController.hoverGrace - const Duration(milliseconds: 50),
        );
        expect(
          find.byType(BlockHandle),
          findsOneWidget,
          reason: 'grace period',
        );

        await tester.pump(const Duration(milliseconds: 100));
        expect(find.byType(BlockHandle), findsNothing);
      },
    );

    testWidgets(
      'coming back to the block within the grace period keeps the controls',
      (tester) async {
        final (session, _) = await _open(tester);
        final at = _screen(tester, _centerOf(session, _bullet));
        final mouse = await _hover(tester, at);

        await mouse.moveTo(const Offset(20, 450));
        await tester.pump(const Duration(milliseconds: 50));
        await mouse.moveTo(at);
        await tester.pump(const Duration(seconds: 1));

        expect(find.byType(BlockHandle), findsOneWidget);
      },
    );

    testWidgets('a section has settings and a dimmed duplicate', (
      tester,
    ) async {
      final (session, _) = await _open(tester);
      await _hover(
        tester,
        _screen(tester, _centerOf(session, FakeDocumentSession.summarySection)),
      );

      expect(_iconButton('Section settings'), findsOneWidget);
      expect(
        tester
            .widget<RgIconButton>(_iconButton('Duplicate this section'))
            .onPressed,
        isNull,
        reason: 'only entries are copied',
      );
      expect(
        find.text('Add an entry'),
        findsNothing,
        reason: 'a text section holds no entries',
      );
    });
  });

  group('the toolbar', () {
    testWidgets(
      'hiding a block from its toolbar leaves the other blocks their toolbars',
      (tester) async {
        final (session, _) = await _open(tester);
        final mouse = await _hover(
          tester,
          _screen(
            tester,
            _centerOf(session, FakeDocumentSession.summarySection),
          ),
        );
        final hide = _iconButton('Hide in "Senior" only');
        await mouse.moveTo(tester.getCenter(hide));
        await tester.pump();
        await tester.tap(hide);
        await settle(tester);
        expect(find.byType(BlockToolbar), findsNothing);

        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));
        await tester.pump(const Duration(seconds: 1));
        expect(find.byType(BlockToolbar), findsOneWidget);
      },
    );

    testWidgets(
      'moves, hides and adds through intents without moving the caret',
      (tester) async {
        final (session, container) = await _open(tester);
        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

        await tester.tap(_iconButton('Move up'));
        await settle(tester);
        await tester.tap(_iconButton('Move down'));
        await settle(tester);
        await tester.tap(find.text('Add an entry'));
        await settle(tester);
        await tester.tap(_iconButton('Hide in "Senior" only'));
        await settle(tester);

        expect(
          session.calls,
          containsAllInOrder([
            'moveUp entry01',
            'moveDown entry01',
            'addToSection section0002 entry01',
            'setIncluded entry01 false',
          ]),
        );
        expect(
          container.read(pageEditingProvider).editing,
          isFalse,
          reason: 'the press belongs to the button',
        );
      },
    );

    testWidgets(
      'duplicate copies the entry below and starts editing its title',
      (tester) async {
        final (session, container) = await _open(tester);
        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

        await tester.tap(_iconButton('Duplicate this entry'));
        await settle(tester);

        expect(session.calls, contains('Duplicate entry'));
        expect(
          session.texts.keys.where((f) => f.endsWith('.title')),
          hasLength(2),
        );
        expect(
          container.read(pageEditingProvider).active?.field,
          endsWith('.title'),
        );
        expect(
          container.read(pageEditingProvider).active?.field,
          isNot('entry01.title'),
        );
      },
    );

    testWidgets('delete asks first, and undo brings the entry back', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

      await tester.tap(_iconButton('Delete this entry'));
      await settle(tester);
      expect(find.text('Delete this entry?'), findsOneWidget);
      expect(find.textContaining('Engineer'), findsWidgets);
      expect(
        find.textContaining(
          'disappears from every version. You can undo this with ⌘Z.',
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('Cancel'));
      await settle(tester);
      expect(session.texts.keys, contains('entry01.title'));

      await _hover(tester, _screen(tester, _centerOf(session, _bullet)));
      await tester.tap(_iconButton('Delete this entry'));
      await settle(tester);
      await tester.tap(find.text('Delete'));
      await settle(tester);
      expect(session.texts.keys, isNot(contains('entry01.title')));

      await container.read(editorControllerProvider.notifier).undo();
      await settle(tester);
      expect(session.texts.keys, contains('entry01.title'));
    });

    testWidgets(
      '⌘D duplicates and ⌘⌫ asks to delete the entry under the pointer',
      (tester) async {
        final (session, _) = await _open(tester);
        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

        await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyD);
        await settle(tester);
        expect(session.calls, contains('Duplicate entry'));

        await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await settle(tester);

        await _hover(tester, _screen(tester, _centerOf(session, _bullet)));
        await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
        await settle(tester);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
        expect(find.text('Delete this entry?'), findsOneWidget);
      },
    );
  });

  group('the handle', () {
    testWidgets('the plus adds a bullet below and edits it', (tester) async {
      final (session, container) = await _open(tester);
      await _hover(tester, _screen(tester, _centerOf(session, _bullet)));

      await tester.tap(_inHandle(RgIcons.plus));
      await settle(tester);

      expect(session.calls, contains('Add bullet'));
      expect(session.bulletIds, hasLength(4));
      expect(
        container.read(pageEditingProvider).active?.field,
        'bullet04.bullet',
      );
    });

    testWidgets(
      'the plus of a section opens the menu and adds the section below it',
      (tester) async {
        final (session, _) = await _open(tester);
        await _hover(
          tester,
          _screen(
            tester,
            _centerOf(session, FakeDocumentSession.summarySection),
          ),
        );

        await tester.tap(_inHandle(RgIcons.plus));
        await settle(tester);
        expect(find.byType(AddSectionMenu), findsOneWidget);

        await tester.enterText(
          find.descendant(
            of: find.byType(AddSectionMenu),
            matching: find.byType(EditableText),
          ),
          'cert',
        );
        await settle(tester);
        expect(
          find.descendant(
            of: find.byType(AddSectionMenu),
            matching: find.text('Projects'),
          ),
          findsNothing,
          reason: 'the menu is filtered by the search',
        );
        await tester.tap(find.text('Certifications'));
        await settle(tester);

        expect(
          session.calls,
          contains('insertSection certifications summary01'),
        );
        expect(find.byType(AddSectionMenu), findsNothing);
      },
    );

    testWidgets(
      'dragging the grip moves the bullet in front of the one below the drop',
      (tester) async {
        final (session, _) = await _open(tester);
        await _hover(tester, _screen(tester, _centerOf(session, 'bullet01')));
        final grip = tester.getCenter(_inHandle(RgIcons.grip));

        final drag = await tester.startGesture(
          grip,
          kind: PointerDeviceKind.mouse,
        );
        await tester.pump();
        await drag.moveTo(
          _screen(tester, _centerOf(session, 'bullet02') + const Offset(0, 4)),
        );
        await tester.pump();
        expect(
          find.byWidgetPredicate(
            (w) => w is ColoredBox && w.color == RgColors.accentDefault,
          ),
          findsOneWidget,
          reason: 'the drop line',
        );
        await drag.up();
        await settle(tester);

        expect(session.bulletIds, ['bullet02', 'bullet01', 'bullet03']);
      },
    );
  });

  group('dates', () {
    Offset startAt() => const Offset(403, 46);
    Offset endAt() => const Offset(450, 46);

    Finder datesField() => find.descendant(
      of: find.byType(DatesEditor),
      matching: find.byType(EditableText),
    );

    void presentSince2021(FakeDocumentSession session) =>
        session.dates['entry01'] = const EntryDatesView(
          start: PartialDateView(year: 2021, month: 3),
          endKind: DateEndView.present,
        );

    testWidgets('clicking the start opens its text and the month grid', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      presentSince2021(session);

      await tester.tapAt(_screen(tester, startAt()));
      await settle(tester);

      final picker = container.read(pageControlsProvider).picker;
      expect(picker, isA<DatesPicker>());
      expect((picker! as DatesPicker).end, isFalse);
      expect(find.byType(RgDatePicker), findsOneWidget);
      expect(find.text('Start'), findsNothing, reason: 'no Start | End switch');
      expect(datesField(), findsOneWidget);
      expect(_field('Mar 2021'), findsOneWidget);
      expect(
        tester.widget<RgDatePicker>(find.byType(RgDatePicker)).value,
        const RgDateValue(year: 2021, month: 3),
      );
    });

    testWidgets('clicking the end opens the end with Ongoing active', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      presentSince2021(session);

      await tester.tapAt(_screen(tester, endAt()));
      await settle(tester);

      expect(
        (container.read(pageControlsProvider).picker! as DatesPicker).end,
        isTrue,
      );
      expect(_field('Present'), findsOneWidget);
      expect(
        tester.widget<RgDatePicker>(find.byType(RgDatePicker)).value,
        const RgDateValue.ongoing(),
      );
    });

    testWidgets('typing "mar 22" sends it to the core as typed', (
      tester,
    ) async {
      final (session, _) = await _open(tester);
      session.dates['entry01'] = const EntryDatesView(
        endKind: DateEndView.none,
      );
      await tester.tapAt(_screen(tester, startAt()));
      await settle(tester);

      await tester.enterText(datesField(), 'mar 22');
      await settle(tester);

      expect(session.calls, contains('setDate entry01 start mar 22'));
    });

    testWidgets('something that is not a date stays a draft and says why', (
      tester,
    ) async {
      final (session, _) = await _open(tester);
      session.dates['entry01'] = const EntryDatesView(
        endKind: DateEndView.none,
      );
      await tester.tapAt(_screen(tester, startAt()));
      await settle(tester);

      await tester.enterText(datesField(), 'mar 2x');
      await settle(tester);

      expect(find.text('"mar 2x" is not a date'), findsOneWidget);
      expect(
        _field('mar 2x'),
        findsOneWidget,
        reason: 'the draft stays in the field',
      );
    });

    testWidgets('picking a month types it, and Ongoing sets the end to now', (
      tester,
    ) async {
      final (session, _) = await _open(tester);
      presentSince2021(session);
      await tester.tapAt(_screen(tester, startAt()));
      await settle(tester);

      await tester.tap(find.bySemanticsLabel(RegExp('^April ')));
      await settle(tester);
      expect(
        session.calls.where((c) => c.startsWith('setDate entry01 start Apr ')),
        hasLength(1),
      );

      await tester.tapAt(_screen(tester, const Offset(300, 400)));
      await settle(tester);
      expect(find.byType(DatesEditor), findsNothing);
      session.dates['entry01'] = const EntryDatesView(
        endKind: DateEndView.date,
        end: PartialDateView(year: 2022),
      );
      await tester.tapAt(_screen(tester, endAt()));
      await settle(tester);
      await tester.tap(find.text('Ongoing'));
      await settle(tester);
      expect(session.calls, contains('setDate entry01 end now'));
    });

    testWidgets('the dates have a tooltip that mentions typing', (
      tester,
    ) async {
      final (session, _) = await _open(tester);
      session.dates['entry01'] = const EntryDatesView(
        endKind: DateEndView.none,
      );

      final mouse = await _hover(tester, _screen(tester, startAt()));
      await tester.pump(
        RgTooltip.showDelay + const Duration(milliseconds: 100),
      );

      expect(
        find.text(
          'Click to choose dates. Typing "3/21" or "Mar 2021" works too',
        ),
        findsOneWidget,
      );
      await mouse.moveTo(Offset.zero);
    });
  });

  group('tags', () {
    Future<_Open> openTags(WidgetTester tester) async {
      final (session, container) = await _open(tester);
      session.tagLines['group01'] = const TagLineView(
        owner: 'group01',
        kind: TagKindView.skills,
        label: 'Data',
        tags: [
          TagView(id: 'tag1', text: 'Spark'),
          TagView(id: 'tag2', text: 'Flink'),
        ],
      );
      await _openPicker(
        tester,
        container,
        const TagsPicker(
          node: 'tag1',
          page: 0,
          anchor: Rect.fromLTWH(50, 300, 400, 12),
        ),
      );
      return (session, container);
    }

    testWidgets('a skill line turns into tags with an input', (tester) async {
      await openTags(tester);

      expect(find.byType(TagEditor), findsOneWidget);
      expect(find.byType(PageTagChip), findsNWidgets(2));
      expect(find.text('Spark'), findsOneWidget);
      expect(find.text('Data:'), findsOneWidget);
      expect(find.byType(EditableText), findsOneWidget);
    });

    testWidgets(
      'typing shows suggestions and "Add "py" as new"; Return adds the first',
      (tester) async {
        final (session, _) = await openTags(tester);

        await tester.enterText(find.byType(EditableText), 'py');
        await settle(tester);
        for (final label in [
          'Python',
          'PyTorch',
          'pytest',
          'Add "py" as new',
        ]) {
          expect(find.text(label), findsOneWidget, reason: label);
        }

        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await settle(tester);

        expect(session.calls, contains('addTag group01 Python null'));
        expect(find.text('Python'), findsOneWidget, reason: 'now a tag');
        expect(
          find.text('PyTorch'),
          findsNothing,
          reason: 'the draft is empty again',
        );
      },
    );

    testWidgets(
      'arrows choose another suggestion, and the new term can be added',
      (tester) async {
        final (session, _) = await openTags(tester);
        await tester.enterText(find.byType(EditableText), 'py');
        await settle(tester);

        await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await settle(tester);
        expect(session.calls, contains('addTag group01 PyTorch null'));

        await tester.enterText(find.byType(EditableText), 'zig');
        await settle(tester);
        await tester.tap(find.text('Add "zig" as new'));
        await settle(tester);
        expect(session.calls, contains('addTag group01 zig null'));
      },
    );

    testWidgets('Backspace on an empty input removes the last tag', (
      tester,
    ) async {
      final (session, _) = await openTags(tester);

      await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
      await settle(tester);

      expect(session.calls, contains('removeNode tag2'));
    });

    testWidgets('← selects a tag, ⌥← moves it and Delete removes it', (
      tester,
    ) async {
      final (session, _) = await openTags(tester);

      await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
      await tester.pump();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
      await settle(tester);
      expect(session.calls, contains('moveDown tag1'));

      await tester.sendKeyEvent(LogicalKeyboardKey.delete);
      await settle(tester);
      expect(
        session.calls,
        contains('removeNode tag2'),
        reason: 'the selection followed the tag',
      );
    });

    testWidgets('dragging a tag onto another puts it in front', (tester) async {
      final (session, _) = await openTags(tester);

      final from = tester.getCenter(find.text('Flink'));
      final to = tester.getCenter(find.text('Spark'));
      final drag = await tester.startGesture(from);
      await tester.pump(const Duration(milliseconds: 50));
      await drag.moveTo(to);
      await tester.pump();
      await drag.up();
      await settle(tester);

      expect(session.calls, contains('moveBefore tag2 tag1'));
    });

    testWidgets('Esc closes the editor', (tester) async {
      final (_, container) = await openTags(tester);

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);

      expect(find.byType(TagEditor), findsNothing);
      expect(container.read(pageControlsProvider).picker, isNull);
    });
  });

  group('contacts', () {
    Future<_Open> openContact(
      WidgetTester tester, {
      String? contact = 'contact1',
    }) async {
      final (session, container) = await _open(tester);
      session.contacts['contact1'] = const ContactView(
        id: 'contact1',
        kind: ContactKindView.phone,
        value: '+4915123456789',
        region: 'DE',
      );
      await _openPicker(
        tester,
        container,
        ContactPicker(
          contact: contact,
          page: 0,
          anchor: const Rect.fromLTWH(200, 60, 80, 10),
        ),
      );
      return (session, container);
    }

    testWidgets(
      'shows the kind, the number formatted internationally and the region hint',
      (tester) async {
        await openContact(tester);

        expect(find.byType(ContactPopover), findsOneWidget);
        for (final label in ['Email', 'Phone', 'Link']) {
          expect(find.text(label), findsOneWidget, reason: label);
        }
        expect(_field('+49 151 23456789'), findsOneWidget);
        expect(
          find.text(
            'Germany · formatted as international. Typing 0151... also works.',
          ),
          findsOneWidget,
        );
        expect(find.text('Remove'), findsOneWidget);
        expect(find.text('Done'), findsOneWidget);
      },
    );

    testWidgets(
      'a number typed nationally is formatted as you type and stored',
      (tester) async {
        final (session, _) = await openContact(tester);

        await tester.enterText(find.byType(EditableText), '0151 23456789');
        await settle(tester);

        expect(_field('+49 151 23456789'), findsOneWidget);
        expect(
          session.calls.where((c) => c.startsWith('setContact contact1')),
          isNotEmpty,
        );
      },
    );

    testWidgets('a half-typed number is left alone and not stored', (
      tester,
    ) async {
      final (session, _) = await openContact(tester);
      final before = session.calls.length;

      await tester.enterText(find.byType(EditableText), '0151 2');
      await settle(tester);

      expect(_field('0151 2'), findsOneWidget);
      expect(
        session.calls.skip(before).where((c) => c.startsWith('setContact')),
        isEmpty,
      );
    });

    testWidgets('Remove deletes the contact and closes; Done only closes', (
      tester,
    ) async {
      final (session, container) = await openContact(tester);

      await tester.tap(find.text('Remove'));
      await settle(tester);

      expect(session.calls, contains('removeNode contact1'));
      expect(container.read(pageControlsProvider).picker, isNull);
    });

    testWidgets('changing the kind of a contact replaces it', (tester) async {
      final (session, _) = await openContact(tester);

      await tester.tap(find.text('Link'));
      await settle(tester);

      expect(session.calls, contains('replaceContact contact1 link'));
    });

    testWidgets(
      'a link turned into a phone becomes one when a valid number is typed',
      (tester) async {
        final (session, container) = await _open(tester);
        session.contacts['contact1'] = const ContactView(
          id: 'contact1',
          kind: ContactKindView.link,
          value: 'github.com',
        );
        await _openPicker(
          tester,
          container,
          const ContactPicker(
            contact: 'contact1',
            page: 0,
            anchor: Rect.fromLTWH(200, 60, 80, 10),
          ),
        );

        await tester.tap(find.text('Phone'));
        await settle(tester);
        expect(
          session.calls.where((c) => c.startsWith('replaceContact')),
          isEmpty,
          reason: 'github.com is not a number',
        );

        await tester.enterText(find.byType(EditableText), '+995 531 06 22 47');
        await settle(tester);
        expect(session.calls, contains('replaceContact contact1 phone'));

        await tester.enterText(find.byType(EditableText), '+995 531 06 22 48');
        await settle(tester);
        expect(
          session.calls.where((c) => c.startsWith('setContact contact9')),
          hasLength(1),
        );
        expect(
          session.calls.where((c) => c.startsWith('setContact contact1')),
          isEmpty,
        );
      },
    );

    testWidgets('adding a contact inserts it with Done', (tester) async {
      final (session, container) = await openContact(tester, contact: null);
      expect(find.text('Remove'), findsNothing);

      await tester.enterText(find.byType(EditableText), '0151 23456789');
      await settle(tester);
      expect(
        session.calls.where((c) => c.startsWith('addContact')),
        isEmpty,
        reason: 'nothing until Done',
      );
      await tester.tap(find.text('Done'));
      await settle(tester);

      expect(
        session.calls.where((c) => c.startsWith('addContact phone')),
        hasLength(1),
      );
      expect(container.read(pageControlsProvider).picker, isNull);
    });

    testWidgets(
      'Done with a value that does not fit the kind says so and adds nothing',
      (tester) async {
        final (session, container) = await openContact(tester, contact: null);
        await tester.tap(find.text('Email'));
        await settle(tester);
        await tester.enterText(find.byType(EditableText), '+1 555 010-99999');
        await settle(tester);
        await tester.tap(find.text('Done'));
        await settle(tester);

        expect(
          find.text('Not an email address, like name@example.com'),
          findsOneWidget,
        );
        expect(container.read(pageControlsProvider).picker, isNotNull);
        expect(session.calls.where((c) => c.startsWith('addContact')), isEmpty);

        await tester.enterText(find.byType(EditableText), 'alex@example.com');
        await settle(tester);
        expect(
          find.text('Not an email address, like name@example.com'),
          findsNothing,
        );
      },
    );
  });

  group('section settings', () {
    testWidgets('items in a row or as bullets, hide and delete', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      session.sectionInfos['section0009'] = const SectionInfoView(
        kind: SectionKindView.skills,
        body: BodyKindView.skillGroups,
        itemsInRow: true,
        keywordsLabel: '',
      );
      await _openPicker(
        tester,
        container,
        const SectionSettingsPicker(
          section: 'section0009',
          page: 0,
          anchor: Rect.fromLTWH(500, 100, 24, 24),
        ),
      );

      expect(find.text('Skills settings'), findsOneWidget);
      expect(find.text('Show the items'), findsOneWidget);
      expect(find.text('Hide in "Senior"'), findsOneWidget);
      expect(find.text('Delete this section...'), findsOneWidget);

      await tester.tap(find.text('As bullets'));
      await settle(tester);
      expect(session.calls, contains('setItemsInRow section0009 false'));
    });

    testWidgets(
      'Skills shows both the items display and the label before keywords',
      (tester) async {
        final (session, container) = await _open(tester);
        session.sectionInfos['section0009'] = const SectionInfoView(
          kind: SectionKindView.skills,
          body: BodyKindView.skillGroups,
          itemsInRow: true,
          keywordsLabel: 'Tools',
        );
        await _openPicker(
          tester,
          container,
          const SectionSettingsPicker(
            section: 'section0009',
            page: 0,
            anchor: Rect.fromLTWH(500, 100, 24, 24),
          ),
        );

        expect(find.text('Show the items'), findsOneWidget);
        expect(find.text('Label before keywords'), findsOneWidget);
        expect(
          find.text('Printed before the keywords of each entry'),
          findsOneWidget,
        );
      },
    );

    testWidgets('the label before keywords is set on the section', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      session.sectionInfos['section0002'] = const SectionInfoView(
        kind: SectionKindView.experience,
        body: BodyKindView.entries,
        itemsInRow: true,
        keywordsLabel: 'Tools',
      );
      await _openPicker(
        tester,
        container,
        const SectionSettingsPicker(
          section: 'section0002',
          page: 0,
          anchor: Rect.fromLTWH(500, 100, 24, 24),
        ),
      );

      expect(_field('Tools'), findsOneWidget);
      expect(
        find.text('Printed before the keywords of each entry'),
        findsOneWidget,
      );
      await tester.enterText(find.byType(EditableText), 'Stack');
      await settle(tester);

      expect(session.calls, contains('Typing'));
      expect(
        find.text('Show the items'),
        findsNothing,
        reason: 'entries have no row or bullets',
      );
    });

    testWidgets('Delete this section asks first', (tester) async {
      final (session, container) = await _open(tester);
      session.sectionInfos[FakeDocumentSession.summarySection] =
          const SectionInfoView(
            kind: SectionKindView.summary,
            body: BodyKindView.prose,
            itemsInRow: true,
            keywordsLabel: '',
          );
      await _hover(
        tester,
        _screen(tester, _centerOf(session, FakeDocumentSession.summarySection)),
      );
      await tester.tap(_iconButton('Section settings'));
      await settle(tester);
      expect(
        container.read(pageControlsProvider).picker,
        isA<SectionSettingsPicker>(),
      );

      await tester.tap(find.text('Delete this section...'));
      await settle(tester);

      expect(find.text('Delete this section?'), findsOneWidget);
    });
  });

  group('own text', () {
    const field = 'bullet01.bullet';

    testWidgets('the chip names the version and goes back to the shared text', (
      tester,
    ) async {
      final (session, container) = await _open(tester);
      session.ownTexts.add(field);

      await tester.tapAt(_screen(tester, _centerOf(session, 'bullet01')));
      await settle(tester);

      expect(find.byType(OwnTextChip), findsOneWidget);
      expect(find.text('Own text'), findsOneWidget);
      expect(find.text('Rewritten for "Senior" only'), findsOneWidget);
      expect(
        find.byWidgetPredicate(
          (w) => w is RgTooltip && w.message == 'Rewritten for "Senior" only. Click to go back to the shared text',
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('Back to shared'));
      await settle(tester);

      expect(session.ownTexts, isEmpty);
      expect(find.byType(OwnTextChip), findsNothing);
      expect(container.read(pageEditingProvider).active?.own, isFalse);
    });

    testWidgets(
      "a shared text has no chip, and ⇧⌘O makes it the version's own",
      (tester) async {
        final (session, container) = await _open(tester);

        await tester.tapAt(_screen(tester, _centerOf(session, 'bullet01')));
        await settle(tester);
        expect(find.byType(OwnTextChip), findsNothing);

        await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
        await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyO);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
        await settle(tester);

        expect(session.ownTexts, {field});
        expect(find.byType(OwnTextChip), findsOneWidget);
        expect(container.read(pageEditingProvider).active?.own, isTrue);
      },
    );
  });

  group('own-text marks', () {
    testWidgets(
      'every field the version rewrote has a mark that goes back to the shared text',
      (tester) async {
        final (session, container) = await _open(tester);
        session.ownTexts.addAll(['bullet01.bullet', 'bullet03.bullet']);
        _controls(container).refreshBlocks();
        await tester.pump();

        expect(find.byType(OwnTextMark), findsNWidgets(2));
        expect(
          find.byWidgetPredicate(
            (w) => w is RgTooltip && w.message == 'Rewritten for "Senior" only. Click to go back to the shared text',
          ),
          findsNWidgets(2),
        );
        final mark = tester.getCenter(find.byType(OwnTextMark).first);
        final bullet = session.pageBlocks().blocks.firstWhere(
          (b) => b.node == 'bullet01',
        );
        expect(
          mark.dx,
          greaterThan(
            _screen(tester, Offset(bullet.rect.x + bullet.rect.width, 0)).dx,
          ),
          reason: 'in the margin right of the column',
        );

        await tester.tap(find.byType(OwnTextMark).first);
        await settle(tester);

        expect(session.sentTexts, contains(''));
        expect(session.ownTexts, {'bullet03.bullet'});
        expect(find.byType(OwnTextMark), findsOneWidget);
        expect(container.read(pageEditingProvider).editing, isFalse);
      },
    );
  });

  group('contacts line', () {
    Future<(FakeDocumentSession, ProviderContainer)> openWithLine(
      WidgetTester tester, {
      bool hint = false,
    }) async {
      final session = FakeDocumentSession()..showContactsHint(shown: hint);
      final container = await pumpApp(tester, FakeResumeCore(session: session));
      final line = session.pageBlocks().blocks.first.rect;
      session.extraBlocks.add(
        PageBlockView(
          node: 'contacts',
          kind: BlockKindView.contacts,
          section: 'contacts',
          page: 0,
          rect: RectView(x: line.x, y: 5, width: line.width, height: 10),
        ),
      );
      _controls(container).refreshBlocks();
      return (session, container);
    }

    ContactPicker? picker(ProviderContainer container) =>
        container.read(pageControlsProvider).picker as ContactPicker?;

    testWidgets(
      'has a handle with a plus that opens the popover for a new contact',
      (tester) async {
        final (_, container) = await openWithLine(tester);
        await _hover(tester, _screen(tester, const Offset(70, 10)));
        expect(find.byType(BlockHandle), findsOneWidget);
        expect(_inHandle(RgIcons.plus), findsOneWidget);
        expect(
          _inHandle(RgIcons.grip),
          findsNothing,
          reason: 'it cannot be moved',
        );
        expect(find.byType(BlockToolbar), findsNothing);

        await tester.tap(_inHandle(RgIcons.plus));
        await settle(tester);

        expect(picker(container), isNotNull);
        expect(picker(container)!.contact, isNull);
        expect(find.text('Remove'), findsNothing);
      },
    );

    testWidgets(
      'a click on the hint of an empty line opens the popover for a new contact',
      (tester) async {
        final (_, container) = await openWithLine(tester, hint: true);

        await tester.tapAt(_screen(tester, const Offset(80, 18)));
        await settle(tester);

        expect(find.byType(ContactPopover), findsOneWidget);
        expect(picker(container)!.contact, isNull);
        expect(find.text('Remove'), findsNothing);
      },
    );

    testWidgets('Escape with an empty field adds nothing', (tester) async {
      final (session, container) = await openWithLine(tester, hint: true);
      await tester.tapAt(_screen(tester, const Offset(80, 18)));
      await settle(tester);

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);

      expect(picker(container), isNull);
      expect(session.calls.where((c) => c.startsWith('addContact')), isEmpty);
    });

    testWidgets('a click outside with an empty field adds nothing', (
      tester,
    ) async {
      final (session, container) = await openWithLine(tester, hint: true);
      await tester.tapAt(_screen(tester, const Offset(80, 18)));
      await settle(tester);

      await tester.tapAt(const Offset(20, 700));
      await settle(tester);

      expect(picker(container), isNull);
      expect(session.calls.where((c) => c.startsWith('addContact')), isEmpty);
    });

    testWidgets('a click outside after typing adds the contact', (
      tester,
    ) async {
      final (session, container) = await openWithLine(tester, hint: true);
      await tester.tapAt(_screen(tester, const Offset(80, 18)));
      await settle(tester);
      await tester.enterText(find.byType(EditableText), '0151 23456789');
      await settle(tester);

      await tester.tapAt(const Offset(20, 700));
      await settle(tester);

      expect(picker(container), isNull);
      expect(
        session.calls.where((c) => c.startsWith('addContact phone')),
        hasLength(1),
      );
    });
  });
}
