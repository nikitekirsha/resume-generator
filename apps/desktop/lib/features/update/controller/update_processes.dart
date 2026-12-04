import 'dart:io';

/// The processes the installation of an update starts; tests replace it.
abstract interface class UpdateProcesses {
  /// Runs [executable] to its end and returns the result.
  Future<ProcessResult> run(String executable, List<String> arguments);

  /// Starts [executable] so that it outlives this process. When [environment] is given it is
  /// the whole environment of the new process.
  Future<void> startDetached(
    String executable,
    List<String> arguments, {
    Map<String, String>? environment,
  });
}

/// [UpdateProcesses] over `dart:io`.
final class SystemUpdateProcesses implements UpdateProcesses {
  /// The processes of this machine.
  const SystemUpdateProcesses();

  @override
  Future<ProcessResult> run(String executable, List<String> arguments) =>
      Process.run(executable, arguments);

  @override
  Future<void> startDetached(
    String executable,
    List<String> arguments, {
    Map<String, String>? environment,
  }) async {
    await Process.start(
      executable,
      arguments,
      mode: ProcessStartMode.detached,
      environment: environment,
      includeParentEnvironment: environment == null,
    );
  }
}
