import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/storage_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

void change(
  ProviderContainer container,
  SettingsView Function(SettingsView settings) edit,
) => container.read(settingsProvider.notifier).change(edit);

void main() {
  group('the settings state', () {
    testWidgets('is loaded once at start from the hidden settings file', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core, start: const LibraryRoute());
      expect(core.settingsPaths, ['/data/.settings.json']);
      await closeApp(tester);
    });

    testWidgets('is saved on every change, in order', (tester) async {
      final core = FakeResumeCore();
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      change(
        container,
        (s) => s.copyWith(
          general: s.general.copyWith(paperSize: PageSizeView.usLetter),
        ),
      );
      change(
        container,
        (s) => s.copyWith(
          general: s.general.copyWith(dateStyle: DateStyleView.isoNumeric),
        ),
      );
      await settle(tester);
      expect(core.savedSettings, hasLength(2));
      expect(core.savedSettings[0].general.paperSize, PageSizeView.usLetter);
      expect(core.savedSettings[0].general.dateStyle, DateStyleView.shortMonth);
      expect(core.savedSettings[1].general.dateStyle, DateStyleView.isoNumeric);
      await closeApp(tester);
    });

    testWidgets('does not write when nothing changed', (tester) async {
      final core = FakeResumeCore();
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      change(container, (s) => s);
      await settle(tester);
      expect(core.savedSettings, isEmpty);
      await closeApp(tester);
    });

    testWidgets(
      'is given to the library after loading and after every change',
      (tester) async {
        final core = FakeResumeCore();
        final container = await pumpApp(
          tester,
          core,
          start: const LibraryRoute(),
        );
        expect(core.library.appliedSettings, [core.settings]);
        change(
          container,
          (s) =>
              s.copyWith(import: const ImportSettingsView(keepOriginal: true)),
        );
        await settle(tester);
        expect(core.library.appliedSettings, hasLength(2));
        expect(core.library.appliedSettings.last.import_.keepOriginal, isTrue);
        await closeApp(tester);
      },
    );

    testWidgets('opens the library in the data folder the settings choose', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.settings = core.settings.copyWith(
        storage: core.settings.storage.copyWith(
          dataFolder: '/Users/ada/Resumes',
        ),
      );
      await pumpApp(tester, core, start: const LibraryRoute());
      expect(core.openedFolders, ['/Users/ada/Resumes']);
      await closeApp(tester);
    });

    testWidgets('opens the library in the platform folder without a choice', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core, start: const LibraryRoute());
      expect(core.openedFolders, ['/data']);
      await closeApp(tester);
    });

    testWidgets('clears old history and trash when the library opens', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core, start: const LibraryRoute());
      expect(core.library.calls, contains('cleanUp'));
      await closeApp(tester);
    });

    testWidgets('a damaged file loads as the defaults and a toast says so '
        'once', (tester) async {
      final core = FakeResumeCore();
      core.damagedSettingsCopy = '/data/.settings-damaged-20261130.json';
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      expect(
        find.textContaining('The settings file was damaged'),
        findsOneWidget,
      );
      expect(
        find.textContaining('.settings-damaged-20261130.json'),
        findsOneWidget,
      );
      change(container, (s) => s.copyWith(onboardingCompleted: true));
      await settle(tester);
      expect(
        find.textContaining('The settings file was damaged'),
        findsOneWidget,
      );
      await tester.pump(const Duration(seconds: 10));
      await tester.pump(const Duration(seconds: 1));
      expect(
        find.textContaining('The settings file was damaged'),
        findsNothing,
      );
      await closeApp(tester);
    });

    testWidgets(
      'a file that cannot be written is an error toast, not a crash',
      (tester) async {
        final core = FakeResumeCore();
        core.saveFailure = const BridgeError(
          kind: BridgeErrorKind.core,
          message: 'the disk is read-only',
        );
        final container = await pumpApp(
          tester,
          core,
          start: const LibraryRoute(),
        );
        change(
          container,
          (s) => s.copyWith(
            general: s.general.copyWith(paperSize: PageSizeView.usLetter),
          ),
        );
        await settle(tester);
        expect(
          find.text('The settings could not be saved. the disk is read-only'),
          findsOneWidget,
        );
        expect(settingsOf(container).general.paperSize, PageSizeView.usLetter);
        await closeApp(tester);
      },
    );
  });

  group('automatic backups', () {
    SettingsView automatic(SettingsView settings) => settings.copyWith(
      storage: settings.storage.copyWith(backUpAutomatically: true),
    );

    testWidgets('run at app start when one is due', (tester) async {
      final core = FakeResumeCore();
      core.settings = automatic(core.settings);
      core.backupDue = true;
      await pumpApp(tester, core, start: const LibraryRoute());
      await settle(tester);
      expect(core.library.calls.where((call) => call.startsWith('backUpNow')), [
        'backUpNow /Resume Generator Backups',
      ]);
      await closeApp(tester);
    });

    testWidgets('do not run when none is due or the switch is off', (
      tester,
    ) async {
      final off = FakeResumeCore()..backupDue = true;
      await pumpApp(tester, off, start: const LibraryRoute());
      await settle(tester);
      expect(
        off.library.calls.where((call) => call.startsWith('backUpNow')),
        isEmpty,
      );
      await closeApp(tester);

      final notDue = FakeResumeCore();
      notDue.settings = automatic(notDue.settings);
      await pumpApp(tester, notDue, start: const LibraryRoute());
      await settle(tester);
      expect(
        notDue.library.calls.where((call) => call.startsWith('backUpNow')),
        isEmpty,
      );
      await closeApp(tester);
    });

    testWidgets('are checked every hour while the application runs', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.settings = automatic(core.settings);
      await pumpApp(tester, core, start: const LibraryRoute());
      await settle(tester);
      int backups() => core.library.calls
          .where((call) => call.startsWith('backUpNow'))
          .length;
      expect(backups(), 0);

      core.backupDue = true;
      await tester.pump(backupCheckInterval);
      await settle(tester);
      expect(backups(), 1);
      await closeApp(tester);
    });

    testWidgets('record the time of the backup in the settings', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.settings = automatic(core.settings);
      core.backupDue = true;
      core.library.backupTakenUnixMs = 1700000000000;
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
        overrides: [
          appClockProvider.overrideWithValue(() => DateTime(2026, 11, 30)),
        ],
      );
      await settle(tester);
      expect(settingsOf(container).storage.lastBackupUnixMs, 1700000000000);
      await closeApp(tester);
    });

    testWidgets('turning the switch on makes one at once when due', (
      tester,
    ) async {
      final core = FakeResumeCore()..backupDue = true;
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      change(container, automatic);
      await settle(tester);
      expect(
        core.library.calls.where((call) => call.startsWith('backUpNow')),
        hasLength(1),
      );
      await closeApp(tester);
    });

    testWidgets(
      'a failed backup is an error toast and the application goes on',
      (tester) async {
        final core = FakeResumeCore();
        core.settings = automatic(core.settings);
        core.backupDue = true;
        core.library.storageFailure = const BridgeError(
          kind: BridgeErrorKind.core,
          message: 'the backup folder is full',
        );
        await pumpApp(tester, core, start: const LibraryRoute());
        await settle(tester);
        expect(
          find.text('The automatic backup failed. the backup folder is full'),
          findsOneWidget,
        );
        await closeApp(tester);
      },
    );
  });
}
