import 'package:rg_ui/rg_ui.dart';
import 'package:resume_generator/app/app_version.dart';
import 'package:resume_generator/features/settings/model/storage_text.dart';
import 'package:resume_generator/features/update/model/update_state.dart';

/// "today at 09:12", "yesterday at 09:12" or "on Nov 12 at 09:12": when a check finished.
String checkedAtText(DateTime now, DateTime checked) {
  final time = clockText(checked);
  return switch (daysBefore(now, checked)) {
    0 => tr('today at {time}', {'time': time}),
    1 => tr('yesterday at {time}', {'time': time}),
    _ => tr('on {date} at {time}', {
      'date': monthDayText(checked),
      'time': time,
    }),
  };
}

/// The title line of the Updates card.
String updateTitle() => '$appName $appVersion';

/// The hint line under the title for [state]; [now] makes "today" and "yesterday".
String updateHint(UpdateState state, DateTime now) => switch (state) {
  UpdateIdle(:final checkedAt) =>
    checkedAt == null
        ? tr('Not checked yet.')
        : tr('Last checked {when}.', {'when': checkedAtText(now, checkedAt)}),
  UpdateChecking() => tr('Checking for updates...'),
  UpdateUpToDate(:final checkedAt) => tr(
    'You are up to date. Checked {when}.',
    {'when': checkedAtText(now, checkedAt)},
  ),
  UpdateNoReleases(:final checkedAt) => tr(
    'No releases found. Checked {when}.',
    {'when': checkedAtText(now, checkedAt)},
  ),
  UpdateAvailable(:final offer) => tr('Version {version} is available', {
    'version': offer.version,
  }),
  UpdateDownloading(:final offer, :final fraction) =>
    fraction == null
        ? tr('Downloading version {version}...', {'version': offer.version})
        : tr('Downloading version {version}... {percent}%', {
            'version': offer.version,
            'percent': (fraction * 100).floor(),
          }),
  UpdateReady(:final offer) => tr('Version {version} is ready to install.', {
    'version': offer.version,
  }),
  UpdateInstalling(:final offer) => tr('Installing version {version}...', {
    'version': offer.version,
  }),
  UpdateInstallByHand(:final instructions) => instructions,
  UpdateFailed(:final summary, :final reason) => '$summary. $reason',
};

/// The label of the card's button for [state], or `null` when it has none.
String? updateButtonLabel(UpdateState state) => switch (state) {
  UpdateIdle() ||
  UpdateUpToDate() ||
  UpdateNoReleases() ||
  UpdateInstallByHand() => tr('Check now'),
  UpdateAvailable() => tr('Download'),
  UpdateReady() => tr('Restart to update'),
  UpdateFailed() => tr('Try again'),
  UpdateChecking() || UpdateDownloading() || UpdateInstalling() => null,
};
