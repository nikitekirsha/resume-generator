import 'package:rg_ui/rg_ui.dart';

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/settings/controller/export_folder.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';

import 'editor_state.dart';

/// How often the autosave timer asks the core whether a save is due.
const Duration autosaveInterval = Duration(milliseconds: 100);

/// The open resume: loads it, sends intents to the core and keeps the views derived from it.
///
/// Calls to the core run one at a time, in the order they were made, so a timer tick never
/// interleaves with an edit.
final editorControllerProvider =
    AsyncNotifierProvider<EditorController, EditorState>(
      EditorController.new,
      // A library without a resume or a folder that cannot be opened does not fix itself.
      retry: (_, _) => null,
    );

/// Controller behind [editorControllerProvider].
class EditorController extends AsyncNotifier<EditorState> {
  Future<void> _queue = Future<void>.value();
  int _editsWaiting = 0;
  Timer? _autosave;
  bool _tickQueued = false;

  @override
  Future<EditorState> build() async {
    final core = ref.read(resumeCoreProvider);
    ref.onDispose(() => _autosave?.cancel());

    final id = ref.watch(editorResumeIdProvider);
    final changes = ref
        .read(agentEventsProvider)
        .stream
        .where(
          (event) =>
              event.kind == AgentEventKindView.resumeChanged &&
              event.resumeId == id,
        )
        .listen((_) => unawaited(reloadAfterAgent()));
    ref.onDispose(() => unawaited(changes.cancel()));
    if (id == null) throw const NoResumeToOpen();
    final library = await ref.watch(libraryProvider.future);
    final entry = (await library.list())
        .where((entry) => !entry.damaged && entry.id == id)
        .firstOrNull;
    if (entry == null) throw const NoResumeToOpen();

    final session = await library.openSession(id);
    final outlines = GlyphOutlineCache(core.glyphOutlines);
    final snapshot = await _readPage(session, outlines);
    final loaded = EditorState(
      session: session,
      scene: snapshot.scene,
      outlines: outlines,
      revision: snapshot.revision,
      views: await EditorViews.read(session),
      themes: await core.builtInThemes(),
      fonts: await core.bundledFonts(),
    );
    _autosave = Timer.periodic(autosaveInterval, (_) => unawaited(_tick()));
    return loaded;
  }

  /// Hides or shows [nodeId] in the open version.
  Future<void> setIncluded(String nodeId, {required bool included}) =>
      _edit((session) => session.setIncluded(nodeId, included: included));

  /// Moves [nodeId] one place up.
  Future<void> moveUp(String nodeId) =>
      _edit((session) => session.moveUp(nodeId));

  /// Moves [nodeId] one place down.
  Future<void> moveDown(String nodeId) =>
      _edit((session) => session.moveDown(nodeId));

  /// Moves the section [nodeId] in front of the section [before], or to the end.
  Future<void> moveSectionBefore(String nodeId, String? before) =>
      _edit((session) => session.moveBefore(nodeId, before));

  /// Moves the version [versionId] in front of the version [before], or to the end.
  Future<void> moveVersionBefore(String versionId, String? before) =>
      _edit((session) => session.moveVersionBefore(versionId, before));

  /// Runs [intent] on the open resume, one undo step, and shows the page it leads to.
  ///
  /// [focusAfter] names the field the editor will be in once the intent is done (a bullet the
  /// intent created, for example); the core lays the page out with a line kept for it while it
  /// is empty. The page is published as soon as it is laid out; the views derived from it
  /// follow, unless more edits are waiting. With [viewsLater] the views are read after the
  /// call has returned (typing waits for the page, not for the status bar). Returns `null`
  /// when no resume is open.
  Future<ChangeView?> edit(
    Future<ChangeView?> Function(CoreSession session) intent, {
    String? Function(ChangeView change)? focusAfter,
    bool viewsLater = false,
  }) => _edit(intent, focusAfter: focusAfter, viewsLater: viewsLater);

  /// Lays the page out again and shows it, for example after the field being edited changed.
  Future<void> reloadPage() => _exclusive(() async {
    final current = _current;
    if (current == null) return;
    final page = await _readPage(current.session, current.outlines);
    _publish(current.copyWith(scene: page.scene, revision: page.revision));
  });

