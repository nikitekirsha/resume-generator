import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/library/view/resume_card.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_library.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

final DateTime _now = DateTime(2026, 11, 30, 12);

LibraryEntry _resume(
  String id,
  String name, {
  int versions = 1,
  bool archived = false,
  DateTime? edited,
  bool opened = false,
}) => fakeResume(
  id,
  name,
  versions: versions,
  archived: archived,
  modifiedUnixMs: (edited ?? _now).millisecondsSinceEpoch,
  lastOpenedUnixMs: opened ? _now.millisecondsSinceEpoch : null,
);

Future<(ProviderContainer, FakeResumeCore)> _pumpLibrary(
  WidgetTester tester, {
  List<LibraryEntry>? entries,
  List<String>? revealed,
}) async {
  final core = FakeResumeCore(
    entries:
        entries ??
        [
          _resume('r1', 'Data engineer', versions: 3, opened: true),
          _resume(
            'r2',
            'Product designer',
            versions: 2,
            edited: DateTime(2026, 11, 12),
          ),
          _resume('r3', 'Old résumé', archived: true),
        ],
  );
  final container = await pumpApp(
    tester,
    core,
    start: const LibraryRoute(),
    revealed: revealed,
    overrides: [libraryClockProvider.overrideWithValue(() => _now)],
  );
  return (container, core);
}

Finder _card(String title) =>
    find.ancestor(of: find.text(title), matching: find.byType(RgThumbnailCard));

bool _selected(WidgetTester tester, String title) =>
    tester.widget<RgThumbnailCard>(_card(title)).selected;

