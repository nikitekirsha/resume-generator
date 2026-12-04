import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_pickers.dart';
import 'package:resume_generator/features/settings/model/storage_text.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

final DateTime _now = DateTime(2026, 11, 30, 12);

Future<ProviderContainer> _pump(
  WidgetTester tester,
  FakeResumeCore core,
  FakeSettingsPicker picker, {
  List<String>? revealed,
}) async {
  final container = await pumpApp(
    tester,
    core,
    start: const LibraryRoute(),
    revealed: revealed,
    overrides: [
      settingsPickerProvider.overrideWithValue(picker),
      appClockProvider.overrideWithValue(() => _now),
    ],
  );
  await openSettingsPane(tester, container, SettingsPane.storage);
  return container;
}

Future<void> _press(WidgetTester tester, String label) async {
  await tester.tap(find.text(label));
  await afterTransition(tester);
}

void main() {
  testWidgets(
    'the pane shows the design texts and the numbers of the library',
    (tester) async {
      await _pump(tester, FakeResumeCore(), FakeSettingsPicker());
      for (final text in [
        'Where your resumes are saved',
        'Reveal',
        'Change…',
        'Backups',
        'Back up automatically',
        'A copy of everything, as a ZIP, in the folder below.',
        'How often',
        'Keep',
        'Back up now',
        'Restore from backup…',
        'Version history',
        'Snapshots before exports, agent edits and restores. Kept for 90 days.',
        'Clear history…',
        '3 resumes · 7 versions · 41 MB · 126 history snapshots. '
            'Plain JSON files plus photos, readable without this app.',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      await closeApp(tester);
    },
  );

  testWidgets('Reveal shows the data folder in the file manager', (
    tester,
  ) async {
    final revealed = <String>[];
    await _pump(
      tester,
      FakeResumeCore(),
      FakeSettingsPicker(),
      revealed: revealed,
    );
    await _press(tester, 'Reveal');
    expect(revealed, ['/data']);
    await closeApp(tester);
  });

  testWidgets('the backup switch, schedule and number kept are settings', (
    tester,
  ) async {
    final container = await _pump(
      tester,
      FakeResumeCore(),
      FakeSettingsPicker(),
    );
    await tester.tap(find.byType(RgSwitch));
    await settle(tester);
    await tester.tap(find.byType(RgSelect<BackupFrequencyView>));
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('Every week').last);
    await afterTransition(tester);
    await tester.tap(find.byType(RgSelect<int>));
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('Last 100 backups').last);
    await afterTransition(tester);
    final storage = settingsOf(container).storage;
    expect(
      (storage.backUpAutomatically, storage.frequency, storage.keepLast),
      (true, BackupFrequencyView.weekly, 100),
    );
    await closeApp(tester);
  });

  testWidgets('Back up now writes a backup, shows when and offers the file', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.library.backupTakenUnixMs = DateTime(
      2026,
      11,
      30,
      9,
      12,
    ).millisecondsSinceEpoch;
    final revealed = <String>[];
    final container = await _pump(
      tester,
      core,
      FakeSettingsPicker(),
      revealed: revealed,
    );
    await _press(tester, 'Back up now');
    expect(core.library.calls.where((call) => call.startsWith('backUpNow')), [
      'backUpNow /Resume Generator Backups',
    ]);
    expect(find.text('Backup saved'), findsOneWidget);
    expect(find.text('Last backup today, 09:12'), findsOneWidget);
    expect(
      settingsOf(container).storage.lastBackupUnixMs,
      core.library.backupTakenUnixMs,
    );
    await tester.tap(find.text(revealLabel));
    await settle(tester);
    expect(revealed, ['/Resume Generator Backups/Resume Generator backup.zip']);
    await closeApp(tester);
  });

  testWidgets('a failed backup is an error toast', (tester) async {
    final core = FakeResumeCore();
    core.library.storageFailure = const BridgeError(
      kind: BridgeErrorKind.core,
      message: 'the disk is full',
    );
    await _pump(tester, core, FakeSettingsPicker());
    await _press(tester, 'Back up now');
    expect(find.text('The disk is full'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('Restore from backup says what was added and replaced', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.library.restoreResult = const RestoreView(
      added: [
        RestoredResumeView(id: 'a', name: 'One'),
        RestoredResumeView(id: 'b', name: 'Two'),
      ],
      replaced: [RestoredResumeView(id: 'c', name: 'Three')],
      unreadable: [],
    );
    final picker = FakeSettingsPicker()..backup = '/backups/one.zip';
    await _pump(tester, core, picker);
    await _press(tester, 'Restore from backup…');
    expect(core.library.calls, contains('restoreFromBackup /backups/one.zip'));
    expect(
      find.text(
        'Restored: 2 resumes added, 1 resume replaced '
        '(their earlier state is in the history).',
      ),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('a cancelled backup panel restores nothing', (tester) async {
    final core = FakeResumeCore();
    await _pump(tester, core, FakeSettingsPicker());
    await _press(tester, 'Restore from backup…');
    expect(
      core.library.calls.where((call) => call.startsWith('restore')),
      isEmpty,
    );
    await closeApp(tester);
  });

  group('Clear history…', () {
    testWidgets('asks first and deletes the snapshots when confirmed', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await _pump(tester, core, FakeSettingsPicker());
      await _press(tester, 'Clear history…');
      expect(find.text('Clear the version history?'), findsOneWidget);
      expect(core.library.calls, isNot(contains('clearHistory')));
      await tester.tap(find.text('Clear history').last);
      await afterTransition(tester);
      expect(core.library.calls, contains('clearHistory'));
      expect(find.text('Cleared 126 history snapshots'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('does nothing when cancelled', (tester) async {
      final core = FakeResumeCore();
      await _pump(tester, core, FakeSettingsPicker());
      await _press(tester, 'Clear history…');
      await tester.tap(find.text('Cancel'));
      await afterTransition(tester);
      expect(core.library.calls, isNot(contains('clearHistory')));
      await closeApp(tester);
    });
  });

  group('Change… moves the data folder', () {
    testWidgets('after a confirmation that says what happens, and the library '
        'reopens from the new folder', (tester) async {
      final core = FakeResumeCore();
      final picker = FakeSettingsPicker()..folder = '/elsewhere/Resumes';
      final container = await _pump(tester, core, picker);
      await _press(tester, 'Change…');
      expect(
        find.textContaining('are copied to the new folder'),
        findsOneWidget,
      );
      expect(
        core.library.calls,
        isNot(contains('moveDataFolder /elsewhere/Resumes')),
      );
      await tester.tap(find.text('Move'));
      await afterTransition(tester);
      expect(core.library.calls, contains('moveDataFolder /elsewhere/Resumes'));
      expect(settingsOf(container).storage.dataFolder, '/elsewhere/Resumes');
      expect(core.openedFolders.last, '/elsewhere/Resumes');
      expect(find.text('Moved 12 files to /elsewhere/Resumes'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('and nothing moves when the confirmation is cancelled', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final picker = FakeSettingsPicker()..folder = '/elsewhere';
      final container = await _pump(tester, core, picker);
      await _press(tester, 'Change…');
      await tester.tap(find.text('Cancel'));
      await afterTransition(tester);
      expect(
        core.library.calls.where((call) => call.startsWith('moveDataFolder')),
        isEmpty,
      );
      expect(settingsOf(container).storage.dataFolder, isNull);
      await closeApp(tester);
    });

    testWidgets(
      'and a folder that already holds a library is offered instead',
      (tester) async {
        final core = FakeResumeCore();
        core.library.moveOutcome = const MoveOutcomeView(
          moved: false,
          files: 0,
          resumesInTarget: 2,
        );
        final picker = FakeSettingsPicker()..folder = '/old-library';
        final container = await _pump(tester, core, picker);
        await _press(tester, 'Change…');
        await tester.tap(find.text('Move'));
        await afterTransition(tester);
        expect(find.text('Open the library in that folder?'), findsOneWidget);
        expect(find.textContaining('2 resumes'), findsOneWidget);
        expect(settingsOf(container).storage.dataFolder, isNull);
        await tester.tap(find.text('Open it'));
        await afterTransition(tester);
        expect(settingsOf(container).storage.dataFolder, '/old-library');
        expect(core.openedFolders.last, '/old-library');
        await closeApp(tester);
      },
    );

    testWidgets('and declining that offer keeps the current folder', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.library.moveOutcome = const MoveOutcomeView(
        moved: false,
        files: 0,
        resumesInTarget: 1,
      );
      final picker = FakeSettingsPicker()..folder = '/old-library';
      final container = await _pump(tester, core, picker);
      await _press(tester, 'Change…');
      await tester.tap(find.text('Move'));
      await afterTransition(tester);
      await tester.tap(find.text('Cancel'));
      await afterTransition(tester);
      expect(settingsOf(container).storage.dataFolder, isNull);
      expect(core.openedFolders, ['/data']);
      await closeApp(tester);
    });

    testWidgets('and a failure is an error toast with the folder unchanged', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.library.storageFailure = const BridgeError(
        kind: BridgeErrorKind.core,
        message: 'the folder is read-only',
      );
      final picker = FakeSettingsPicker()..folder = '/locked';
      final container = await _pump(tester, core, picker);
      await _press(tester, 'Change…');
      await tester.tap(find.text('Move'));
      await afterTransition(tester);
      expect(find.text('The folder is read-only'), findsOneWidget);
      expect(settingsOf(container).storage.dataFolder, isNull);
      await closeApp(tester);
    });
  });

  group('storage text', () {
    test('the numbers read as a line', () {
      expect(
        storageNumbersText(
          const StorageStatsView(
            resumes: 1,
            versions: 1,
            bytes: 2500,
            snapshots: 0,
          ),
        ),
        '1 resume · 1 version · 2.5 KB · 0 history snapshots',
      );
    });

    test('sizes use powers of 1000 and round from 10 up', () {
      expect(byteSizeText(999), '999 B');
      expect(byteSizeText(1500), '1.5 KB');
      expect(byteSizeText(41000000), '41 MB');
      expect(byteSizeText(3200000000), '3.2 GB');
    });

    test('the last backup is today, yesterday or a date', () {
      final now = DateTime(2026, 11, 30, 12);
      expect(lastBackupText(now, DateTime(2026, 11, 30, 9, 5)), 'today, 09:05');
      expect(
        lastBackupText(now, DateTime(2026, 11, 29, 23, 59)),
        'yesterday, 23:59',
      );
      expect(lastBackupText(now, DateTime(2026, 11, 12, 8)), 'Nov 12, 08:00');
    });

    test('a restore summary names what was added, replaced and unreadable', () {
      expect(
        restoreSummaryText(
          const RestoreView(added: [], replaced: [], unreadable: ['x.json']),
        ),
        'The backup holds nothing new. 1 file could not be read.',
      );
    });
  });
}
