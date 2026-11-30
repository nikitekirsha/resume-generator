import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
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
  Timer? _autosave;
  bool _tickQueued = false;

  @override
  Future<EditorState> build() async {
    final config = ref.read(appConfigProvider);
    final core = ref.read(resumeCoreProvider);
    ref.onDispose(() => _autosave?.cancel());

    final library = await core.openLibrary(config.dataFolder);
    if (config.createSample) await library.createSampleIfEmpty();
    final entries = await library.list();
    final first = entries.where((entry) => !entry.damaged).firstOrNull;
    final id = first?.id;
    if (first == null || id == null) throw const NoResumeToOpen();

    final session = await library.openSession(id);
    final outlines = GlyphOutlineCache(core.glyphOutlines);
    final snapshot = await _readPage(session, outlines);
    final loaded = EditorState(
      session: session,
      resumeName: first.name,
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

  /// Sets a text shared by every version; [field] is `<node id>.<field>`.
  Future<void> setSharedText(String field, String value) =>
      _edit((session) => session.setSharedText(field, value));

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

  /// Writes the PDF of the open version into the `exports` folder of the data folder.
  ///
  /// A check that blocks the export is a result, not an exception.
  Future<ExportOutcome> exportPdf() async {
    final folder = p.join(ref.read(appConfigProvider).dataFolder, 'exports');
    late ExportOutcome outcome;
    await _exclusive(() async {
      final current = _current;
      if (current == null) {
        outcome = const ExportBlocked('There is no resume to export.');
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

  Future<void> _edit(Future<ChangeView> Function(CoreSession) intent) =>
      _exclusive(() async {
        final current = _current;
        if (current == null) return;
        final change = await intent(current.session);
        final page = change.documentChanged || change.selectionChanged
            ? await _readPage(current.session, current.outlines)
            : null;
        final next = current
            .copyWith(
              scene: page?.scene,
              revision: page?.revision,
              views: await EditorViews.read(current.session),
            )
            .withHistory(
              undoLabel: change.undoLabel,
              redoLabel: change.redoLabel,
            );
        _publish(next);
      });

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