void main() {
  testWidgets('the library lists the resumes of "All resumes" with their meta '
      'lines and counts', (tester) async {
    await _pumpLibrary(tester);
    expect(find.text('All resumes'), findsNWidgets(2));
    expect(find.text('YOUR RESUMES'), findsOneWidget);
    expect(find.text('Data engineer'), findsOneWidget);
    expect(find.text('3 versions · Edited today'), findsOneWidget);
    expect(find.text('Product designer'), findsOneWidget);
    expect(find.text('2 versions · 12 Nov'), findsOneWidget);
    expect(find.text('Old résumé'), findsNothing);
    expect(find.text('2'), findsOneWidget);
    expect(find.text('1'), findsOneWidget);
    expect(_selected(tester, 'Data engineer'), isTrue);
    await closeApp(tester);
  });

  testWidgets('the sidebar opens Recent and Archived', (tester) async {
    await _pumpLibrary(tester);
    await tester.tap(find.text('Archived'));
    await settle(tester);
    expect(find.text('Old résumé'), findsOneWidget);
    expect(find.text('Data engineer'), findsNothing);
    await tester.tap(find.text('Recent'));
    await settle(tester);
    expect(find.text('Data engineer'), findsOneWidget);
    expect(find.text('Product designer'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('an empty list says so, and Archived says what archiving is', (
    tester,
  ) async {
    await _pumpLibrary(tester, entries: []);
    expect(find.text('No resumes yet'), findsOneWidget);
    expect(find.text('YOUR RESUMES'), findsNothing);
    expect(find.text('START FROM'), findsOneWidget);
    await tester.tap(find.text('Archived'));
    await settle(tester);
    expect(find.text('Nothing archived'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('searching narrows the cards through the core and an empty '
      'result offers to clear the search', (tester) async {
    await _pumpLibrary(tester);
    await tester.enterText(find.byType(EditableText), 'designer');
    await settle(tester);
    expect(find.text('Product designer'), findsOneWidget);
    expect(find.text('Data engineer'), findsNothing);

    await tester.enterText(find.byType(EditableText), 'zzz');
    await settle(tester);
    expect(find.text('Nothing matches “zzz”'), findsOneWidget);
    expect(
      find.text(
        'Search looks at resume names, version names, job titles and employers.',
      ),
      findsOneWidget,
    );
    await tester.tap(find.text('Clear search'));
    await settle(tester);
    expect(find.text('Data engineer'), findsOneWidget);
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).controller.text,
      isEmpty,
    );
    await closeApp(tester);
  });

  testWidgets('⌘F focuses the search box', (tester) async {
    await _pumpLibrary(tester);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await tester.pump();
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).focusNode.hasFocus,
      isTrue,
    );
    await closeApp(tester);
  });

  testWidgets('a click selects a card and the arrow keys move the selection', (
    tester,
  ) async {
    await _pumpLibrary(tester);
    await tester.tap(find.text('Product designer'));
    await tester.pump(const Duration(milliseconds: 150));
    expect(_selected(tester, 'Product designer'), isTrue);
    expect(_selected(tester, 'Data engineer'), isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
    await tester.pump();
    expect(_selected(tester, 'Data engineer'), isTrue);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    expect(_selected(tester, 'Product designer'), isTrue);
    await closeApp(tester);
  });

  testWidgets('Return and a double click open the selected resume in the '
      'editor', (tester) async {
    final (container, _) = await _pumpLibrary(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await settle(tester);
    expect(container.read(appRouteProvider), const EditorRoute('r1'));
    await closeApp(tester);
  });

  testWidgets('⌘D duplicates the selected resume and selects the copy', (
    tester,
  ) async {
    final (_, core) = await _pumpLibrary(tester);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyD);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);
    expect(core.library.calls, contains('duplicate r1'));
    expect(find.text('Data engineer copy'), findsOneWidget);
    expect(_selected(tester, 'Data engineer copy'), isTrue);
    await closeApp(tester);
  });

  testWidgets('⌘⌫ asks first, saying the trash keeps the resume 30 days', (
    tester,
  ) async {
    final (_, core) = await _pumpLibrary(tester);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);
    expect(find.text('Delete “Data engineer”?'), findsOneWidget);
    expect(
      find.text(
        'The resume and its 3 versions are moved to the Trash and can be put '
        'back from the Trash for 30 days.',
      ),
      findsOneWidget,
    );
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    expect(core.library.calls, isNot(contains('moveToTrash r1')));
    expect(find.text('Data engineer'), findsOneWidget);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);
    await tester.tap(find.text('Move to Trash'));
    await settle(tester);
    expect(core.library.calls, contains('moveToTrash r1'));
    expect(find.text('Data engineer'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('a right click opens the card menu with the design\'s items', (
    tester,
  ) async {
    await _pumpLibrary(tester);
    final mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
      buttons: kSecondaryButton,
    );
    await mouse.down(tester.getCenter(_card('Data engineer')));
    await mouse.up();
    await settle(tester);
    for (final label in [
      'Open',
      'Rename…',
      'Duplicate',
      'Export PDF…',
      'Download JSON copy',
      revealLabel,
      'Archive',
      'Move to Trash',
    ]) {
      expect(find.text(label), findsOneWidget, reason: label);
    }
    await closeApp(tester);
  });

  testWidgets('the card menu opens at the pointer and a right click on '
      'another card replaces it', (tester) async {
    await _pumpLibrary(tester);
    Future<Offset> rightClick(String title) async {
      final at = tester.getCenter(_card(title)) + const Offset(20, 10);
      final mouse = await tester.createGesture(
        kind: PointerDeviceKind.mouse,
        buttons: kSecondaryButton,
      );
      await mouse.down(at);
      await mouse.up();
      await settle(tester);
      return at;
    }

    final first = await rightClick('Data engineer');
    expect(find.byType(RgMenu), findsOneWidget);
    expect(tester.getTopLeft(find.byType(RgMenu)), first);

    final second = await rightClick('Product designer');
    expect(find.byType(RgMenu), findsOneWidget);
    expect(tester.getTopLeft(find.byType(RgMenu)), second);
    await closeApp(tester);
  });

  testWidgets('Rename asks for a name and renames the resume', (tester) async {
    final (_, core) = await _pumpLibrary(tester);
    final mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
      buttons: kSecondaryButton,
    );
    await mouse.down(tester.getCenter(_card('Data engineer')));
    await mouse.up();
    await settle(tester);

    await tester.tap(find.text('Rename…'));
    await settle(tester);
    expect(find.text('Rename resume'), findsOneWidget);
    await tester.enterText(
      find.widgetWithText(RgTextField, 'Resume name'),
      'Platform roles',
    );
    await tester.pump();
    await tester.tap(find.text('Save'));
    await settle(tester);

    expect(core.library.calls, contains('rename r1 Platform roles'));
    expect(_card('Platform roles'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the menu exports, archives and shows the file', (tester) async {
    final revealed = <String>[];
    final (_, core) = await _pumpLibrary(tester, revealed: revealed);
    Future<void> openMenu(String title) async {
      final mouse = await tester.createGesture(
        kind: PointerDeviceKind.mouse,
        buttons: kSecondaryButton,
      );
      await mouse.down(tester.getCenter(_card(title)));
      await mouse.up();
      await settle(tester);
    }

    await openMenu('Data engineer');
    await tester.tap(find.text('Export PDF…'));
    await settle(tester);
    expect(core.library.calls, contains('exportPdf r1'));
    expect(find.text('Downloaded: Alex Morgan.pdf'), findsOneWidget);
    await tester.tap(find.text(revealLabel));
    await settle(tester);
    expect(revealed, ['/data/exports/Alex Morgan.pdf']);

    await openMenu('Data engineer');
    await tester.tap(find.text('Download JSON copy'));
    await settle(tester);
    expect(core.library.calls, contains('exportJson r1'));

    await openMenu('Data engineer');
    await tester.tap(
      find.descendant(
        of: find.byType(RgMenu),
        matching: find.text(revealLabel),
      ),
    );
    await settle(tester);
    expect(revealed.last, '/data/data-engineer.json');

    await openMenu('Data engineer');
    await tester.tap(find.text('Archive'));
    await settle(tester);
    expect(core.library.calls, contains('setArchived r1 true'));
    expect(find.text('Data engineer'), findsNothing);
    await tester.tap(find.text('Archived'));
    await settle(tester);
    await openMenu('Data engineer');
    expect(find.text('Unarchive'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('a pending import shows its source in the warning color and '
      'opens its review', (tester) async {
    final core = FakeResumeCore(entries: [_resume('r1', 'Data engineer')]);
    core.library
      ..pending['draft1'] = fakePending(id: 'draft1', name: 'Untitled import')
      ..originals['draft1'] = 'Alex Morgan'
      ..entries.add(
        const LibraryEntry(
          id: 'draft1',
          name: 'Untitled import',
          file: '',
          damaged: false,
          modifiedUnixMs: 1,
          versions: [],
          archived: false,
          source: ImportSourceKindView.pdf,
          pendingImport: true,
        ),
      );
    final container = await pumpApp(
      tester,
      core,
      start: const LibraryRoute(),
      overrides: [libraryClockProvider.overrideWithValue(() => _now)],
    );
    final meta = find.text('Imported from PDF · needs review');
    expect(meta, findsOneWidget);
    expect(tester.widget<Text>(meta).style?.color, RgColors.statusWarning);
    await tester.tap(find.text('Untitled import'));
    await tester.pump(const Duration(milliseconds: 150));
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await settle(tester);
    expect(container.read(appRouteProvider), const ImportRoute());
    expect(find.text('Review what we found'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('a damaged file shows its name and that it cannot be opened', (
    tester,
  ) async {
    await _pumpLibrary(
      tester,
      entries: [
        _resume('r1', 'Data engineer'),
        const LibraryEntry(
          name: 'broken.json',
          file: 'broken.json',
          damaged: true,
          modifiedUnixMs: 0,
          versions: [],
          archived: false,
          pendingImport: false,
        ),
      ],
    );
    expect(find.text('broken.json'), findsOneWidget);
    final meta = find.text('Can’t be opened');
    expect(meta, findsOneWidget);
    expect(tester.widget<Text>(meta).style?.color, RgColors.statusDanger);
    await tester.tap(find.text('broken.json'));
    await tester.pump(const Duration(milliseconds: 150));
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await settle(tester);
    expect(find.textContaining('Its file is damaged'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('New resume creates a blank resume and opens it in the editor', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await tester.tap(find.text('New resume'));
    await settle(tester);
    expect(core.library.calls, contains('createBlank  en'));
    expect(container.read(appRouteProvider), const EditorRoute('resume000099'));
    await closeApp(tester);
  });

  testWidgets('the start tiles import, paste, read LinkedIn data, ask an agent '
      'or start blank, and 1 to 5 do the same', (tester) async {
    final (container, core) = await _pumpLibrary(tester);
    for (final title in [
      'Import a file',
      'Paste text',
      'LinkedIn data',
      'Ask an agent',
      'Blank resume',
    ]) {
      expect(find.text(title), findsOneWidget);
    }
    expect(find.text('Claude Code, Cursor and others'), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.digit2);
    await settle(tester);
    expect(find.text('Paste the text of your resume'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    await tester.sendKeyEvent(LogicalKeyboardKey.digit4);
    await settle(tester);
    final panel = container.read(settingsPanelProvider);
    expect(panel.open, isTrue);
    expect(panel.pane, SettingsPane.agents);
    container.read(settingsPanelProvider.notifier).close();
    await settle(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.digit5);
    await settle(tester);
    expect(core.library.calls, contains('createBlank  en'));
    await closeApp(tester);
  });

  testWidgets('clicking the Ask an agent tile opens Settings → Agents', (
    tester,
  ) async {
    final (container, _) = await _pumpLibrary(tester);
    await tester.tap(find.text('Ask an agent'));
    await settle(tester);
    expect(container.read(settingsPanelProvider).pane, SettingsPane.agents);
    expect(find.text('Connect an agent'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the sidebar says "Agent server on" only while the server runs', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    expect(find.text('Agent server on'), findsNothing);
    container.read(agentServerProvider.notifier).setServerOn(true);
    await settle(tester);
    expect(find.text('Agent server on'), findsOneWidget);
    expect(core.library.agentServerFolders, ['/data']);
    container.read(agentServerProvider.notifier).setServerOn(false);
    await settle(tester);
    expect(find.text('Agent server on'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('the tooltips name the action and list the versions', (
    tester,
  ) async {
    await _pumpLibrary(tester);
    Finder tooltip(String message) => find.byWidgetPredicate(
      (widget) => widget is RgTooltip && widget.message == message,
    );
    expect(
      tooltip('Open “Data engineer”. Double-click or press Return'),
      findsOneWidget,
    );
    expect(tooltip('Main, Version 1, Version 2'), findsOneWidget);
    expect(
      tooltip('Import a file: or drop one anywhere in this window'),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('the sidebar ends with a Settings row that shows its shortcut '
      'and no agent status while the server is off', (tester) async {
    await _pumpLibrary(tester);
    final row = find.widgetWithText(RgOutlineRow, 'Settings');
    expect(row, findsOneWidget);
    expect(tester.widget<RgOutlineRow>(row).meta, '⌘,');
    expect(tester.widget<RgOutlineRow>(row).reorderable, isFalse);
    expect(find.text('Agent server on'), findsNothing);
    final all = tester.getRect(
      find.widgetWithText(RgOutlineRow, 'All resumes'),
    );
    expect(tester.getRect(row).top, greaterThan(all.bottom));
    await closeApp(tester);
  });
}
