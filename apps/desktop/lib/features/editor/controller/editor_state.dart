import 'package:flutter/foundation.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';

/// What the editor shows of the open resume.
@immutable
final class EditorState {
  /// A state of the open [session].
  const EditorState({
    required this.session,
    required this.resumeName,
    required this.scene,
    required this.outlines,
    required this.revision,
    required this.status,
    required this.outline,
    this.undoLabel,
    this.redoLabel,
  });

  /// The open resume in the core.
  final CoreSession session;

  /// Title of the resume in the library.
  final String resumeName;

  /// The laid-out pages of the open version.
  final SceneDocument scene;

  /// The glyph outlines of [scene]; the same object for the life of the session.
  final GlyphOutlineCache outlines;

  /// The document revision [scene] was laid out for.
  final int revision;

  /// Save status, pages, words and screening score.
  final StatusBarView status;

  /// The sections and versions.
  final OutlineView outline;

  /// Label of the step undo would revert, if any.
  final String? undoLabel;

  /// Label of the step redo would reapply, if any.
  final String? redoLabel;

  /// This state with the page, status or outline replaced.
  EditorState copyWith({
    SceneDocument? scene,
    int? revision,
    StatusBarView? status,
    OutlineView? outline,
  }) => EditorState(
    session: session,
    resumeName: resumeName,
    scene: scene ?? this.scene,
    outlines: outlines,
    revision: revision ?? this.revision,
    status: status ?? this.status,
    outline: outline ?? this.outline,
    undoLabel: undoLabel,
    redoLabel: redoLabel,
  );

  /// This state with the labels of the undo and redo steps replaced; `null` means none.
  EditorState withHistory({String? undoLabel, String? redoLabel}) =>
      EditorState(
        session: session,
        resumeName: resumeName,
        scene: scene,
        outlines: outlines,
        revision: revision,
        status: status,
        outline: outline,
        undoLabel: undoLabel,
        redoLabel: redoLabel,
      );
}

/// The library has nothing to open.
final class NoResumeToOpen implements Exception {
  /// Creates the exception.
  const NoResumeToOpen();

  @override
  String toString() => 'There is no resume in the library yet.';
}
