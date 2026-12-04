import 'dart:io';

import 'package:path/path.dart' as p;

/// Where the application keeps its data.
///
/// Release builds use the platform's application-support folder, so the data lives where the
/// system and backup tools expect it. Debug builds use `<repository>/.devdata/` and never the
/// real folder, so development cannot touch or fill a user's library.
abstract final class DataFolder {
  /// Name of the application's folder inside the platform's application-support folder.
  static const String applicationName = 'Resume Generator';

  /// Name of the development folder at the repository root (ignored by git).
  static const String developmentFolder = '.devdata';

  /// Name of the settings file. It is hidden on purpose: the store ignores hidden files and
  /// leaves them behind when the data folder moves, so the settings stay where they are.
  static const String settingsFileName = '.settings.json';

  /// The settings file for this process: in the platform's application-support folder in
  /// release builds and in the development folder in debug builds.
  static String settingsFile({
    required bool debug,
    String? operatingSystem,
    Map<String, String>? environment,
    String? executable,
    String? workingDirectory,
  }) => p.join(
    resolve(
      debug: debug,
      operatingSystem: operatingSystem,
      environment: environment,
      executable: executable,
      workingDirectory: workingDirectory,
    ),
    settingsFileName,
  );

  /// The folder automatic backups go to unless the settings choose another: a sibling of the
  /// data folder in release builds (the backup of a folder must not sit inside it), a
  /// temporary folder in debug builds.
  static String backupFolder({
    required bool debug,
    String? operatingSystem,
    Map<String, String>? environment,
  }) {
    if (debug) {
      return p.join(Directory.systemTemp.path, 'resume-generator-dev-backups');
    }
    final support = applicationSupport(
      operatingSystem ?? Platform.operatingSystem,
      environment ?? Platform.environment,
    );
    return p.join(p.dirname(support), '$applicationName Backups');
  }

  /// The data folder for this process.
  static String resolve({
    required bool debug,
    String? operatingSystem,
    Map<String, String>? environment,
    String? executable,
    String? workingDirectory,
  }) {
    final system = operatingSystem ?? Platform.operatingSystem;
    final env = environment ?? Platform.environment;
    if (debug) {
      final root = findRepositoryRoot([
        executable ?? Platform.resolvedExecutable,
        workingDirectory ?? Directory.current.path,
      ]);
      return root != null
          ? p.join(root, developmentFolder)
          : p.join(Directory.systemTemp.path, 'resume-generator-dev');
    }
    return applicationSupport(system, env);
  }

  /// The platform's application-support folder for the application.
  static String applicationSupport(String system, Map<String, String> env) {
    switch (system) {
      case 'macos':
        return p.join(
          _required(env, 'HOME'),
          'Library',
          'Application Support',
          applicationName,
        );
      case 'windows':
        return p.join(_required(env, 'APPDATA'), applicationName);
      default:
        final dataHome =
            env['XDG_DATA_HOME'] ??
            p.join(_required(env, 'HOME'), '.local', 'share');
        return p.join(dataHome, applicationName);
    }
  }

  /// The repository root above the first of [starts] that lies inside one, or `null`.
  ///
  /// A directory is the root when it has `core/Cargo.toml` and `apps/desktop/pubspec.yaml`.
  static String? findRepositoryRoot(Iterable<String> starts) {
    for (final start in starts) {
      var directory = p.normalize(p.absolute(start));
      while (true) {
        if (_isRoot(directory)) return directory;
        final parent = p.dirname(directory);
        if (parent == directory) break;
        directory = parent;
      }
    }
    return null;
  }

  static bool _isRoot(String directory) =>
      File(p.join(directory, 'core', 'Cargo.toml')).existsSync() &&
      File(p.join(directory, 'apps', 'desktop', 'pubspec.yaml')).existsSync();

  static String _required(Map<String, String> env, String name) {
    final value = env[name];
    if (value == null || value.isEmpty) {
      throw StateError('The environment variable $name is not set.');
    }
    return value;
  }
}
