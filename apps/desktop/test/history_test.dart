import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/history/model/history_text.dart';
import 'package:resume_generator/features/history/view/version_history_dialog.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_page/rg_page.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

SnapshotView _state(
  String id,
  SnapshotReasonView reason,
  DateTime time, {
  String? detail,
}) => SnapshotView(
  id: id,
  reason: reason,
  detail: detail,
  createdMs: time.millisecondsSinceEpoch,
);

DiffSummaryView _differs({int bullets = 0, int skills = 0, int entries = 0}) =>
    DiffSummaryView(
      bullets: bullets,
      entries: entries,
      skills: skills,
      sections: 0,
      texts: 0,
      versions: 0,
      languages: 0,
    );

List<String> _calls(FakeResumeCore core) =>
    core.session.calls.where((call) => call != 'flushIfDue').toList();

Future<void> _dialogGone(WidgetTester tester) async {
  await tester.pump(const Duration(milliseconds: 300));
  await tester.pump();
}

/// A history with two states today and one yesterday.
FakeResumeCore _coreWithHistory() {
  final now = DateTime.now();
  final yesterday = DateTime(now.year, now.month, now.day - 1, 18, 2);
  final core = FakeResumeCore();
  core.session.snapshots = [
    _state(
      'export1',
      SnapshotReasonView.beforeExport,
      now,
      detail: 'PDF, Senior',
    ),
    _state(
      'marked1',
      SnapshotReasonView.marked,
      now.subtract(const Duration(seconds: 1)),
      detail: 'Marked with ⌘S',
    ),
    _state('restore1', SnapshotReasonView.beforeRestore, yesterday),
  ];
  core.session.previews['marked1'] = StatePreviewView(
    sceneJson: core.session.sceneJson,
    differs: _differs(bullets: 2, skills: 1),
  );
  return core;
}

Future<void> _openHistory(WidgetTester tester) async {
  await tester.tap(find.bySemanticsLabel('More actions'));
  await settle(tester);
  await tester.tap(find.text('Version history...'));
  await settle(tester);
}

