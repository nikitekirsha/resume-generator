import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/shell/status_bar.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

StatusBarView _status(SaveState state, {int score = 92}) => StatusBarView(
  save: SaveStatusView(state: state),
  pages: 1,
  words: 195,
  screeningScore: score,
);

Color _dotColor(WidgetTester tester) {
  final dot = find.descendant(
    of: find.byType(StatusBar),
    matching: find.byWidgetPredicate(
      (w) =>
          w is DecoratedBox &&
          w.decoration is BoxDecoration &&
          (w.decoration as BoxDecoration).shape == BoxShape.circle,
    ),
  );
  return ((tester.widget<DecoratedBox>(dot.first)).decoration as BoxDecoration)
      .color!;
}

RgBadgeKind _badgeKind(WidgetTester tester) =>
    tester.widget<RgBadge>(find.byType(RgBadge)).kind;

void main() {
  const states = {
    SaveState.saved: ('Saved on this Mac', RgColors.statusSuccess),
    SaveState.saving: ('Saving...', RgColors.accentDefault),
    SaveState.unsaved: ('Unsaved changes', RgColors.statusWarning),
    SaveState.couldNotSave: ('Could not save', RgColors.statusDanger),
    SaveState.changedElsewhere: (
      'Changed in another window',
      RgColors.statusWarning,
    ),
  };
  for (final MapEntry(key: state, value: (label, color)) in states.entries) {
    testWidgets('the save status ${state.name} reads "$label" with its dot', (
      tester,
    ) async {
      final core = FakeResumeCore()..session.status = _status(state);
      await pumpApp(tester, core);

      expect(find.text(label), findsOneWidget);
      expect(_dotColor(tester), color);

      await closeApp(tester);
    });
  }

  testWidgets('pages and words count in the singular too', (tester) async {
    final core = FakeResumeCore()
      ..session.status = const StatusBarView(
        save: SaveStatusView(state: SaveState.saved),
        pages: 1,
        words: 1,
        screeningScore: 92,
      );
    await pumpApp(tester, core);

    expect(find.text('1 page · 1 word'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets(
    'the screening pill is success from 80, warning from 60 and danger below',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      expect(_badgeKind(tester), RgBadgeKind.success);

      for (final (score, kind) in [
        (80, RgBadgeKind.success),
        (79, RgBadgeKind.warning),
        (60, RgBadgeKind.warning),
        (59, RgBadgeKind.danger),
      ]) {
        core.session.status = _status(SaveState.saved, score: score);
        await tester.pump(const Duration(milliseconds: 300));
        await tester.pump();
        expect(find.text('Screening $score'), findsOneWidget);
        expect(_badgeKind(tester), kind, reason: '$score');
      }

      await closeApp(tester);
    },
  );

  testWidgets(
    'the zoom controls step the zoom and Fit scales to the canvas width',
    (tester) async {
      final container = await pumpApp(tester, FakeResumeCore());
      expect(find.text('100%'), findsOneWidget);

      await tester.tap(find.text('+'));
      await settle(tester);
      expect(find.text('125%'), findsOneWidget);

      await tester.tap(find.text('−'));
      await tester.tap(find.text('−'));
      await settle(tester);
      expect(find.text('75%'), findsOneWidget);
      expect(container.read(editorUiProvider).zoom, 0.75);

      await tester.tap(find.text('Fit'));
      await settle(tester);
      await settle(tester);
      final ui = container.read(editorUiProvider);
      expect(ui.fitWidth, isTrue);
      // The canvas is 1440 - 232 - 288 wide; the page keeps 32 px at each side.
      final page = tester.getSize(
        find.bySemanticsLabel(RegExp('^Page 1')).first,
      );
      expect(page.width, closeTo(1440 - 232 - 288 - 2 * 32, 1));
      expect(find.text('${(ui.fitZoom * 100).round()}%'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the zoom is 100 percent again with the ⌘0 shortcut and fits with ⌘9',
    (tester) async {
      final container = await pumpApp(tester, FakeResumeCore());

      await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
      await tester.sendKeyEvent(LogicalKeyboardKey.equal);
      await tester.sendKeyEvent(LogicalKeyboardKey.equal);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
      await settle(tester);
      expect(container.read(editorUiProvider).zoom, 1.5);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
      await tester.sendKeyEvent(LogicalKeyboardKey.minus);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
      await settle(tester);
      expect(container.read(editorUiProvider).zoom, 1.25);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit0);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
      await settle(tester);
      expect(container.read(editorUiProvider).zoom, 1);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit9);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
      await settle(tester);
      expect(container.read(editorUiProvider).fitWidth, isTrue);

      await closeApp(tester);
    },
  );

  testWidgets('⌘\\ and ⌥⌘\\ toggle the outline and the inspector', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());

    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyEvent(LogicalKeyboardKey.backslash);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);
    expect(container.read(editorUiProvider).outlineOpen, isFalse);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.alt);
    await tester.sendKeyEvent(LogicalKeyboardKey.backslash);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.alt);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);
    expect(container.read(editorUiProvider).inspectorOpen, isFalse);

    await closeApp(tester);
  });
}
