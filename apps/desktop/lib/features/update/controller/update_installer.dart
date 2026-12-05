import 'package:rg_ui/rg_ui.dart';

import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;

import 'update_processes.dart';

/// What installing a downloaded package came to.
sealed class InstallOutcome {
  const InstallOutcome();
}

/// The new version is being put in place and starts by itself: the application has to quit
/// now.
final class InstallRestarts extends InstallOutcome {
  /// The outcome "quit now, the new version starts".
  const InstallRestarts();
}

/// The package cannot be installed by the application. The file (or its folder) was opened and
/// [instructions] say what is left to do.
final class InstallByHand extends InstallOutcome {
  /// An installation left to the person.
  const InstallByHand(this.instructions);

  /// What to do, as a sentence for the card.
  final String instructions;
}

/// Puts a downloaded and verified package in place of the running application.
abstract interface class UpdateInstaller {
  /// Installs the package at [packagePath]. It never throws for a package it merely cannot
  /// install automatically; it opens the file and says what to do ([InstallByHand]).
  Future<InstallOutcome> install(String packagePath);
}

/// The installer of this operating system.
///
/// - macOS replaces the application bundle by the one in the disk image, once this process has
///   quit, when the bundle's folder is writable; otherwise the image is opened.
/// - Windows runs the Inno Setup installer silently, for the current user, which closes this
///   process and starts the new version; a portable copy only opens the installer.
/// - Linux replaces the running AppImage (`$APPIMAGE`) and starts it; without one the new file
///   is made executable and its folder is opened.
final class PlatformUpdateInstaller implements UpdateInstaller {
  /// An installer for [operatingSystem] (`macos`, `windows` or `linux`) of the application
  /// whose executable is [executable] and whose process id is [processId], started with
  /// [environment].
  PlatformUpdateInstaller({
    required this.operatingSystem,
    required this.executable,
    required this.processId,
    required this.environment,
    this.processes = const SystemUpdateProcesses(),
  });

  /// `macos`, `windows` or `linux`.
  final String operatingSystem;

  /// The running application's executable.
  final String executable;

  /// The id of this process, which the macOS helper waits for.
  final int processId;

  /// The environment of this process.
  final Map<String, String> environment;

  /// What runs other programs.
  final UpdateProcesses processes;

  @override
  Future<InstallOutcome> install(String packagePath) =>
      switch (operatingSystem) {
        'macos' => _installOnMacos(packagePath),
        'windows' => _installOnWindows(packagePath),
        _ => _installOnLinux(packagePath),
      };

  // macOS ---------------------------------------------------------------------------------

  /// The `.app` folder that holds [executable], or `null` outside a bundle.
  String? get _bundle {
    for (
      var path = executable;
      p.dirname(path) != path;
      path = p.dirname(path)
    ) {
      if (path.endsWith('.app')) return path;
    }
    return null;
  }

  Future<InstallOutcome> _installOnMacos(String image) async {
    final bundle = _bundle;
    if (bundle == null || !_writable(p.dirname(bundle))) {
      await processes.run('open', [image]);
      return InstallByHand(
        tr(
          'The disk image was opened. Drag Resume Generator to Applications to update.',
        ),
      );
    }
    final mount = Directory(p.join(p.dirname(image), 'mounted'))
      ..createSync(recursive: true);
    final staging = '${p.dirname(bundle)}/.${p.basename(bundle)}.update';
    try {
      await _succeed('hdiutil', [
        'attach',
        '-nobrowse',
        '-readonly',
        '-mountpoint',
        mount.path,
        image,
      ]);
      try {
        final app = mount
            .listSync()
            .whereType<Directory>()
            .where((entry) => entry.path.endsWith('.app'))
            .firstOrNull;
        if (app == null) throw _InstallStepFailed(tr('no application in it'));
        if (Directory(staging).existsSync()) {
          Directory(staging).deleteSync(recursive: true);
        }
        await _succeed('ditto', [app.path, staging]);
      } finally {
        await processes.run('hdiutil', ['detach', mount.path]);
      }
    } on _InstallStepFailed catch (failure) {
      await processes.run('open', [image]);
      return InstallByHand(
        tr(
          'The update could not be installed automatically ({reason}). '
          'The disk image was opened. Drag Resume Generator to Applications.',
          {'reason': failure.reason},
        ),
      );
    }
    await processes.startDetached('/bin/sh', [
      '-c',
      _swapScript,
      'sh',
      '$processId',
      bundle,
      staging,
    ]);
    return const InstallRestarts();
  }