  /// Reads the page, the views and the undo labels again after something other than this
  /// controller's own intents changed the document: an agent's accepted changes, or its edits
  /// in "apply automatically". Does nothing when the page is already at the document's
  /// revision, so a decision made here and the event that follows it count once.
  Future<void> reloadAfterAgent() => _exclusive(() async {
    final current = _current;
    if (current == null) return;
    final page = await _readPage(current.session, current.outlines);
    if (page.revision == current.revision) return;
    final views = await EditorViews.read(current.session);
    final labels = await current.session.historyLabels();
    _publish(
      current
          .copyWith(scene: page.scene, revision: page.revision, views: views)
          .withHistory(
            undoLabel: labels.undoLabel,
            redoLabel: labels.redoLabel,
          ),
    );
  });

  /// Reads the page, the views and the theme names again after the interface language changed:
  /// the page's hints, the check's findings and the built-in themes are named in it.
  Future<void> reloadForLanguage() => _exclusive(() async {
    final current = _current;
    if (current == null) return;
    final page = await _readPage(current.session, current.outlines);
    final views = await EditorViews.read(current.session);
    final themes = await ref.read(resumeCoreProvider).builtInThemes();
    _publish(
      current.copyWith(
        scene: page.scene,
        revision: page.revision,
        views: views,
        themes: themes,
      ),
    );
  });

  /// Opens another version of the resume.
  Future<void> selectVersion(String versionId) =>
      _edit((session) => session.selectVersion(versionId));

  /// Switches the editing language.
  Future<void> selectLanguage(String language) =>
      _edit((session) => session.selectLanguage(language));

  /// Changes the design of the open version.
  Future<void> setDesign(DesignPatchView patch) =>
      _edit((session) => session.setDesign(patch));

  /// Sets the job post of the open version.
  Future<void> setJobText(String text) =>
      _edit((session) => session.setJobText(text));

  /// Stops counting [keyword] of the job post; undoable.
  Future<void> ignoreKeyword(String keyword) =>
      _edit((session) => session.ignoreKeyword(keyword, ignored: true));

  /// Shows the hidden content that carries [keyword] in the open version.
  Future<void> includeKeyword(String keyword) =>
      _edit((session) => session.includeKeyword(keyword));

  /// "Fit to the job": unticks the bullets without the job's keywords as one undo step and
  /// returns how many it unticked (zero when there was nothing to untick).
  Future<int> fitToJob() async {
    var unticked = 0;
    await _edit((session) async {
      final fitted = await session.fitToJob();
      unticked = fitted.unticked;
      return fitted.change;
    });
    return unticked;
  }

  /// The open version as plain text in reading order: what a parser receives. Empty when no
  /// resume is open.
  Future<String> plainText() async {
    var text = '';
    await _exclusive(() async {
      final current = _current;
      if (current != null) text = await current.session.plainText();
    });
    return text;
  }

  /// Applies Customize panel choices to the open version's theme.
  Future<void> customize(CustomizationPatchView patch) =>
      _edit((session) => session.customize(patch));

  /// Writes the open version's theme to a theme file at [path] named [name].
  Future<void> saveTheme(String path, String name) => _exclusive(() async {
    await _current?.session.saveTheme(path, name);
  });

  /// Reads the theme file at [path] and makes it the open version's theme. A file that is not
  /// a theme comes back as the error's message; `null` means it worked.
  Future<String?> importTheme(String path) async {
    String? failure;
    await _edit((session) async {
      try {
        return await session.importTheme(path);
      } on BridgeError catch (error) {
        failure = error.message;
        return null;
      }
    });
    return failure;
  }

  /// Writes the PDF of the open version into the folder of "Save PDFs to" (the `exports` folder
  /// of the data folder unless the settings choose another).
  ///
  /// A check that blocks the export is a result, not an exception.
  Future<ExportOutcome> exportPdf() async {
    final folder = ref.read(pdfFolderProvider);
    late ExportOutcome outcome;
    await _exclusive(() async {
      final current = _current;
      if (current == null) {
        outcome = ExportBlocked(tr('There is no resume to export.'));
        return;
      }
      try {
        final file = await current.session.exportPdf(folder);
        outcome = ExportDone(fileName: file.fileName, path: file.path);
      } on BridgeError catch (error) {
        outcome = ExportBlocked(error.message);
      }
    });
    return outcome;
  }

