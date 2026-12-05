import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/outline/view/outline_panel.dart';
import 'package:resume_generator/features/versions/view/new_version_dialog.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

Finder _inOutline(Finder finder) =>
    find.descendant(of: find.byType(OutlinePanel), matching: finder);

Finder _versionRow(String name) => _inOutline(find.text(name));

/// Moves the pointer over the row of [name] so its "..." button shows.
Future<void> _hover(WidgetTester tester, String name) async {
  final pointer = TestPointer(1, PointerDeviceKind.mouse);
  await tester.sendEventToBinding(
    pointer.hover(tester.getCenter(_versionRow(name))),
  );
  await tester.pump();
}

Future<void> _openMenuOf(WidgetTester tester, String name) async {
  await _hover(tester, name);
  await tester.tap(find.bySemanticsLabel('More actions for $name'));
  await settle(tester);
}

/// Lets a dialog finish fading out.
Future<void> _dialogGone(WidgetTester tester) async {
  await tester.pump(const Duration(milliseconds: 300));
  await tester.pump();
}

List<String> _calls(FakeResumeCore core) =>
    core.session.calls.where((call) => call != 'flushIfDue').toList();

void main() {
  testWidgets(
    'New version asks for a name and a start, then creates the version and opens the Content tab',
    (tester) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);

      await tester.tap(find.text('New version'));
      await settle(tester);
      expect(find.byType(NewVersionDialog), findsOneWidget);
      for (final text in [
        'The same texts with a different set of entries and look. Nothing to retype.',
        'Version name',
        'Start from',
        'Like "Senior"',
        'The same entries and look',
        'Everything',
        'A blank page',
        'Job description (optional)',
        'Create and choose content',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      RgButton create() => tester.widget<RgButton>(
        find.widgetWithText(RgButton, 'Create and choose content'),
      );
      expect(create().onPressed, isNull, reason: 'a version needs a name');

      await tester.enterText(
        find.widgetWithText(RgTextField, 'Version name'),
        'Startup 2',
      );
      await tester.enterText(
        find.widgetWithText(RgTextArea, 'Job description (optional)'),
        'We need Rust',
      );
      await tester.tap(find.text('A blank page'));
      await settle(tester);
      await tester.tap(find.text('Create and choose content'));
      await settle(tester);
      await _dialogGone(tester);

      expect(
        _calls(core),
        contains('createVersion Startup 2 blank - We need Rust'),
      );
      expect(find.byType(NewVersionDialog), findsNothing);
      expect(_versionRow('Startup 2'), findsOneWidget);
      expect(container.read(editorUiProvider).tab, InspectorTab.content);

      await closeApp(tester);
    },
  );

  testWidgets(
    'a new version starts like the open one unless another start is chosen',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);

      await tester.tap(find.text('New version'));
      await settle(tester);
      await tester.enterText(
        find.widgetWithText(RgTextField, 'Version name'),
        'Copy of Senior',
      );
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await settle(tester);

      expect(_calls(core), [
        'createVersion Copy of Senior like version00001 -',
      ]);

      await closeApp(tester);
    },
  );

  testWidgets('cancelling the New version dialog changes nothing', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await tester.tap(find.text('New version'));
    await settle(tester);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    await _dialogGone(tester);

    expect(find.byType(NewVersionDialog), findsNothing);
    expect(_calls(core), isEmpty);

    await closeApp(tester);
  });

  testWidgets('⇧⌘N opens the New version dialog', (tester) async {
    await pumpApp(tester, FakeResumeCore());

    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shift);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyN);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shift);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);

    expect(find.byType(NewVersionDialog), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('hovering a version shows a "..." button that opens its menu', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());
    expect(find.bySemanticsLabel('More actions for Startup'), findsNothing);

    await _openMenuOf(tester, 'Startup');

    for (final label in [
      'Version settings...',
      'Fit to the job...',
      'Duplicate version',
      'Delete version...',
    ]) {
      expect(find.text(label), findsOneWidget, reason: label);
    }
    expect(find.text('⌘D'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('a right click on a version opens the same menu', (tester) async {
    await pumpApp(tester, FakeResumeCore());

    await tester.tap(_versionRow('Startup'), buttons: kSecondaryMouseButton);
    await settle(tester);

    expect(find.text('Version settings...'), findsOneWidget);
    expect(find.text('Delete version...'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('a right click on a version opens the menu at the pointer', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());
    final at = tester.getCenter(_versionRow('Startup'));
    await tester.tapAt(at, buttons: kSecondaryMouseButton);
    await settle(tester);
    expect(tester.getTopLeft(find.byType(RgMenu)), at);
    await closeApp(tester);
  });

  testWidgets('Version settings renames the version', (tester) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await _openMenuOf(tester, 'Startup');
    await tester.tap(find.text('Version settings...'));
    await settle(tester);
    expect(find.text('Version settings'), findsOneWidget);
    RgButton save() =>
        tester.widget<RgButton>(find.widgetWithText(RgButton, 'Save'));
    expect(save().onPressed, isNull, reason: 'the name is unchanged');

    await tester.enterText(
      find.widgetWithText(RgTextField, 'Version name'),
      'Startup 2',
    );
    await tester.pump();
    await tester.tap(find.text('Save'));
    await settle(tester);

    expect(_calls(core), contains('renameVersion version00002 Startup 2'));
    expect(_versionRow('Startup 2'), findsOneWidget);
    expect(_versionRow('Startup'), findsNothing);

    await closeApp(tester);
  });

  testWidgets('Fit to the job opens the version and the Content tab', (
    tester,
  ) async {
    final core = FakeResumeCore();
    final container = await pumpApp(tester, core);

    await _openMenuOf(tester, 'Startup');
    await tester.tap(find.text('Fit to the job...'));
    await settle(tester);

    expect(_calls(core), ['selectVersion version00002']);
    expect(container.read(editorUiProvider).tab, InspectorTab.content);

    await closeApp(tester);
  });

  testWidgets('Duplicate version copies the version and opens the copy', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await _openMenuOf(tester, 'Startup');
    await tester.tap(find.text('Duplicate version'));
    await settle(tester);

    expect(_calls(core), ['duplicateVersion version00002']);
    expect(_versionRow('Startup copy'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('⌘D on a focused version row duplicates the version', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    Focus.of(tester.element(_versionRow('Startup'))).requestFocus();
    await tester.pump();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyD);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);

    expect(_calls(core), contains('duplicateVersion version00002'));

    await closeApp(tester);
  });

  testWidgets('dragging a version row below another moves the version', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);
    final senior = tester.getCenter(_versionRow('Senior'));
    final startup = tester.getRect(_versionRow('Startup'));

    final mouse = await tester.startGesture(
      senior,
      kind: PointerDeviceKind.mouse,
    );
    await mouse.moveBy(const Offset(0, 10));
    await tester.pump();
    await mouse.moveTo(Offset(senior.dx, startup.center.dy + 10));
    await tester.pump();
    await mouse.up();
    await settle(tester);

    expect(_calls(core), contains('moveVersionBefore version00001 null'));
    expect(core.session.undoLabel, 'Move version');
    expect(
      tester.getCenter(_versionRow('Senior')).dy,
      greaterThan(tester.getCenter(_versionRow('Startup')).dy),
    );
    await closeApp(tester);
  });

  testWidgets('⌥⌘↓ and ⌥⌘↑ on a focused version row move it', (tester) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    Focus.of(tester.element(_versionRow('Senior'))).requestFocus();
    await tester.pump();
    await pressCommand(tester, LogicalKeyboardKey.arrowDown, alt: true);
    await settle(tester);
    expect(_calls(core), contains('moveVersionBefore version00001 null'));

    Focus.of(tester.element(_versionRow('Senior'))).requestFocus();
    await tester.pump();
    await pressCommand(tester, LogicalKeyboardKey.arrowUp, alt: true);
    await settle(tester);
    expect(
      _calls(core).last,
      startsWith('moveVersionBefore version00001 version'),
    );
    await closeApp(tester);
  });

  testWidgets('Delete version asks first and removes the version', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await _openMenuOf(tester, 'Startup');
    await tester.tap(find.text('Delete version...'));
    await settle(tester);
    expect(find.text('Delete "Startup"?'), findsOneWidget);
    expect(_calls(core), isEmpty);

    await tester.tap(find.text('Delete'));
    await settle(tester);

    expect(_calls(core), ['removeVersion version00002']);
    expect(_versionRow('Startup'), findsNothing);

    await closeApp(tester);
  });

  testWidgets('the last version cannot be deleted and the dialog says why', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.session.versions = const [
      VersionRowView(id: 'version00001', name: 'Senior', score: 92, open: true),
    ];
    await pumpApp(tester, core);

    await _openMenuOf(tester, 'Senior');
    await tester.tap(find.text('Delete version...'));
    await settle(tester);

    expect(find.text('This is the only version'), findsOneWidget);
    expect(
      find.textContaining('A resume keeps at least one version'),
      findsOneWidget,
    );
    await tester.tap(find.text('OK'));
    await settle(tester);
    expect(_calls(core), isEmpty);
    expect(_versionRow('Senior'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('⌘] and ⌘[ open the next and the previous version', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyEvent(LogicalKeyboardKey.bracketRight);
    await settle(tester);
    expect(_calls(core), ['selectVersion version00002']);

    await tester.sendKeyEvent(LogicalKeyboardKey.bracketLeft);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);
    expect(_calls(core).last, 'selectVersion version00001');

    await closeApp(tester);
  });
}
