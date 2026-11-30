import 'package:flutter/foundation.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/import.dart';

/// Which screen of the import the window shows, with what that screen needs.
@immutable
sealed class ImportStage {
  const ImportStage();

  /// The title bar's text: "Import", "Import · Paste text", "Import · alex-morgan-cv.pdf".
  String get title;
}

/// Where a file is dropped or chosen: the general screen or the one for LinkedIn's ZIP.
final class ImportDropStage extends ImportStage {
  /// The drop screen; [linkedIn] shows the steps to get LinkedIn's archive beside it.
  const ImportDropStage({this.linkedIn = false});

  /// Whether this is the "LinkedIn data" screen.
  final bool linkedIn;

  @override
  String get title => linkedIn ? 'Import · LinkedIn data' : 'Import';
}

/// The paste box.
final class ImportPasteStage extends ImportStage {
  /// The paste screen.
  const ImportPasteStage();

  @override
  String get title => 'Import · Paste text';
}

/// A source being read.
final class ImportReadingStage extends ImportStage {
  /// Reading [source] (a file name, or "Pasted text") with the steps reported so far.
  const ImportReadingStage({required this.source, this.steps = const []});

  /// What is read.
  final String source;

  /// The steps the core has reported, in order.
  final List<ImportProgressView> steps;

  @override
  String get title => 'Import · $source';

  /// This stage with [progress] added.
  ImportReadingStage withProgress(ImportProgressView progress) =>
      ImportReadingStage(source: source, steps: [...steps, progress]);

  /// How far [step] is.
  ImportStepState stateOf(ImportStepView step) {
    var state = ImportStepState.waiting;
    for (final progress in steps) {
      if (progress.step != step) continue;
      state = progress.finished
          ? ImportStepState.done
          : ImportStepState.running;
    }
    return state;
  }

  /// The pages of a PDF, once its text layer is read.
  int? get pages => steps
      .where((p) => p.finished && p.step == ImportStepView.readText)
      .map((p) => p.pages)
      .nonNulls
      .firstOrNull;

  /// How much of the work is done, 0 to 1: a finished step counts one, a running step a half.
  double get fraction {
    var done = 0.0;
    for (final step in ImportStepView.values) {
      done += switch (stateOf(step)) {
        ImportStepState.done => 1,
        ImportStepState.running => 0.5,
        ImportStepState.waiting => 0,
      };
    }
    return done / ImportStepView.values.length;
  }
}

/// How far a step of reading is.
enum ImportStepState {
  /// Not started.
  waiting,

  /// Started.
  running,

  /// Finished.
  done,
}

/// A draft the user reviews.
final class ImportReviewStage extends ImportStage {
  /// Reviewing [pending] whose source reads [originalText]; [fromLibrary] when the draft was
  /// opened from its card, so cancelling leaves it in the library.
  const ImportReviewStage({
    required this.pending,
    required this.originalText,
    required this.fromLibrary,
    this.problem,
    this.creating = false,
  });

  /// The draft with its rows and open doubts.
  final PendingImportView pending;

  /// The text of the source, shown on the left.
  final String originalText;

  /// Whether the draft was opened from the library.
  final bool fromLibrary;

  /// What went wrong with the last action, if anything.
  final String? problem;

  /// Whether the resume is being created.
  final bool creating;

  @override
  String get title => 'Import · ${pending.name}';

  /// This stage with the draft, problem or creating flag replaced.
  ImportReviewStage copyWith({
    PendingImportView? pending,
    String? problem,
    bool clearProblem = false,
    bool? creating,
  }) => ImportReviewStage(
    pending: pending ?? this.pending,
    originalText: originalText,
    fromLibrary: fromLibrary,
    problem: clearProblem ? null : (problem ?? this.problem),
    creating: creating ?? this.creating,
  );
}

/// A source that could not be read.
final class ImportFailedStage extends ImportStage {
  /// [source] could not be read, for the reason in [error].
  const ImportFailedStage({required this.source, required this.error});

  /// The file name, or "Pasted text".
  final String source;

  /// Why; its kind says what the screen offers.
  final BridgeError error;

  @override
  String get title => 'Import · $source';
}