void main() {
  group('HistoryText', () {
    final now = DateTime(2026, 11, 30, 15);

    test('groups the states by day under Today, Yesterday and the date', () {
      SnapshotView at(String id, DateTime time) =>
          _state(id, SnapshotReasonView.marked, time);
      final days = HistoryText.group([
        at('a', DateTime(2026, 11, 30, 14, 36)),
        at('b', DateTime(2026, 11, 30, 12, 10)),
        at('c', DateTime(2026, 11, 29, 18, 2)),
        at('d', DateTime(2026, 11, 21, 9)),
        at('e', DateTime(2025, 12, 31, 9)),
      ], now);

      expect(days.map((day) => day.label), [
        'Today',
        'Yesterday',
        'November 21',
        'December 31, 2025',
      ]);
      expect(days.first.states.map((state) => state.id), ['a', 'b']);
    });

    test('names a state by its reason and tells its time and detail', () {
      final marked = _state(
        'a',
        SnapshotReasonView.marked,
        DateTime(2026, 11, 30, 12, 10),
        detail: 'Marked with ⌘S',
      );
      final automatic = _state(
        'b',
        SnapshotReasonView.beforeRestore,
        DateTime(2026, 11, 29, 18, 2),
      );

      expect(HistoryText.title(marked), 'Saved');
      expect(HistoryText.meta(marked), '12:10 · Marked with ⌘S');
      expect(HistoryText.title(automatic), 'Before restoring a state');
      expect(HistoryText.meta(automatic), '18:02 · automatic');
      expect(HistoryText.quoted(marked, now), '"Saved · today 12:10"');
      expect(
        HistoryText.quoted(automatic, now),
        '"Before restoring a state · yesterday 18:02"',
      );
    });

    test(
      'words the difference from now with plurals, or says nothing differs',
      () {
        expect(
          HistoryText.difference(_differs(bullets: 2, skills: 1)),
          'Differs from now: 2 bullets, 1 skill',
        );
        expect(
          HistoryText.difference(_differs(entries: 1)),
          'Differs from now: 1 entry',
        );
        expect(HistoryText.difference(_differs()), 'Same as now');
      },
    );
  });

  testWidgets('Version history opens from the More actions menu', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithHistory());

    await _openHistory(tester);

    expect(find.byType(VersionHistoryDialog), findsOneWidget);
    expect(find.text('Version history'), findsOneWidget);
    expect(
      find.text('Earlier states of "Data engineer". Kept for 90 days.'),
      findsOneWidget,
    );

    await closeApp(tester);
  });

  testWidgets(
    'the list groups states by day and shows the reason and the detail',
    (tester) async {
      await pumpApp(tester, _coreWithHistory());

      await _openHistory(tester);

      for (final text in [
        'TODAY',
        'YESTERDAY',
        'Before an export',
        'Saved',
        'Before restoring a state',
        '18:02 · automatic',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      expect(find.textContaining('· PDF, Senior'), findsOneWidget);
      expect(find.textContaining('· Marked with ⌘S'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the selected state shows its first page and how it differs from now',
    (tester) async {
      final core = _coreWithHistory();
      await pumpApp(tester, core);
      await _openHistory(tester);
      expect(core.session.calls, contains('previewState export1'));
      expect(find.text('Same as now'), findsOneWidget);

      await tester.tap(find.text('Saved'));
      await settle(tester);

      expect(core.session.calls, contains('previewState marked1'));
      expect(find.text('Differs from now: 2 bullets, 1 skill'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(VersionHistoryDialog),
          matching: find.byType(RgPageView),
        ),
        findsOneWidget,
      );

      await closeApp(tester);
    },
  );

  testWidgets('with nothing kept the dialog says how to keep a state', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());

    await _openHistory(tester);

    expect(
      find.text(
        'Nothing has been kept yet. Press ⌘S to keep the current state.',
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: find.byType(VersionHistoryDialog),
        matching: find.byType(RgPageView),
      ),
      findsNothing,
    );

    await closeApp(tester);
  });

  testWidgets('Restore this state asks first, restores and offers Undo', (
    tester,
  ) async {
    final core = _coreWithHistory();
    await pumpApp(tester, core);
    await _openHistory(tester);
    await tester.tap(find.text('Saved'));
    await settle(tester);

    await tester.tap(find.text('Restore this state'));
    await settle(tester);
    expect(find.text('Go back to this state?'), findsOneWidget);
    expect(
      find.textContaining('The current state is kept in the history'),
      findsOneWidget,
    );
    expect(_calls(core).where((call) => call.startsWith('restore')), isEmpty);

    await tester.tap(find.text('Restore'));
    await settle(tester);
    await _dialogGone(tester);

    expect(_calls(core), contains('restoreState marked1'));
    expect(find.byType(VersionHistoryDialog), findsNothing);
    expect(find.textContaining('Restored "Saved · today'), findsOneWidget);
    await tester.tap(find.text('Undo').last);
    await settle(tester);
    expect(_calls(core).last, 'undo');

    await closeApp(tester);
  });

  testWidgets('cancelling the restore keeps the dialog and changes nothing', (
    tester,
  ) async {
    final core = _coreWithHistory();
    await pumpApp(tester, core);
    await _openHistory(tester);

    await tester.tap(find.text('Restore this state'));
    await settle(tester);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    await _dialogGone(tester);

    expect(find.byType(VersionHistoryDialog), findsOneWidget);
    expect(
      _calls(core).where((call) => call.startsWith('restoreState')),
      isEmpty,
    );

    await closeApp(tester);
  });

  testWidgets('⌘S keeps the state in the history and says so', (tester) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyS);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
    await settle(tester);

    expect(_calls(core), contains('markState'));
    expect(core.session.snapshots, hasLength(1));
    expect(find.text('Saved to the version history'), findsOneWidget);

    await tester.pump(const Duration(seconds: 5));
    await closeApp(tester);
  });
}
