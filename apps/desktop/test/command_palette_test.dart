import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/shell/commands/app_command.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:resume_generator/shell/commands/fuzzy_match.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/key_events.dart';
import 'support/pump_app.dart';

Future<void> _openPalette(WidgetTester tester) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
  await tester.sendKeyEvent(LogicalKeyboardKey.keyK);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
  await tester.pump(const Duration(milliseconds: 400));
}

/// Lets a closing dialog finish its fade and leave the tree.
Future<void> _afterTransition(WidgetTester tester) async {
  await tester.pump(const Duration(milliseconds: 400));
  await tester.pump(const Duration(milliseconds: 400));
}

Future<void> _type(WidgetTester tester, String text) async {
  await tester.enterText(
    find.descendant(
      of: find.byType(CommandPalette),
      matching: find.byType(EditableText),
    ),
    text,
  );
  await tester.pump(const Duration(milliseconds: 50));
}

/// Return in the search field: the text input reports "done", as the platform does.
Future<void> _submit(WidgetTester tester) async {
  await tester.testTextInput.receiveAction(TextInputAction.done);
  await _afterTransition(tester);
}

Future<void> _key(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyEvent(key);
  await _afterTransition(tester);
}

AppCommand _command(String id, String title, {String group = 'Commands'}) =>
    AppCommand(
      id: id,
      title: title,
      group: group,
      icon: RgIcons.dot,
      run: (_) {},
    );

