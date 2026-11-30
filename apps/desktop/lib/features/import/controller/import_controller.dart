import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/import.dart';

import '../model/import_stage.dart';
import 'resume_file_picker.dart';

/// Which screen of the import is showing, and the steps between them.
final importFlowProvider = NotifierProvider<ImportFlow, ImportStage>(
  ImportFlow.new,
);

/// Controller behind [importFlowProvider].
///
/// Reading a source goes through the core, which saves the draft as a pending import; the
/// review settles its doubts one by one and "Create resume" turns it into a resume that opens in
/// the editor. "Cancel" on a draft that was just read throws it away; a draft opened from the
/// library stays there as "needs review".
class ImportFlow extends Notifier<ImportStage> {
  int _reading = 0;

  @override
  ImportStage build() => const ImportDropStage();

  Future<CoreLibrary> get _library => ref.read(libraryProvider.future);

  void _show(ImportStage stage) {
    state = stage;
    unawaited(ref.read(navigationProvider).showImport());
  }

  /// Shows the screen where a file is dropped or chosen.
  void showDrop() => _show(const ImportDropStage());

  /// Shows the LinkedIn data screen.
  void showLinkedIn() => _show(const ImportDropStage(linkedIn: true));

  /// Shows the paste box.
  void showPaste() => _show(const ImportPasteStage());

  /// Asks for a file with the system's open panel and reads it.
  Future<void> chooseFile() async {
    final path = await ref.read(resumeFilePickerProvider).choose();
    if (path != null) await readFile(path);
  }

  /// Reads the file at [path].
  Future<void> readFile(String path) async =>
      _read(p.basename(path), (library) => library.readImportFile(path));

  /// Reads pasted [text].
  Future<void> readText(String text) async =>
      _read('Pasted text', (library) => library.readImportText(text));

  Future<void> _read(
    String source,
    Stream<ImportEventView> Function(CoreLibrary library) start,
  ) async {
    final token = ++_reading;
    _show(ImportReadingStage(source: source));
    final library = await _library;
    await for (final event in start(library)) {
      if (!ref.mounted) return;
      final progress = event.progress;
      final finished = event.finished;
      final failure = event.failure;
      if (token != _reading) {
        // Cancelled while reading: the draft the core saved is not wanted.
        if (finished != null) await library.discardImport(finished.id);
        continue;
      }
      if (progress != null) {
        final stage = state;
        if (stage is ImportReadingStage) {
          state = stage.withProgress(progress);
        }
      } else if (finished != null) {
        final text = await library.pendingImportText(finished.id);
        if (token != _reading || !ref.mounted) return;
        state = ImportReviewStage(
          pending: finished,
          originalText: text,
          fromLibrary: false,
        );
      } else if (failure != null) {
        state = ImportFailedStage(source: source, error: failure);
      }
    }
  }

  /// Opens the review of a pending import from the library.
  Future<void> openPending(String id) async {
    final library = await _library;
    final pending = await library.pendingImport(id);
    final text = await library.pendingImportText(id);
    _show(
      ImportReviewStage(
        pending: pending,
        originalText: text,
        fromLibrary: true,
      ),
    );
  }

  ImportReviewStage? get _review {
    final stage = state;
    return stage is ImportReviewStage ? stage : null;
  }

  /// Accepts what the importer proposes for [doubt].
  Future<void> confirmDoubt(int doubt) =>
      _settle((library, id) => library.confirmDoubt(id, doubt));

  /// Settles a doubt about dates with the dates typed as text.
  Future<void> resolveDates(
    int doubt, {
    required String start,
    required String end,
  }) => _settle(
    (library, id) =>
        library.resolveDoubtDates(id, doubt, start: start, end: end),
  );

  /// Settles a doubt about a missing text with what was typed.
  Future<void> resolveText(int doubt, String value) =>
      _settle((library, id) => library.resolveDoubtText(id, doubt, value));

  /// Drops the [index]-th group of the grouping proposed for [doubt].
  Future<void> removeGroup(int doubt, int index) =>
      _settle((library, id) => library.removeProposedGroup(id, doubt, index));

  /// Accepts a doubt as it is: a proposed grouping is dropped, a date stays as read.
  Future<void> dismissDoubt(int doubt) =>
      _settle((library, id) => library.dismissDoubt(id, doubt));

  Future<void> _settle(
    Future<PendingImportView> Function(CoreLibrary library, String id) action,
  ) async {
    final review = _review;
    if (review == null) return;
    try {
      final pending = await action(await _library, review.pending.id);
      final now = _review;
      if (now != null) {
        state = now.copyWith(pending: pending, clearProblem: true);
      }
    } on BridgeError catch (error) {
      final now = _review;
      if (now != null) state = now.copyWith(problem: error.message);
    }
  }

  /// Creates the resume from the draft and opens it in the editor.
  Future<void> create() async {
    final review = _review;
    if (review == null || review.creating) return;
    state = review.copyWith(creating: true, clearProblem: true);
    try {
      final id = await (await _library).createFromImport(review.pending.id);
      await ref.read(navigationProvider).openResume(id);
      state = const ImportDropStage();
    } on BridgeError catch (error) {
      final now = _review;
      if (now != null) {
        state = now.copyWith(problem: error.message, creating: false);
      }
    }
  }

  /// Leaves the import for the library. A draft that was just read is thrown away; one opened
  /// from the library stays there; a source still being read is dropped when it finishes.
  Future<void> cancel() async {
    final stage = state;
    _reading++;
    if (stage is ImportReviewStage && !stage.fromLibrary) {
      try {
        await (await _library).discardImport(stage.pending.id);
      } on BridgeError {
        // The draft stays in the library as "needs review"; nothing else to do.
      }
    }
    await ref.read(navigationProvider).showLibrary();
    if (ref.mounted) state = const ImportDropStage();
  }
}
