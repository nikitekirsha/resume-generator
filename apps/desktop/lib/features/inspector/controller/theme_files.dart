import 'package:rg_ui/rg_ui.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Where a theme file is saved to and read from: the system's save and open panels.
abstract interface class ThemeFiles {
  /// Asks where to save a theme file named [suggestedName]; `null` when the user cancels.
  Future<String?> chooseSavePath(String suggestedName);

  /// Asks which theme file to read; `null` when the user cancels.
  Future<String?> chooseOpenPath();
}

/// The native save and open panels through `file_selector`.
final class NativeThemeFiles implements ThemeFiles {
  /// The system panels.
  const NativeThemeFiles();

  static XTypeGroup get _themes =>
      XTypeGroup(label: tr('Resume theme'), extensions: const ['json']);

  @override
  Future<String?> chooseSavePath(String suggestedName) async {
    final location = await getSaveLocation(
      suggestedName: '$suggestedName.json',
      acceptedTypeGroups: [_themes],
      confirmButtonText: tr('Save'),
    );
    return location?.path;
  }

  @override
  Future<String?> chooseOpenPath() async {
    final file = await openFile(acceptedTypeGroups: [_themes]);
    return file?.path;
  }
}

/// The panels theme files go through; tests replace them.
final themeFilesProvider = Provider<ThemeFiles>(
  (ref) => const NativeThemeFiles(),
);
