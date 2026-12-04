import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;

import 'data_folder.dart';

/// What differs between runs of the application: where the data is and what is set up around it.
@immutable
final class AppConfig {
  /// A configuration for [dataFolder].
  const AppConfig({
    required this.dataFolder,
    this.settingsFile,
    this.backupFolder,
    this.createSample = false,
    this.manageWindow = true,
    this.updateFeed,
  });

  /// The configuration of this process: debug builds use the development folder and the sample
  /// resume (the core creates it only when it was built with it).
  factory AppConfig.forThisProcess() => AppConfig(
    dataFolder: DataFolder.resolve(debug: kDebugMode),
    settingsFile: DataFolder.settingsFile(debug: kDebugMode),
    backupFolder: DataFolder.backupFolder(debug: kDebugMode),
    createSample: kDebugMode,
    updateFeed: updateFeedOf(_buildTimeUpdateFeed),
  );

  static const String _buildTimeUpdateFeed = String.fromEnvironment(
    'UPDATE_FEED',
  );

  /// [value] as an update feed, `owner/repository`, or `null` when it is empty or not of that
  /// form.
  static String? updateFeedOf(String value) =>
      RegExp(r'^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$').hasMatch(value)
      ? value
      : null;

  /// The folder of the library unless the settings choose another one.
  final String dataFolder;

  /// The settings file; `null` keeps it in [dataFolder]. It stays where it is when the data
  /// folder moves.
  final String? settingsFile;

  /// The folder automatic backups go to unless the settings choose another one; `null` is a
  /// `Backups` folder next to [dataFolder].
  final String? backupFolder;

  /// Whether to create the sample resume in an empty library.
  final bool createSample;

  /// The path of the settings file.
  String get settingsPath =>
      settingsFile ?? p.join(dataFolder, DataFolder.settingsFileName);

  /// The folder backups go to when the settings name none.
  String get defaultBackupFolder =>
      backupFolder ?? p.join(p.dirname(dataFolder), 'Resume Generator Backups');

  /// Whether the application configures the native window (off in widget tests).
  final bool manageWindow;

  /// The GitHub repository (`owner/repository`) whose releases are the updates, set at build
  /// time with `--dart-define=UPDATE_FEED=owner/repository`; `null` turns update checks off
  /// (debug and local builds).
  final String? updateFeed;
}

/// The configuration of the running application; the entry point overrides it.
final appConfigProvider = Provider<AppConfig>(
  (ref) => throw UnimplementedError('appConfigProvider needs an override'),
);
