import 'package:flutter/foundation.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';

/// Which window this process shows, read from its command line.
@immutable
sealed class LaunchMode {
  const LaunchMode();

  /// Reads the arguments the process was started with: `--fill-form` (the resume id) and
  /// `--folder` (the data folder), and optionally `--version`, `--language` and
  /// `--interface-language`, start the Fill a form window, anything else the main window. Arguments the application does not know are
  /// skipped, since the system adds some of its own on macOS; a known flag without its value,
  /// or `--fill-form` without `--folder`, is a [LaunchError].
  static LaunchMode parse(List<String> arguments) {
    final values = <String, String>{};
    var i = 0;
    while (i < arguments.length) {
      final flag = arguments[i++];
      if (!_flags.contains(flag)) continue;
      final value = i < arguments.length ? arguments[i++] : '';
      if (value.isEmpty) return LaunchError('$flag needs a value.');
      values[flag] = value;
    }
    final resumeId = values[FillFormLaunch.fillFormFlag];
    if (resumeId == null) return const MainWindowLaunch();
    final folder = values[FillFormLaunch.folderFlag];
    if (folder == null) return const LaunchError('--fill-form needs --folder.');
    return FillFormMode(
      FillFormLaunch(
        resumeId: resumeId,
        folder: folder,
        versionId: values[FillFormLaunch.versionFlag],
        language: values[FillFormLaunch.languageFlag],
        interfaceLanguage: values[FillFormLaunch.interfaceLanguageFlag],
      ),
    );
  }

  static const Set<String> _flags = {
    FillFormLaunch.fillFormFlag,
    FillFormLaunch.folderFlag,
    FillFormLaunch.versionFlag,
    FillFormLaunch.languageFlag,
    FillFormLaunch.interfaceLanguageFlag,
  };
}

/// The application: library, editor, import and settings.
final class MainWindowLaunch extends LaunchMode {
  /// The main window.
  const MainWindowLaunch();
}

/// The small Fill a form window of one resume.
final class FillFormMode extends LaunchMode {
  /// The window described by [launch].
  const FillFormMode(this.launch);

  /// What the window lists and where it reads from.
  final FillFormLaunch launch;
}

/// Arguments of the Fill a form window that cannot be understood; the process says so and
/// exits.
final class LaunchError extends LaunchMode {
  /// An error described by [message].
  const LaunchError(this.message);

  /// What is wrong with the arguments.
  final String message;
}