  /// Waits for this process to end, swaps the bundles, puts the old one back if that fails and
  /// opens the new one. `$1` is the process id, `$2` the installed bundle, `$3` the new one.
  static const String _swapScript = r'''
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
if mv "$2" "$2.old" && mv "$3" "$2"; then
  rm -rf "$2.old"
else
  [ -e "$2.old" ] && [ ! -e "$2" ] && mv "$2.old" "$2"
fi
xattr -dr com.apple.quarantine "$2" 2>/dev/null
open "$2"
''';

  Future<void> _succeed(String program, List<String> arguments) async {
    final ProcessResult result;
    try {
      result = await processes.run(program, arguments);
    } on ProcessException catch (error) {
      throw _InstallStepFailed(error.message);
    }
    if (result.exitCode != 0) {
      throw _InstallStepFailed(
        tr('{program} exited with {code}', {
          'program': program,
          'code': result.exitCode,
        }),
      );
    }
  }

  // Windows -------------------------------------------------------------------------------

  Future<InstallOutcome> _installOnWindows(String installer) async {
    final installed = File(p.join(p.dirname(executable), 'unins000.exe'))
        .existsSync();
    if (!installed) {
      await processes.startDetached('cmd', ['/c', 'start', '', installer]);
      return InstallByHand(
        tr(
          'The installer was opened. This copy is portable and stays as it is; '
          'the installer sets up a separate, installed copy.',
        ),
      );
    }
    await processes.startDetached(installer, [
      '/VERYSILENT',
      '/SUPPRESSMSGBOXES',
      '/NORESTART',
      '/CLOSEAPPLICATIONS',
      '/RELAUNCH=1',
    ]);
    return const InstallRestarts();
  }

  // Linux ---------------------------------------------------------------------------------

  /// The environment of the new AppImage: this one without what the running AppImage's
  /// runtime set for itself.
  Map<String, String> get _cleanEnvironment => {
    for (final entry in environment.entries)
      if (!const {'APPIMAGE', 'APPDIR', 'ARGV0', 'OWD'}.contains(entry.key))
        entry.key: entry.value,
  };

  Future<InstallOutcome> _installOnLinux(String package) async {
    await processes.run('chmod', ['755', package]);
    final running = environment['APPIMAGE'];
    if (running == null ||
        !File(running).existsSync() ||
        !_writable(p.dirname(running))) {
      await processes.run('xdg-open', [p.dirname(package)]);
      return InstallByHand(
        tr(
          'The new AppImage is ready in {folder}. Run it, then delete the old one.',
          {'folder': p.dirname(package)},
        ),
      );
    }
    final replacement = '$running.update';
    File(package).copySync(replacement);
    await processes.run('chmod', ['755', replacement]);
    File(replacement).renameSync(running);
    await processes.startDetached(
      running,
      const [],
      environment: _cleanEnvironment,
    );
    return const InstallRestarts();
  }

  /// Whether a file can be created in [folder].
  static bool _writable(String folder) {
    final probe = File(p.join(folder, '.resume-generator-write-test'));
    try {
      probe.writeAsStringSync('');
      probe.deleteSync();
      return true;
    } on FileSystemException {
      return false;
    }
  }
}

final class _InstallStepFailed implements Exception {
  const _InstallStepFailed(this.reason);

  final String reason;
}

/// The installer of this process; tests replace it.
final updateInstallerProvider = Provider<UpdateInstaller>(
  (ref) => PlatformUpdateInstaller(
    operatingSystem: Platform.operatingSystem,
    executable: Platform.resolvedExecutable,
    processId: pid,
    environment: Platform.environment,
  ),
);
