import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'data_folder.dart';

/// What differs between runs of the application: where the data is and what is set up around it.
@immutable
final class AppConfig {
  /// A configuration for [dataFolder].
  const AppConfig({
    required this.dataFolder,
    this.createSample = false,
    this.manageWindow = true,
  });

  /// The configuration of this process: debug builds use the development folder and the sample
  /// resume (the core creates it only when it was built with it).
  factory AppConfig.forThisProcess() => AppConfig(
    dataFolder: DataFolder.resolve(debug: kDebugMode),
    createSample: kDebugMode,
  );

  /// The folder of the library.
  final String dataFolder;

  /// Whether to create the sample resume in an empty library.
  final bool createSample;

  /// Whether the application configures the native window (off in widget tests).
  final bool manageWindow;
}

/// The configuration of the running application; the entry point overrides it.
final appConfigProvider = Provider<AppConfig>(
  (ref) => throw UnimplementedError('appConfigProvider needs an override'),
);
