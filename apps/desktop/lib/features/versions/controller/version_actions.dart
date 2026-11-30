import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';

/// What the New version dialog asked for.
final class NewVersionRequest {
  /// A version called [name] that starts as [start].
  const NewVersionRequest({
    required this.name,
    required this.start,
    this.like,
    this.jobText,
  });

  /// The version's name.
  final String name;

  /// What it starts from.
  final VersionStartView start;

  /// The version to copy when [start] is [VersionStartView.like].
  final String? like;

  /// The job post; `null` or empty for none.
  final String? jobText;
}

/// Versions and the saved states of the open resume, as actions of the editor.
extension VersionActions on EditorController {
  /// Adds a version and opens it.
  Future<void> createVersion(NewVersionRequest request) => edit(
    (session) => session.createVersion(
      name: request.name,
      start: request.start,
      like: request.like,
      jobText: request.jobText?.trim().isEmpty ?? true ? null : request.jobText,
    ),
  );

  /// Copies a version and opens the copy.
  Future<void> duplicateVersion(String versionId) =>
      edit((session) => session.duplicateVersion(versionId));

  /// Deletes a version. The core refuses the last one with an error.
  Future<void> removeVersion(String versionId) =>
      edit((session) => session.removeVersion(versionId));

  /// Renames a version.
  Future<void> renameVersion(String versionId, String name) =>
      edit((session) => session.renameVersion(versionId, name));

  /// Goes back to the saved state [snapshotId] as one undo step.
  Future<void> restoreState(String snapshotId) =>
      edit((session) => session.restoreState(snapshotId));
}
