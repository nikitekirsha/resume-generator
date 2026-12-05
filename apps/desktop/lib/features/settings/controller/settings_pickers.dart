import 'package:file_selector/file_selector.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

/// Asks the user for a folder or a backup file with the system's panels.
abstract interface class SettingsPicker {
  /// The path of the chosen folder; `null` when the user cancels.
  Future<String?> chooseFolder({String? initialFolder});

  /// The path of the chosen backup ZIP; `null` when the user cancels.
  Future<String?> chooseBackup();
}

/// The native panels through `file_selector`.
final class NativeSettingsPicker implements SettingsPicker {
  /// The system panels.
  const NativeSettingsPicker();

  static XTypeGroup get _backups =>
      XTypeGroup(label: tr('Backup'), extensions: const ['zip']);

  @override
  Future<String?> chooseFolder({String? initialFolder}) =>
      getDirectoryPath(initialDirectory: initialFolder);

  @override
  Future<String?> chooseBackup() async {
    final file = await openFile(acceptedTypeGroups: [_backups]);
    return file?.path;
  }
}

/// The panels the settings go through; tests replace it.
final settingsPickerProvider = Provider<SettingsPicker>(
  (ref) => const NativeSettingsPicker(),
);