void main() {
  group('fuzzy match', () {
    test('a query matches as a subsequence ignoring case', () {
      expect(fuzzyMatch('exp', 'Export PDF')?.indices, [0, 1, 2]);
      expect(fuzzyMatch('EXP', 'export pdf')?.indices, [0, 1, 2]);
      expect(fuzzyMatch('epdf', 'Export PDF'), isNotNull);
      expect(fuzzyMatch('fdp', 'Export PDF'), isNull);
      expect(fuzzyMatch('xyz', 'Export PDF'), isNull);
    });

    test('an empty query matches everything and highlights nothing', () {
      final match = fuzzyMatch('  ', 'Export PDF');
      expect(match, isNotNull);
      expect(match!.indices, isEmpty);
    });

    test('word starts and consecutive characters score higher', () {
      final start = fuzzyMatch('pdf', 'Export PDF')!;
      final scattered = fuzzyMatch('pdf', 'Open the design folder')!;
      expect(start.score, greaterThan(scattered.score));
      expect(fuzzyMatch('pdf', 'Export PDF')!.indices, [7, 8, 9]);
      expect(
        fuzzyMatch('exp', 'Export')!.score,
        greaterThan(fuzzyMatch('exp', 'Fit the page')?.score ?? -1000),
      );
    });

    test('a query longer than the text does not match', () {
      expect(fuzzyMatch('exports', 'Export'), isNull);
    });
  });

  group('palette results', () {
    final commands = [
      _command('export', 'Export PDF'),
      _command('zoom', 'Zoom in'),
      _command('go', 'Go to Experience', group: 'Sections'),
      const AppCommand(
        id: 'hidden',
        title: 'Hidden shortcut',
        group: 'Commands',
        icon: RgIcons.dot,
        inPalette: false,
        run: _noop,
      ),
      const AppCommand(
        id: 'off',
        title: 'Export all',
        group: 'Commands',
        icon: RgIcons.dot,
        enabled: false,
        run: _noop,
      ),
    ];

    test('without a query the recent commands come first, then the groups', () {
      final groups = paletteGroups(commands, '', recent: ['go']);
      expect(groups.map((g) => g.label), ['Recent', 'Commands']);
      expect(groups[0].rows.map((r) => r.command.id), ['go']);
      expect(groups[1].rows.map((r) => r.command.id), ['export', 'zoom']);
    });

    test('a query lists matches by group, best first, with highlights', () {
      final groups = paletteGroups(commands, 'exp');
      expect(groups.map((g) => g.label), ['Commands', 'Sections']);
      expect(groups[0].rows.map((r) => r.command.id), ['export']);
      expect(groups[0].rows.single.matched, [0, 1, 2]);
      expect(groups[1].rows.single.command.id, 'go');
    });

    test('disabled commands and shortcut-only commands are not listed', () {
      final ids = [
        for (final group in paletteGroups(commands, ''))
          for (final row in group.rows) row.command.id,
      ];
      expect(ids, isNot(contains('hidden')));
      expect(ids, isNot(contains('off')));
    });

    test('a tie goes to the command used more recently', () {
      final tied = [_command('a', 'Open A'), _command('b', 'Open B')];
      final groups = paletteGroups(tied, 'open', recent: ['b']);
      expect(groups.single.rows.map((r) => r.command.id), ['b', 'a']);
    });
  });

  group('palette in the window', () {
    testWidgets('⌘K opens the palette with the commands in groups', (
      tester,
    ) async {
      await pumpApp(tester, FakeResumeCore());
      expect(find.byType(CommandPalette), findsNothing);

      await _openPalette(tester);

      expect(find.byType(CommandPalette), findsOneWidget);
      Finder inPalette(String text) => find.descendant(
        of: find.byType(CommandPalette),
        matching: find.text(text),
      );
      for (final text in [
        'COMMANDS',
        'SECTIONS',
        'VERSIONS',
        'Export PDF',
        'Go to Experience',
        'Add job to Experience',
        'Open Startup',
        '↑↓ navigate    ↵ run    esc close',
      ]) {
        expect(inPalette(text), findsOneWidget, reason: text);
      }
      expect(inPalette('⌘E'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('⌘K opens the palette on a Russian layout, where the key '
        'prints л', (tester) async {
      await pumpApp(tester, FakeResumeCore());
      await pressCommandOnLayout(tester, russianEl, PhysicalKeyboardKey.keyK);
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.byType(CommandPalette), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('the command bar of the title bar opens it too', (
      tester,
    ) async {
      await pumpApp(tester, FakeResumeCore());

      await tester.tap(find.byType(RgSearchField));
      await tester.pump(const Duration(milliseconds: 400));

      expect(find.byType(CommandPalette), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('typing narrows the list and highlights the matched letters', (
      tester,
    ) async {
      await pumpApp(tester, FakeResumeCore());
      await _openPalette(tester);

      await _type(tester, 'exp');

      expect(find.text('Zoom in'), findsNothing);
      final rich = tester.widgetList<RichText>(
        find.descendant(
          of: find.byType(CommandPalette),
          matching: find.byType(RichText),
        ),
      );
      final export = rich.firstWhere(
        (text) => text.text.toPlainText() == 'Export PDF',
      );
      final spans = <TextSpan>[];
      export.text.visitChildren((span) {
        if (span is TextSpan && (span.text ?? '').length == 1) spans.add(span);
        return true;
      });
      bool bold(TextSpan span) => span.style?.fontWeight == FontWeight.w600;
      expect(spans.length, 10);
      expect(spans.take(3).every(bold), isTrue);
      expect(spans.skip(3).any(bold), isFalse);

      await closeApp(tester);
    });

    testWidgets('nothing matching says so', (tester) async {
      await pumpApp(tester, FakeResumeCore());
      await _openPalette(tester);

      await _type(tester, 'qzqz');

      expect(find.text('Nothing matches “qzqz”'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('arrow keys move the selection and Return runs it', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);
      await _openPalette(tester);
      await _type(tester, 'zoom');
      // Zoom in is first, Zoom out second.
      await _key(tester, LogicalKeyboardKey.arrowDown);
      await _key(tester, LogicalKeyboardKey.arrowUp);
      await _key(tester, LogicalKeyboardKey.arrowDown);

      await _submit(tester);

      expect(find.byType(CommandPalette), findsNothing);
      expect(container.read(editorUiProvider).zoom, 0.75);

      await closeApp(tester);
    });

    testWidgets('Escape closes the palette and runs nothing', (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await _openPalette(tester);
      await _type(tester, 'export');

      await _key(tester, LogicalKeyboardKey.escape);

      expect(find.byType(CommandPalette), findsNothing);
      expect(core.session.calls.any((c) => c.startsWith('exportPdf')), isFalse);

      await closeApp(tester);
    });

    testWidgets('a click on Export PDF exports and shows the toast', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await _openPalette(tester);
      await _type(tester, 'export pdf');

      await tester.tap(find.text('Export PDF').last);
      await tester.pump(const Duration(milliseconds: 400));
      await settle(tester);

      expect(core.session.calls.any((c) => c.startsWith('exportPdf')), isTrue);
      expect(find.textContaining('Downloaded:'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('Go to a section scrolls the canvas to it', (tester) async {
      final container = await pumpApp(tester, FakeResumeCore());
      await _openPalette(tester);
      await _type(tester, 'go to exp');

      await _submit(tester);

      final ui = container.read(editorUiProvider);
      expect(ui.selectedSection, 'section0002');
      expect(ui.scrollRequest?.nodeId, 'section0002');

      await closeApp(tester);
    });

    testWidgets('Add job to Experience adds an entry', (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await _openPalette(tester);
      await _type(tester, 'add job');

      await _submit(tester);
      await settle(tester);

      expect(core.session.calls, contains('addToSection section0002 null'));

      await closeApp(tester);
    });

    testWidgets('Rename resume renames the open resume in the title bar', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await _openPalette(tester);
      await _type(tester, 'rename resume');
      await _submit(tester);
      await settle(tester);

      expect(find.text('Rename resume'), findsOneWidget);
      await tester.enterText(
        find.widgetWithText(RgTextField, 'Resume name'),
        'Platform roles',
      );
      await tester.pump();
      await tester.tap(find.text('Save'));
      await settle(tester);
      await _afterTransition(tester);

      expect(core.session.calls, contains('renameResume Platform roles'));
      expect(find.text('Platform roles'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('the inspector tabs and versions open from the palette', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);

      await _openPalette(tester);
      await _type(tester, 'check tab');
      await _submit(tester);
      expect(container.read(editorUiProvider).tab, InspectorTab.check);

      await _openPalette(tester);
      await _type(tester, 'open startup');
      await _submit(tester);
      await settle(tester);
      expect(core.session.calls, contains('selectVersion version00002'));

      await closeApp(tester);
    });

    testWidgets('the commands that were run come first the next time', (
      tester,
    ) async {
      final container = await pumpApp(tester, FakeResumeCore());
      await _openPalette(tester);
      await _type(tester, 'zoom in');
      await _submit(tester);
      expect(container.read(editorUiProvider).zoom, 1.25);

      await _openPalette(tester);

      expect(find.text('RECENT'), findsOneWidget);
      final recent = tester.getTopLeft(find.text('RECENT')).dy;
      final commands = tester.getTopLeft(find.text('COMMANDS')).dy;
      expect(recent, lessThan(commands));
      expect(tester.getTopLeft(find.text('Zoom in')).dy, lessThan(commands));

      await closeApp(tester);
    });

    testWidgets('a shortcut from the same list works without the palette', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.backslash);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      await settle(tester);
      expect(container.read(editorUiProvider).outlineOpen, isFalse);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyE);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      await settle(tester);
      expect(core.session.calls.any((c) => c.startsWith('exportPdf')), isTrue);

      await closeApp(tester);
    });

    testWidgets('the palette says Hide the outline once it is shown', (
      tester,
    ) async {
      await pumpApp(tester, FakeResumeCore());
      await _openPalette(tester);

      await _type(tester, 'outline');

      expect(find.text('Hide the outline'), findsOneWidget);
      expect(find.text('⌘\\'), findsOneWidget);

      await closeApp(tester);
    });
  });
}

void _noop(CommandHost host) {}
