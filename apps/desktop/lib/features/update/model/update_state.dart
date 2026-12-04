import 'package:flutter/foundation.dart';
import 'package:resume_generator/src/bridge/api/update.dart';

/// Where the application is in finding, downloading and installing an update.
@immutable
sealed class UpdateState {
  const UpdateState();
}

/// Nothing has been checked in this run; [checkedAt] is the last check of an earlier one.
final class UpdateIdle extends UpdateState {
  /// The state of a fresh run.
  const UpdateIdle({this.checkedAt});

  /// When the last check finished, if one did.
  final DateTime? checkedAt;
}

/// Asking GitHub for the latest release.
final class UpdateChecking extends UpdateState {
  /// A check in progress.
  const UpdateChecking();
}

/// The latest release is this version or older.
final class UpdateUpToDate extends UpdateState {
  /// Up to date as of [checkedAt].
  const UpdateUpToDate(this.checkedAt);

  /// When the check finished.
  final DateTime checkedAt;
}

/// The repository has no published release yet.
final class UpdateNoReleases extends UpdateState {
  /// No release found by the check of [checkedAt].
  const UpdateNoReleases(this.checkedAt);

  /// When the check finished.
  final DateTime checkedAt;
}

/// A newer version can be downloaded.
final class UpdateAvailable extends UpdateState {
  /// [offer] can be downloaded.
  const UpdateAvailable(this.offer);

  /// The newer version and its files.
  final UpdateOfferView offer;
}

/// The package is being downloaded.
final class UpdateDownloading extends UpdateState {
  /// [received] of [total] bytes of the package of [offer] have arrived.
  const UpdateDownloading(this.offer, {required this.received, this.total});

  /// The version being downloaded.
  final UpdateOfferView offer;

  /// Bytes downloaded so far.
  final int received;

  /// The size of the package, when known.
  final int? total;

  /// The share downloaded, from 0 to 1; `null` when the size is not known.
  double? get fraction {
    final size = total;
    return size == null || size <= 0 ? null : (received / size).clamp(0, 1);
  }
}

/// The package is downloaded and matches its checksum.
final class UpdateReady extends UpdateState {
  /// The verified package of [offer] is the file at [path].
  const UpdateReady(this.offer, this.path);

  /// The version downloaded.
  final UpdateOfferView offer;

  /// The downloaded file.
  final String path;
}

/// The package is being put in place; the application restarts when it is done.
final class UpdateInstalling extends UpdateState {
  /// Installing [offer].
  const UpdateInstalling(this.offer);

  /// The version being installed.
  final UpdateOfferView offer;
}

/// The package cannot be installed by the application; the file was opened instead.
final class UpdateInstallByHand extends UpdateState {
  /// [instructions] say what to do with the opened file of [offer].
  const UpdateInstallByHand(this.offer, this.instructions);

  /// The version downloaded.
  final UpdateOfferView offer;

  /// What the person has to do.
  final String instructions;
}

/// A step failed.
final class UpdateFailed extends UpdateState {
  /// [summary] says what could not be done and [reason] why; [offer] is set when the failed
  /// step belongs to that version's download, so that trying again downloads it again.
  const UpdateFailed(this.summary, this.reason, {this.offer});

  /// "Couldn't check for updates".
  final String summary;

  /// What went wrong.
  final String reason;

  /// The version whose download failed.
  final UpdateOfferView? offer;
}
