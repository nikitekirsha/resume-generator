import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/update/controller/update_controller.dart';
import 'package:resume_generator/features/update/controller/update_installer.dart';
import 'package:resume_generator/features/update/controller/update_transport.dart';
import 'package:resume_generator/features/update/model/update_state.dart';
import 'package:resume_generator/features/update/model/update_text.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/update.dart';

import 'support/fake_resume_core.dart';
import 'support/fake_update.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

final DateTime _now = DateTime(2026, 12, 5, 9, 12);

void main() {
  group('the texts', () {
    test('a check is dated as today, yesterday or by day', () {
      expect(
        checkedAtText(_now, DateTime(2026, 12, 5, 9, 12)),
        'today at 09:12',
      );
      expect(
        checkedAtText(_now, DateTime(2026, 12, 4, 18, 3)),
        'yesterday at 18:03',
      );
      expect(
        checkedAtText(_now, DateTime(2026, 11, 12, 7, 30)),
        'on Nov 12 at 07:30',
      );
    });

    test('every state has a hint in the voice of the design', () {
      expect(
        updateHint(UpdateUpToDate(DateTime(2026, 12, 5, 9, 12)), _now),
        'You are up to date. Checked today at 09:12.',
      );
      expect(
        updateHint(UpdateAvailable(offer110), _now),
        'Version 1.1.0 is available',
      );
      expect(
        updateHint(UpdateDownloading(offer110, received: 3, total: 8), _now),
        'Downloading version 1.1.0… 37%',
      );
      expect(updateHint(const UpdateIdle(), _now), 'Not checked yet.');
      expect(
        updateHint(
          const UpdateFailed(
            "Couldn't check for updates",
            'GitHub did not answer in time.',
          ),
          _now,
        ),
        "Couldn't check for updates. GitHub did not answer in time.",
      );
    });

    test('the update feed is an owner and a repository', () {
      expect(
        AppConfig.updateFeedOf('nikitekirsha/resume-generator'),
        isNotNull,
      );
      expect(AppConfig.updateFeedOf(''), isNull);
      expect(AppConfig.updateFeedOf('no-slash'), isNull);
      expect(AppConfig.updateFeedOf('a/b/c'), isNull);
    });
  });

  group('the General card', () {
    late FakeUpdateTransport transport;
    late FakeUpdateInstaller installer;
    late FakeResumeCore core;

    setUp(() {
      transport = FakeUpdateTransport();
      installer = FakeUpdateInstaller();
      core = FakeResumeCore();
    });

    Future<void> open(
      WidgetTester tester, {
      String? feed,
      bool checkedRecently = true,
    }) async {
      if (checkedRecently) {
        core.settings = core.settings.copyWith(
          lastUpdateCheckUnixMs: _now
              .subtract(const Duration(hours: 1))
              .millisecondsSinceEpoch,
        );
      }
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
        config: AppConfig(
          dataFolder: '/data',
          manageWindow: false,
          updateFeed: feed,
        ),
        overrides: [
          appClockProvider.overrideWithValue(() => _now),
          updateTransportProvider.overrideWithValue(transport),
          updateInstallerProvider.overrideWithValue(installer),
          updateSystemProvider.overrideWithValue('macos'),
        ],
      );
      await openSettingsPane(tester, container, SettingsPane.general);
    }

    testWidgets('without a feed it shows the version and nothing else', (
      tester,
    ) async {
      await open(tester);
      expect(find.text('$appName $appVersion'), findsOneWidget);
      expect(find.text('Check now'), findsNothing);
      expect(transport.repositories, isEmpty);
      await closeApp(tester);
    });

    testWidgets('a build with a feed checks when the window opens', (
      tester,
    ) async {
      core.updateCheck = UpdateCheckView(
        latestVersion: '1.1.0',
        offer: offer110,
      );
      await open(tester, feed: 'owner/repository', checkedRecently: false);
      await settle(tester);
      expect(find.text('Version 1.1.0 is available'), findsOneWidget);
      expect(find.text('Download'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('with a feed "Check now" says the app is up to date', (
      tester,
    ) async {
      await open(tester, feed: 'owner/repository');
      expect(find.text('Not checked yet.'), findsNothing);
      await tester.tap(find.text('Check now'));
      await settle(tester);
      expect(
        find.text('You are up to date. Checked today at 09:12.'),
        findsOneWidget,
      );
      expect(transport.repositories, ['owner/repository']);
      await closeApp(tester);
    });

    testWidgets(
      'an available version is downloaded and installed from the card',
      (tester) async {
        core.updateCheck = UpdateCheckView(
          latestVersion: '1.1.0',
          offer: offer110,
        );
        await open(tester, feed: 'owner/repository');
        await tester.tap(find.text('Check now'));
        await settle(tester);
        expect(find.text('Version 1.1.0 is available'), findsOneWidget);

        await tester.tap(find.text('Download'));
        await settle(tester);
        expect(find.text('Version 1.1.0 is ready to install.'), findsOneWidget);
        expect(find.text('Restart to update'), findsOneWidget);
        await closeApp(tester);
      },
    );

    testWidgets('a failed check shows the reason and offers to try again', (
      tester,
    ) async {
      transport.release = const UpdateTransportException(
        'GitHub did not answer in time.',
      );
      await open(tester, feed: 'owner/repository');
      await tester.tap(find.text('Check now'));
      await settle(tester);
      expect(
        find.text("Couldn't check for updates. GitHub did not answer in time."),
        findsOneWidget,
      );
      expect(find.text('Try again'), findsOneWidget);
      await closeApp(tester);
    });
  });
}
