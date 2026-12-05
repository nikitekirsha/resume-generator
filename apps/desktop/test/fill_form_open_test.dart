import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_launcher.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';

import 'support/fake_fill_form.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

class _Started {
  final instances = FakeFillFormInstances();
  final List<List<String>> arguments = [];
  late final FillFormLauncher launcher = FillFormLauncher(
    executable: '/app/resume-generator',
    instances: instances,
    start: (executable, args, {mode = ProcessStartMode.normal}) async {
      arguments.add(args);
      throw const ProcessException('x', [], 'unused', 0);
    },
  );
}

Future<_Started> _pump(WidgetTester tester) async {
  final started = _Started();
  await pumpApp(
    tester,
    FakeResumeCore(),
    overrides: [fillFormLauncherProvider.overrideWithValue(started.launcher)],
  );
  return started;
}

const List<String> _opened = [
  '--fill-form',
  'resume000001',
  '--folder',
  '/data',
  '--version',
  'version00001',
  '--language',
  'en',
  '--interface-language',
  'en',
];

void main() {
  testWidgets(
    'Fill a form in the More actions menu opens the window for the open version and language, in the interface language',
    (tester) async {
      final started = await _pump(tester);

      await tester.tap(find.bySemanticsLabel('More actions'));
      await settle(tester);
      expect(find.text('⌥⌘F'), findsOneWidget);
      await tester.tap(find.text('Fill a form...'));
      await settle(tester);

      expect(started.arguments, [_opened]);
      await closeApp(tester);
    },
  );

  testWidgets('Fill a form in the Check tab opens the window', (tester) async {
    final started = await _pump(tester);
    await tester.tap(
      find.descendant(
        of: find.byType(InspectorPanel),
        matching: find.text('Check'),
      ),
    );
    await settle(tester);

    await tester.tap(find.text('Fill a form...'));
    await settle(tester);

    expect(started.arguments, [_opened]);
    await closeApp(tester);
  });

  testWidgets('Option-Command-F opens the window', (tester) async {
    final started = await _pump(tester);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await settle(tester);

    expect(started.arguments, [_opened]);
    await closeApp(tester);
  });

  testWidgets('the palette lists Fill a form and runs it', (tester) async {
    final started = await _pump(tester);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyK);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.enterText(
      find.descendant(
        of: find.byType(CommandPalette),
        matching: find.byType(EditableText),
      ),
      'fill a',
    );
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.text('Fill a form...'), findsOneWidget);

    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.pump(const Duration(milliseconds: 400));

    expect(started.arguments, [_opened]);
    await closeApp(tester);
  });

  testWidgets('a window that is open and does not answer is said in a toast', (
    tester,
  ) async {
    final started = await _pump(tester);
    started.instances
      ..open.add('resume000001')
      ..answers = false;

    await tester.tap(find.bySemanticsLabel('More actions'));
    await settle(tester);
    await tester.tap(find.text('Fill a form...'));
    await settle(tester);

    expect(started.arguments, isEmpty);
    expect(find.textContaining('open already'), findsOneWidget);
    await tester.pump(const Duration(seconds: 10));
    await closeApp(tester);
  });

  testWidgets('a window that cannot be started is said in a toast', (
    tester,
  ) async {
    final started = await _pump(tester);

    await tester.tap(find.bySemanticsLabel('More actions'));
    await settle(tester);
    await tester.tap(find.text('Fill a form...'));
    await settle(tester);

    expect(find.textContaining('could not be opened'), findsOneWidget);
    await tester.pump(const Duration(seconds: 10));
    expect(started.arguments, hasLength(1));
    await closeApp(tester);
  });
}
