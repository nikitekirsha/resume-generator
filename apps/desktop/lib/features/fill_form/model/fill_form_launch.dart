import 'package:flutter/foundation.dart';

/// What the Fill a form window is started with: the resume it lists, where the library is, and
/// optionally the version and language the editor had open.
@immutable
final class FillFormLaunch {
  /// A window for [resumeId] in the library at [folder].
  const FillFormLaunch({
    required this.resumeId,
    required this.folder,
    this.versionId,
    this.language,
  });

  /// The resume the window lists.
  final String resumeId;

  /// The data folder the library is read from.
  final String folder;

  /// The version listed first; the resume's first version when `null`.
  final String? versionId;

  /// The language listed; the resume's main language when `null`.
  final String? language;

  /// The command-line arguments that start a window like this.
  List<String> get arguments => [
    fillFormFlag,
    resumeId,
    folderFlag,
    folder,
    if (versionId != null) ...[versionFlag, versionId!],
    if (language != null) ...[languageFlag, language!],
  ];

  /// Opens the Fill a form window for the resume that follows.
  static const String fillFormFlag = '--fill-form';

  /// The data folder that follows.
  static const String folderFlag = '--folder';

  /// The version that follows.
  static const String versionFlag = '--version';

  /// The language that follows.
  static const String languageFlag = '--language';

  @override
  bool operator ==(Object other) =>
      other is FillFormLaunch &&
      other.resumeId == resumeId &&
      other.folder == folder &&
      other.versionId == versionId &&
      other.language == language;

  @override
  int get hashCode => Object.hash(resumeId, folder, versionId, language);
}
