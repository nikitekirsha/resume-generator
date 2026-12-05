import 'package:rg_ui/rg_ui.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The file kinds the importer reads, by extension.
const List<String> importExtensions = [
  'pdf',
  'docx',
  'txt',
  'md',
  'zip',
  'json',
];

/// Asks which file to import: the system's open panel.
abstract interface class ResumeFilePicker {
  /// The path of the chosen file; `null` when the user cancels.
  Future<String?> choose();
}

/// The native open panel through `file_selector`, limited to [importExtensions].
final class NativeResumeFilePicker implements ResumeFilePicker {
  /// The system panel.
  const NativeResumeFilePicker();

  static XTypeGroup get _resumes =>
      XTypeGroup(label: tr('Resume'), extensions: importExtensions);

  @override
  Future<String?> choose() async {
    final file = await openFile(acceptedTypeGroups: [_resumes]);
    return file?.path;
  }
}

/// The panel "Choose file..." goes through; tests replace it.
final resumeFilePickerProvider = Provider<ResumeFilePicker>(
  (ref) => const NativeResumeFilePicker(),
);
