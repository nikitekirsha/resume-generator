import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';

import 'fill_form_instances.dart';

/// Starts a process: `Process.start`, replaced in tests.
typedef ProcessStarter =
    Future<Process> Function(
      String executable,
      List<String> arguments, {
      ProcessStartMode mode,
    });

/// What asking for a Fill a form window came to.
enum FillFormOpening {
  /// A new window was started.
  started,

  /// The resume had a window; it came to the front.
  broughtToFront,

  /// The resume has a window that did not come to the front, so nothing was started.
  alreadyOpen,

  /// The window could not be started.
  failed,
}

/// Opens the Fill a form window, which is a second process of this application: Flutter has no
/// stable multi-window API, and a separate process keeps the window always on top and alive
/// while the main window is busy.
///
/// There is one window per resume: when one exists, it is asked to come to the front, and when
/// it cannot be, nothing is started.
final class FillFormLauncher {
  /// A launcher that starts [executable] with [start] and finds open windows through
  /// [instances].
  FillFormLauncher({
    required this.executable,
    required this.instances,
    this._start = Process.start,
  });

  /// The program of this application.
  final String executable;

  /// Which windows are open.
  final FillFormInstances instances;

  final ProcessStarter _start;

  /// Opens the window described by [launch], or brings the resume's window to the front.
  Future<FillFormOpening> open(FillFormLaunch launch) async {
    if (await instances.isOpen(launch.resumeId)) {
      return await instances.ask(launch.resumeId)
          ? FillFormOpening.broughtToFront
          : FillFormOpening.alreadyOpen;
    }
    try {
      await _start(
        executable,
        launch.arguments,
        mode: ProcessStartMode.detached,
      );
      return FillFormOpening.started;
    } on ProcessException {
      return FillFormOpening.failed;
    }
  }
}

/// The launcher of this process.
final fillFormLauncherProvider = Provider<FillFormLauncher>(
  (ref) => FillFormLauncher(
    executable: Platform.resolvedExecutable,
    instances: ref.watch(fillFormInstancesProvider),
  ),
);
