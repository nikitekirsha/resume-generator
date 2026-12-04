import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/update/controller/update_controller.dart';
import 'package:resume_generator/features/update/controller/update_installer.dart';
import 'package:resume_generator/features/update/controller/update_transport.dart';
import 'package:resume_generator/features/update/model/update_state.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/update.dart';

import 'support/fake_resume_core.dart';
import 'support/fake_update.dart';

final DateTime _now = DateTime(2026, 12, 5, 9, 12);

void main() {
  late Directory folder;
  late FakeResumeCore core;
  late FakeUpdateTransport transport;
  late FakeUpdateInstaller installer;
  late int quits;

  setUp(() {
    folder = Directory.systemTemp.createTempSync('rg_update');
    addTearDown(() => folder.deleteSync(recursive: true));
    core = FakeResumeCore();
    transport = FakeUpdateTransport();
    installer = FakeUpdateInstaller();
    quits = 0;
  });

  Future<ProviderContainer> start({
    String? feed = 'owner/repository',
    DateTime? now,
  }) async {
    final container = ProviderContainer(
      overrides: [
        appConfigProvider.overrideWithValue(
          AppConfig(dataFolder: '/data', manageWindow: false, updateFeed: feed),
        ),
        resumeCoreProvider.overrideWithValue(core),
        appClockProvider.overrideWithValue(() => now ?? _now),
        updateTransportProvider.overrideWithValue(transport),
        updateInstallerProvider.overrideWithValue(installer),
        updateSystemProvider.overrideWithValue('macos'),
        updateFolderProvider.overrideWithValue(
          Directory('${folder.path}/updates'),
        ),
        appQuitProvider.overrideWithValue(() async => quits++),
      ],
    );
    addTearDown(container.dispose);
    await container.read(settingsProvider.future);
    return container;
  }

  UpdateState stateOf(ProviderContainer container) =>
      container.read(updateControllerProvider);
  UpdateController controllerOf(ProviderContainer container) =>
      container.read(updateControllerProvider.notifier);

  test(
    'a check asks the feed repository and says the app is up to date',
    () async {
      final container = await start();
      transport.release = '{"tag_name": "v0.1.0"}';
      core.updateCheck = const UpdateCheckView(latestVersion: '0.1.0');

      await controllerOf(container).checkNow();

      expect(transport.repositories, ['owner/repository']);
      expect(core.updateChecks.single.currentVersion, appVersion);
      expect(core.updateChecks.single.system, 'macos');
      expect(core.updateChecks.single.releaseJson, transport.release);
      expect(stateOf(container), isA<UpdateUpToDate>());
      expect((stateOf(container) as UpdateUpToDate).checkedAt, _now);
    },
  );

  test('the time of a finished check is written to the settings', () async {
    final container = await start();

    await controllerOf(container).checkNow();
    await container.read(settingsProvider.notifier).saved;

    expect(
      core.savedSettings.last.lastUpdateCheckUnixMs,
      _now.millisecondsSinceEpoch,
    );
  });

  test('a newer release is offered', () async {
    final container = await start();
    core.updateCheck = UpdateCheckView(latestVersion: '1.1.0', offer: offer110);

    await controllerOf(container).checkNow();

    expect((stateOf(container) as UpdateAvailable).offer, offer110);
  });

  test(
    'a repository without releases is "no releases", not a failure',
    () async {
      final container = await start();
      transport.release = const UpdateTransportException(
        'GitHub has no such release.',
        statusCode: 404,
      );

      await controllerOf(container).checkNow();

      expect(stateOf(container), isA<UpdateNoReleases>());
    },
  );

  test('a failed request is shown with its reason and not recorded', () async {
    final container = await start();
    transport.release = const UpdateTransportException(
      'GitHub could not be reached. Check the internet connection.',
    );

    await controllerOf(container).checkNow();
    await container.read(settingsProvider.notifier).saved;

    final failed = stateOf(container) as UpdateFailed;
    expect(failed.summary, "Couldn't check for updates");
    expect(failed.reason, contains('internet connection'));
    expect(core.savedSettings, isEmpty);
  });

  test(
    'a release the core refuses is a failure with the core\'s reason',
    () async {
      final container = await start();
      core.updateCheck = const BridgeError(
        kind: BridgeErrorKind.core,
        message: 'Version 1.1.0 has no package for macOS',
      );

      await controllerOf(container).checkNow();

      expect(
        (stateOf(container) as UpdateFailed).reason,
        'Version 1.1.0 has no package for macOS',
      );
    },
  );

  test('without a feed nothing is checked', () async {
    final container = await start(feed: null);

    await controllerOf(container).checkNow();
    await controllerOf(container).checkIfDue();

    expect(transport.repositories, isEmpty);
    expect(stateOf(container), isA<UpdateIdle>());
  });

  group('the check at launch', () {
    test('is made when there was none yet', () async {
      final container = await start();

      await controllerOf(container).checkIfDue();

      expect(transport.repositories, hasLength(1));
    });

    test('is skipped when the last check is less than a day old', () async {
      core.settings = core.settings.copyWith(
        lastUpdateCheckUnixMs: _now
            .subtract(const Duration(hours: 23))
            .millisecondsSinceEpoch,
      );
      final container = await start();

      await controllerOf(container).checkIfDue();

      expect(transport.repositories, isEmpty);
      expect(
        (stateOf(container) as UpdateIdle).checkedAt,
        _now.subtract(const Duration(hours: 23)),
      );
    });

    test('is made when the last check is a day old', () async {
      core.settings = core.settings.copyWith(
        lastUpdateCheckUnixMs: _now
            .subtract(const Duration(days: 1))
            .millisecondsSinceEpoch,
      );
      final container = await start();

      await controllerOf(container).checkIfDue();

      expect(transport.repositories, hasLength(1));
    });
  });

  group('downloading', () {
    Future<ProviderContainer> available() async {
      final container = await start();
      core.updateCheck = UpdateCheckView(
        latestVersion: '1.1.0',
        offer: offer110,
      );
      await controllerOf(container).checkNow();
      return container;
    }

    test('keeps a verified package ready in the update folder', () async {
      final container = await available();

      await controllerOf(container).download();

      final ready = stateOf(container) as UpdateReady;
      expect(ready.path, '${folder.path}/updates/${offer110.package.name}');
      expect(File(ready.path).readAsStringSync(), 'package');
      expect(core.verifiedPackages, [ready.path]);
      expect(transport.requested.map((uri) => uri.toString()), [
        offer110.package.url,
        offer110.checksums.url,
      ]);
    });

    test('shows the progress while it runs', () async {
      final container = await available();
      final seen = <UpdateState>[];
      container.listen(updateControllerProvider, (_, next) => seen.add(next));

      await controllerOf(container).download();

      final fractions = seen
          .whereType<UpdateDownloading>()
          .map((state) => state.fraction)
          .toList();
      expect(fractions.first, 0.0);
      expect(fractions.last, 1.0);
      expect(fractions, contains(inExclusiveRange(0.0, 1.0)));
    });

    test(
      'deletes a package whose hash does not match and never offers it',
      () async {
        final container = await available();
        core.updateVerificationFailure = const BridgeError(
          kind: BridgeErrorKind.core,
          message:
              'Resume-Generator-1.1.0-macos.dmg does not match its checksum',
        );

        await controllerOf(container).download();

        final failed = stateOf(container) as UpdateFailed;
        expect(failed.reason, contains('does not match its checksum'));
        expect(failed.offer, offer110);
        expect(Directory('${folder.path}/updates').existsSync(), isFalse);
        await controllerOf(container).installAndRestart();
        expect(installer.installed, isEmpty);
      },
    );

    test('a failed download can be tried again', () async {
      final container = await available();
      transport.package = const UpdateTransportException(
        'The download stopped.',
      );

      await controllerOf(container).download();
      expect(stateOf(container), isA<UpdateFailed>());

      transport.package = 'package';
      await controllerOf(container).primaryAction();
      expect(stateOf(container), isA<UpdateReady>());
    });
  });

  group('installing', () {
    Future<ProviderContainer> ready() async {
      final container = await start();
      core.updateCheck = UpdateCheckView(
        latestVersion: '1.1.0',
        offer: offer110,
      );
      await controllerOf(container).checkNow();
      await controllerOf(container).download();
      return container;
    }

    test(
      'hands the package to the installer and quits when it restarts',
      () async {
        final container = await ready();

        await controllerOf(container).installAndRestart();

        expect(installer.installed, hasLength(1));
        expect(installer.installed.single, endsWith(offer110.package.name));
        expect(quits, 1);
      },
    );

    test(
      'an installation left to the person says what to do and stays open',
      () async {
        final container = await ready();
        installer.outcome = const InstallByHand('The disk image was opened.');

        await controllerOf(container).installAndRestart();

        expect(
          (stateOf(container) as UpdateInstallByHand).instructions,
          'The disk image was opened.',
        );
        expect(quits, 0);
      },
    );

    test('nothing is installed before a package is ready', () async {
      final container = await start();

      await controllerOf(container).installAndRestart();

      expect(installer.installed, isEmpty);
    });
  });
}
