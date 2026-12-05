import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/library/view/resume_card.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_document_session.dart';
import 'support/fake_library.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

final DateTime _now = DateTime(2026, 11, 30, 12);

FakeResumeCore _core() => FakeResumeCore(
  entries: [
    fakeResume(
      'r1',
      'Data engineer',
      versions: 3,
      modifiedUnixMs: _now.millisecondsSinceEpoch,
    ),
    fakeResume(
      'r2',
      'Product designer',
      versions: 2,
      modifiedUnixMs: _now.millisecondsSinceEpoch,
    ),
  ],
);

Future<void> _doubleClick(WidgetTester tester, Finder finder) async {
  final center = tester.getCenter(finder);
  await tester.tapAt(center);
  await tester.pump(const Duration(milliseconds: 50));
  await tester.tapAt(center);
  await settle(tester);
  await settle(tester);
}

Future<void> _shortcut(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool shift = false,
}) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
  if (shift) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyEvent(key);
  if (shift) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
  await tester.pump(const Duration(milliseconds: 400));
}

Future<ProviderContainer> _pumpLibrary(
  WidgetTester tester,
  FakeResumeCore core,
) => pumpApp(
  tester,
  core,
  start: const LibraryRoute(),
  overrides: [libraryClockProvider.overrideWithValue(() => _now)],
);

void main() {
  testWidgets('the window starts on the library: a title, a search box and '
      'the resumes', (tester) async {
    await _pumpLibrary(tester, _core());
    expect(find.text('Resume Generator'), findsOneWidget);
    expect(find.text('Search resumes'), findsOneWidget);
    expect(find.text('Data engineer'), findsOneWidget);
    expect(find.text('Export PDF'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('a double click opens the resume in the editor and the title '
      'bar breadcrumb goes back to the library', (tester) async {
    final core = _core();
    final container = await _pumpLibrary(tester, core);
    await _doubleClick(tester, find.text('Product designer'));
    expect(container.read(appRouteProvider), const EditorRoute('r2'));
    expect(core.library.openedSessions, ['r2']);
    expect(find.text('Export PDF'), findsOneWidget);
    expect(find.text('Search resumes'), findsNothing);

    await tester.tap(find.text('Product designer'));
    await settle(tester);
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    expect(core.session.calls, contains('saveNow'));
    expect(find.text('Search resumes'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('⇧⌘L goes back to the library from the editor', (tester) async {
    final core = _core();
    final container = await pumpApp(
      tester,
      core,
      start: const EditorRoute('r1'),
    );
    expect(container.read(appRouteProvider), const EditorRoute('r1'));
    await _shortcut(tester, LogicalKeyboardKey.keyL, shift: true);
    await settle(tester);
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    await closeApp(tester);
  });

  testWidgets('opening a resume closes the settings so the editor is in '
      'front', (tester) async {
    final container = await _pumpLibrary(tester, _core());
    container.read(settingsPanelProvider.notifier).show(SettingsPane.agents);
    await settle(tester);
    expect(find.text('Connect an agent'), findsOneWidget);

    await container.read(navigationProvider).openResume('r1');
    await settle(tester);
    await settle(tester);
    expect(container.read(appRouteProvider), const EditorRoute('r1'));
    expect(container.read(settingsPanelProvider).open, isFalse);
    expect(find.text('Connect an agent'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('each resume opens a fresh editor, and its session is saved on '
      'the way out', (tester) async {
    final core = _core();
    final container = await _pumpLibrary(tester, core);
    await _doubleClick(tester, find.text('Data engineer'));
    await container.read(navigationProvider).showLibrary();
    await settle(tester);
    await _doubleClick(tester, find.text('Product designer'));
    expect(core.library.openedSessions, ['r1', 'r2']);
    expect(core.session.calls.where((c) => c == 'saveNow'), hasLength(1));
    await closeApp(tester);
  });

  testWidgets('the palette in the library offers New resume, Import..., and '
      'opening a resume by name', (tester) async {
    final core = _core();
    final container = await _pumpLibrary(tester, core);
    await _shortcut(tester, LogicalKeyboardKey.keyK);
    expect(find.byType(CommandPalette), findsOneWidget);
    Finder inPalette(String text) => find.descendant(
      of: find.byType(CommandPalette),
      matching: find.text(text),
    );
    expect(inPalette('New resume'), findsOneWidget);
    expect(inPalette('Import...'), findsOneWidget);
    expect(inPalette('RESUMES'), findsOneWidget);
    expect(find.text('Open Product designer'), findsOneWidget);
    expect(find.text('Go to library'), findsNothing);
    expect(find.text('Export PDF'), findsNothing);

    await tester.enterText(
      find.descendant(
        of: find.byType(CommandPalette),
        matching: find.byType(EditableText),
      ),
      'product',
    );
    await tester.pump(const Duration(milliseconds: 50));
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.pump(const Duration(milliseconds: 400));
    await settle(tester);
    expect(container.read(appRouteProvider), const EditorRoute('r2'));
    await closeApp(tester);
  });

  testWidgets('the palette in the editor adds Go to library with its shortcut '
      'and leaves out the open resume', (tester) async {
    final core = _core();
    final container = await pumpApp(
      tester,
      core,
      start: const EditorRoute('r1'),
    );
    await _shortcut(tester, LogicalKeyboardKey.keyK);
    expect(find.text('Go to library'), findsOneWidget);
    expect(find.text('New resume'), findsOneWidget);
    expect(find.text('Open Product designer'), findsOneWidget);
    expect(find.text('Open Data engineer'), findsNothing);
    expect(
      find.descendant(
        of: find.byType(CommandPalette),
        matching: find.text('Export PDF'),
      ),
      findsOneWidget,
    );
    await tester.enterText(
      find.descendant(
        of: find.byType(CommandPalette),
        matching: find.byType(EditableText),
      ),
      'go to lib',
    );
    await tester.pump(const Duration(milliseconds: 50));
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.pump(const Duration(milliseconds: 400));
    await settle(tester);
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    await closeApp(tester);
  });

  testWidgets('New resume opens the editor with the caret in the name', (
    tester,
  ) async {
    final core = FakeResumeCore(
      session: FakeDocumentSession(),
      entries: [
        fakeResume(
          'r1',
          'Data engineer',
          modifiedUnixMs: _now.millisecondsSinceEpoch,
        ),
      ],
    );
    final container = await _pumpLibrary(tester, core);
    await tester.tap(find.text('New resume'));
    await settle(tester);
    await settle(tester);
    expect(container.read(appRouteProvider), const EditorRoute('resume000099'));
    expect(container.read(pageEditingProvider).active?.field, 'header.name');
    await closeApp(tester);
  });

  testWidgets('the library has a right-click menu only on its cards', (
    tester,
  ) async {
    await _pumpLibrary(tester, _core());
    final mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
      buttons: kSecondaryButton,
    );
    await mouse.down(tester.getCenter(find.text('Resume Generator')));
    await mouse.up();
    await settle(tester);
    expect(find.byType(RgMenu), findsNothing);
    await closeApp(tester);
  });
}
