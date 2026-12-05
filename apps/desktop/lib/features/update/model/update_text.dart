import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/features/settings/model/storage_text.dart';
import 'package:resume_generator/features/update/model/update_state.dart';

/// "today at 09:12", "yesterday at 09:12" or "on Nov 12 at 09:12": when a check finished.
String checkedAtText(DateTime now, DateTime checked) =>
    lastBackupText(now, checked)
        .replaceFirst(', ', ' at ')
        .replaceFirstMapped(RegExp(r'^(?!today|yesterday)'), (_) => 'on ');

/// The title line of the Updates card.
String updateTitle() => '$appName $appVersion';

/// The hint line under the title for [state]; [now] makes "today" and "yesterday".
String updateHint(UpdateState state, DateTime now) => switch (state) {
  UpdateIdle(:final checkedAt) =>
    checkedAt == null
        ? 'Not checked yet.'
        : 'Last checked ${checkedAtText(now, checkedAt)}.',
  UpdateChecking() => 'Checking for updates...',
  UpdateUpToDate(:final checkedAt) =>
    'You are up to date. Checked ${checkedAtText(now, checkedAt)}.',
  UpdateNoReleases(:final checkedAt) =>
    'No releases found. Checked ${checkedAtText(now, checkedAt)}.',
  UpdateAvailable(:final offer) => 'Version ${offer.version} is available',
  UpdateDownloading(:final offer, :final fraction) =>
    fraction == null
        ? 'Downloading version ${offer.version}...'
        : 'Downloading version ${offer.version}... ${(fraction * 100).floor()}%',
  UpdateReady(:final offer) => 'Version ${offer.version} is ready to install.',
  UpdateInstalling(:final offer) => 'Installing version ${offer.version}...',
  UpdateInstallByHand(:final instructions) => instructions,
  UpdateFailed(:final summary, :final reason) => "$summary. $reason",
};

/// The label of the card's button for [state], or `null` when it has none.
String? updateButtonLabel(UpdateState state) => switch (state) {
  UpdateIdle() ||
  UpdateUpToDate() ||
  UpdateNoReleases() ||
  UpdateInstallByHand() => 'Check now',
  UpdateAvailable() => 'Download',
  UpdateReady() => 'Restart to update',
  UpdateFailed() => 'Try again',
  UpdateChecking() || UpdateDownloading() || UpdateInstalling() => null,
};