  /// Reverts the last undo step.
  Future<void> undo() => _edit((session) => session.undo());

  /// Reapplies the last undone step.
  Future<void> redo() => _edit((session) => session.redo());

  /// Saves the open resume now and stops the autosave timer: the resume is about to be left.
  /// Waits for the calls queued before it.
  Future<void> close() => _exclusive(() async {
    _autosave?.cancel();
    await _current?.session.saveNow();
  });

  /// Keeps the current state in the history ("Saved · Marked with ⌘S").
  Future<void> markState() => _edit((session) async {
    await session.markState();
    return null;
  });

  Future<ChangeView?> _edit(
    Future<ChangeView?> Function(CoreSession) intent, {
    String? Function(ChangeView change)? focusAfter,
    bool viewsLater = false,
  }) async {
    ChangeView? done;
    _editsWaiting++;
    await _exclusive(() async {
      _editsWaiting--;
      final current = _current;
      if (current == null) return;
      final change = await intent(current.session);
      if (change == null) return;
      done = change;
      if (focusAfter != null) {
        current.session.setEditingField(focusAfter(change));
      }
      final page =
          change.documentChanged ||
              change.selectionChanged ||
              focusAfter != null
          ? await _readPage(current.session, current.outlines)
          : null;
      final shown = current
          .copyWith(scene: page?.scene, revision: page?.revision)
          .withHistory(
            undoLabel: change.undoLabel,
            redoLabel: change.redoLabel,
          );
      // The page first: while the user types, the views wait for a pause.
      _publish(shown);
      if (viewsLater) {
        unawaited(_exclusive(_refreshViews));
      } else {
        await _refreshViews();
      }
    });
    return done;
  }

  /// Reads the views of the open resume and shows them, unless another edit is waiting: that
  /// one reads them after it.
  Future<void> _refreshViews() async {
    final current = _current;
    if (current == null || _editsWaiting > 0) return;
    _publish(current.copyWith(views: await EditorViews.read(current.session)));
  }

  Future<void> _tick() async {
    if (_tickQueued) return;
    _tickQueued = true;
    await _exclusive(() async {
      _tickQueued = false;
      final current = _current;
      if (current == null) return;
      await current.session.flushIfDue();
      final status = await current.session.statusBar();
      if (status != current.status) {
        _publish(current.copyWith(views: current.views.withStatus(status)));
      }
    });
  }

  /// The loaded state, or `null` while loading, after a failure or once disposed.
  EditorState? get _current => ref.mounted ? state.value : null;

  void _publish(EditorState next) {
    if (ref.mounted) state = AsyncData(next);
  }

  /// Completes when every call to the core queued so far has finished, including calls queued
  /// while waiting (an undo from the title bar, a design change).
  Future<void> idle() async {
    Future<void> last;
    do {
      last = _queue;
      await last;
    } while (!identical(last, _queue));
  }

  /// Runs [action] after everything queued before it; failures reach the caller only.
  Future<void> _exclusive(Future<void> Function() action) {
    final run = _queue.then((_) => action());
    _queue = run.then((_) {}, onError: (Object _) {});
    return run;
  }

  Future<({SceneDocument scene, int revision})> _readPage(
    CoreSession session,
    GlyphOutlineCache outlines,
  ) async {
    final snapshot = await session.page();
    final scene = SceneDocument.parse(snapshot.sceneJson);
    await outlines.prepare(scene);
    return (scene: scene, revision: snapshot.documentRevision);
  }
}

/// How an export ended.
sealed class ExportOutcome {
  const ExportOutcome();
}

/// The PDF is on disk.
final class ExportDone extends ExportOutcome {
  /// The file written at [path].
  const ExportDone({required this.fileName, required this.path});

  /// The file's name.
  final String fileName;

  /// The full path.
  final String path;
}

/// The check has errors or the file could not be written.
final class ExportBlocked extends ExportOutcome {
  /// Blocked for [message].
  const ExportBlocked(this.message);

  /// Why, for the user.
  final String message;
}
