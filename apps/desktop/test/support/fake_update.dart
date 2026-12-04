import 'dart:io';

import 'package:resume_generator/features/update/controller/update_installer.dart';
import 'package:resume_generator/features/update/controller/update_processes.dart';
import 'package:resume_generator/features/update/controller/update_transport.dart';
import 'package:resume_generator/src/bridge/api/update.dart';

/// A newer version the fake release offers.
final UpdateOfferView offer110 = UpdateOfferView(
  version: '1.1.0',
  package: ReleaseAssetView(
    name: 'Resume-Generator-1.1.0-macos.dmg',
    url: 'https://example.test/Resume-Generator-1.1.0-macos.dmg',
    size: BigInt.from(8),
  ),
  checksums: ReleaseAssetView(
    name: 'SHA256SUMS',
    url: 'https://example.test/SHA256SUMS',
    size: BigInt.from(100),
  ),
);

/// [UpdateTransport] answering from memory.
final class FakeUpdateTransport implements UpdateTransport {
  /// What the latest release request answers; an exception set here is thrown.
  Object release = '{}';

  /// The file contents a download writes; an exception set here is thrown.
  Object package = 'package';

  /// What the checksum request answers.
  String checksums = 'hash  Resume-Generator-1.1.0-macos.dmg\n';

  /// The repositories asked for their latest release.
  final List<String> repositories = [];

  /// The addresses downloaded or read.
  final List<Uri> requested = [];

  @override
  Future<String> latestRelease(String repository) async {
    repositories.add(repository);
    final answer = release;
    if (answer is Exception) throw answer;
    return answer as String;
  }

  @override
  Future<String> text(Uri url) async {
    requested.add(url);
    return checksums;
  }

  @override
  Future<void> download(
    Uri url,
    File target, {
    void Function(int received, int? total)? onProgress,
  }) async {
    requested.add(url);
    final content = package;
    if (content is Exception) throw content;
    final bytes = (content as String).codeUnits;
    onProgress?.call(bytes.length ~/ 2, bytes.length);
    target.writeAsBytesSync(bytes);
    onProgress?.call(bytes.length, bytes.length);
  }
}

/// [UpdateInstaller] that records what it was asked to install.
final class FakeUpdateInstaller implements UpdateInstaller {
  /// What installing comes to.
  InstallOutcome outcome = const InstallRestarts();

  /// The packages installed.
  final List<String> installed = [];

  @override
  Future<InstallOutcome> install(String packagePath) async {
    installed.add(packagePath);
    return outcome;
  }
}

/// A started process.
typedef StartedProcess = ({
  String executable,
  List<String> arguments,
  Map<String, String>? environment,
});

/// [UpdateProcesses] that records its calls and succeeds, creating what the real programs would
/// leave behind: `hdiutil attach` makes an application in the mount point, `ditto` its copy.
final class FakeUpdateProcesses implements UpdateProcesses {
  /// The programs run to their end, with their arguments.
  final List<List<String>> runs = [];

  /// The programs started detached.
  final List<StartedProcess> started = [];

  /// Programs whose run fails with status 1.
  final Set<String> failing = {};

  @override
  Future<ProcessResult> run(String executable, List<String> arguments) async {
    runs.add([executable, ...arguments]);
    if (failing.contains(executable)) return ProcessResult(0, 1, '', 'failed');
    if (executable == 'hdiutil' && arguments.first == 'attach') {
      Directory(
        '${arguments[arguments.indexOf('-mountpoint') + 1]}/Resume Generator.app',
      ).createSync(recursive: true);
    }
    if (executable == 'ditto') Directory(arguments.last).createSync();
    return ProcessResult(0, 0, '', '');
  }

  @override
  Future<void> startDetached(
    String executable,
    List<String> arguments, {
    Map<String, String>? environment,
  }) async {
    started.add((
      executable: executable,
      arguments: arguments,
      environment: environment,
    ));
  }
}
