import 'package:rg_ui/rg_ui.dart';

import 'dart:async';
import 'dart:io';
import 'dart:ui' show AppExitType;

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/update/model/update_state.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';

import 'update_installer.dart';
import 'update_transport.dart';

/// How long after a check the next automatic one waits.
const Duration updateCheckInterval = Duration(days: 1);

/// The operating system updates are chosen for (`macos`, `windows` or `linux`); tests replace
/// it.
final updateSystemProvider = Provider<String>(
  (ref) => Platform.operatingSystem,
);

/// The folder downloaded packages are kept in until they are installed; tests replace it.
final updateFolderProvider = Provider<Directory>(
  (ref) =>
      Directory(p.join(Directory.systemTemp.path, 'resume-generator-update')),
);

/// Quits the application once an update has been handed to its installer: leaves the open
/// resume (which saves it) and asks the system to exit. Tests replace it.
final appQuitProvider = Provider<Future<void> Function()>(
  (ref) => () async {
    await ref.read(navigationProvider).showLibrary();
    await ServicesBinding.instance.exitApplication(AppExitType.required);
  },
);

/// Finds, downloads and installs updates from GitHub Releases.
///
/// Only a build with an update feed (`AppConfig.updateFeed`) checks anything. A check, made at
/// launch at most once a day and on "Check now", reads the latest published release; a newer one
/// is offered, downloaded into a temporary folder, verified against the `SHA256SUMS` of the same
/// release and installed when the person restarts. A file whose hash does not match is deleted
/// and never installed.
final updateControllerProvider =
    NotifierProvider<UpdateController, UpdateState>(UpdateController.new);

/// The controller behind [updateControllerProvider].
class UpdateController extends Notifier<UpdateState> {
  @override
  UpdateState build() {
    final millis = ref.read(currentSettingsProvider).lastUpdateCheckUnixMs;
    return UpdateIdle(
      checkedAt: millis == null
          ? null
          : DateTime.fromMillisecondsSinceEpoch(millis.toInt()),
    );
  }

  String? get _feed => ref.read(appConfigProvider).updateFeed;

  bool get _busy =>
      state is UpdateChecking ||
      state is UpdateDownloading ||
      state is UpdateInstalling;

  /// Checks at launch: only when there is a feed and the last check is a day old or more.
  Future<void> checkIfDue() async {
    final state = this.state;
    if (_feed == null || state is! UpdateIdle) return;
    final last = state.checkedAt;
    final now = ref.read(appClockProvider)();
    if (last == null || now.difference(last) >= updateCheckInterval) {
      await checkNow();
    }
  }

  /// Asks GitHub for the latest release and says what it means.
  Future<void> checkNow() async {
    final feed = _feed;
    if (feed == null || _busy) return;
    state = const UpdateChecking();
    try {
      final body = await ref.read(updateTransportProvider).latestRelease(feed);
      final check = ref
          .read(resumeCoreProvider)
          .checkForUpdate(
            currentVersion: appVersion,
            releaseJson: body,
            system: ref.read(updateSystemProvider),
          );
      final checked = _recordCheck();
      final offer = check.offer;
      state = offer == null ? UpdateUpToDate(checked) : UpdateAvailable(offer);
    } on UpdateTransportException catch (error) {
      if (error.notFound) {
        state = UpdateNoReleases(_recordCheck());
      } else {
        state = UpdateFailed(tr("Couldn't check for updates"), error.message);
      }
    } on BridgeError catch (error) {
      state = UpdateFailed(tr("Couldn't check for updates"), error.message);
    }
  }

  /// Downloads the package of the available version and verifies it.
  Future<void> download() async {
    final current = state;
    final offer = switch (current) {
      UpdateAvailable(:final offer) => offer,
      UpdateFailed(:final offer?) => offer,
      _ => null,
    };
    if (offer == null || _busy) return;
    state = UpdateDownloading(
      offer,
      received: 0,
      total: offer.package.size.toInt(),
    );
    final folder = ref.read(updateFolderProvider);
    final file = File(p.join(folder.path, offer.package.name));
    try {
      if (folder.existsSync()) folder.deleteSync(recursive: true);
      folder.createSync(recursive: true);
      final transport = ref.read(updateTransportProvider);
      await transport.download(
        Uri.parse(offer.package.url),
        file,
        onProgress: (received, total) => state = UpdateDownloading(
          offer,
          received: received,
          total: total ?? offer.package.size.toInt(),
        ),
      );
      final sums = await transport.text(Uri.parse(offer.checksums.url));
      await ref
          .read(resumeCoreProvider)
          .verifyUpdatePackage(
            path: file.path,
            checksums: sums,
            packageName: offer.package.name,
          );
      state = UpdateReady(offer, file.path);
    } on UpdateTransportException catch (error) {
      _discard(folder);
      state = UpdateFailed(
        tr("Couldn't download version {version}", {'version': offer.version}),
        error.message,
        offer: offer,
      );
    } on BridgeError catch (error) {
      _discard(folder);
      state = UpdateFailed(
        tr('Version {version} was not installed', {'version': offer.version}),
        tr('{reason} The download was deleted.', {'reason': error.message}),
        offer: offer,
      );
    } on FileSystemException catch (error) {
      _discard(folder);
      state = UpdateFailed(
        tr("Couldn't save version {version}", {'version': offer.version}),
        error.message,
        offer: offer,
      );
    }
  }

  /// Installs the downloaded package and restarts the application.
  Future<void> installAndRestart() async {
    final current = state;
    if (current is! UpdateReady) return;
    state = UpdateInstalling(current.offer);
    try {
      final outcome = await ref
          .read(updateInstallerProvider)
          .install(current.path);
      switch (outcome) {
        case InstallRestarts():
          await ref.read(appQuitProvider)();
        case InstallByHand(:final instructions):
          state = UpdateInstallByHand(current.offer, instructions);
      }
    } on Exception catch (error) {
      state = UpdateFailed(
        tr("Couldn't install version {version}", {
          'version': current.offer.version,
        }),
        '$error',
        offer: current.offer,
      );
    }
  }

  /// Runs the step the card's button stands for.
  Future<void> primaryAction() => switch (state) {
    UpdateAvailable() || UpdateFailed(offer: != null) => download(),
    UpdateReady() => installAndRestart(),
    _ => checkNow(),
  };

  DateTime _recordCheck() {
    final now = ref.read(appClockProvider)();
    ref
        .read(settingsProvider.notifier)
        .change(
          (settings) => settings.copyWith(
            lastUpdateCheckUnixMs: now.millisecondsSinceEpoch,
          ),
        );
    return now;
  }

  void _discard(Directory folder) {
    try {
      if (folder.existsSync()) folder.deleteSync(recursive: true);
    } on FileSystemException {
      // The temporary folder is cleaned by the system in time.
    }
  }
}
