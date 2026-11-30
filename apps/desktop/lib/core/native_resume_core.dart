import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart' as bridge;
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart' as inspector;
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/session.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:resume_generator/src/bridge/frb_generated.dart';

import 'resume_core.dart';

/// [ResumeCore] over the native library through the generated bindings.
final class NativeResumeCore implements ResumeCore {
  NativeResumeCore._();

  static Future<NativeResumeCore>? _loading;

  /// Loads the native library (once per process) and returns the core.
  static Future<NativeResumeCore> load() => _loading ??= _init();

  static Future<NativeResumeCore> _init() async {
    await RustLib.init();
    return NativeResumeCore._();
  }

  @override
  Future<CoreLibrary> openLibrary(String folder) async =>
      _NativeLibrary(await Library.open(folder: folder));

  @override
  Future<List<GlyphOutline>> glyphOutlines(List<GlyphRequest> requests) =>
      bridge.glyphOutlines(requests: requests);

  @override
  Future<List<ThemeOption>> builtInThemes() => inspector.builtInThemes();

  @override
  Future<List<String>> bundledFonts() => inspector.bundledFonts();
}

final class _NativeLibrary implements CoreLibrary {
  const _NativeLibrary(this._library);

  final Library _library;

  @override
  Future<List<LibraryEntry>> list() => _library.list();

  @override
  Future<String?> createSampleIfEmpty() => _library.createSampleIfEmpty();

  @override
  Future<CoreSession> openSession(String resumeId) async =>
      _NativeSession(await _library.openSession(resumeId: resumeId));
}

final class _NativeSession implements CoreSession {
  const _NativeSession(this._session);

  final ResumeSession _session;

  @override
  Future<PageSnapshot> page() => _session.page();

  @override
  Future<OutlineView> outline() => _session.outline();

  @override
  Future<StatusBarView> statusBar() => _session.statusBar();

  @override
  Future<CheckSummary> checkSummary() => _session.checkSummary();

  @override
  Future<ChangeView> selectVersion(String versionId) =>
      _session.selectVersion(versionId: versionId);

  @override
  Future<ChangeView> setText(String field, String value, {required bool own}) =>
      _session.setText(field: field, value: value, own: own);

  @override
  Future<ChangeView> insertBullet(
    String anchor,
    BulletPlacementView placement,
    String text,
  ) => _session.insertBullet(anchor: anchor, placement: placement, text: text);

  @override
  Future<ChangeView> splitBullet(
    String bullet, {
    required String before,
    required String after,
    required bool own,
  }) => _session.splitBullet(
    bullet: bullet,
    before: before,
    after: after,
    own: own,
  );

  @override
  Future<ChangeView> pasteIntoBullet(
    String bullet, {
    required String before,
    required String pasted,
    required String after,
    required bool own,
  }) => _session.pasteIntoBullet(
    bullet: bullet,
    before: before,
    pasted: pasted,
    after: after,
    own: own,
  );

  @override
  Future<ChangeView> removeNode(String nodeId) =>
      _session.removeNode(nodeId: nodeId);

  @override
  TextHitView? hitTest(int page, double x, double y) =>
      _session.hitTest(page: page, x: x, y: y);

  @override
  PageRectView? caretRect(TextTargetView target, int offset) =>
      _session.caretRect(target: target, offset: offset);

  @override
  List<PageRectView> selectionRects(
    TextTargetView target,
    int start,
    int end,
  ) => _session.selectionRects(target: target, start: start, end: end);

  @override
  EditableFieldView? editableField(String field) =>
      _session.editableField(field: field);

  @override
  void setEditingField(String? field) => _session.setEditingField(field: field);

  @override
  Future<ChangeView> setIncluded(String nodeId, {required bool included}) =>
      _session.setIncluded(nodeId: nodeId, included: included);

  @override
  Future<ChangeView> moveUp(String nodeId) => _session.moveUp(nodeId: nodeId);

  @override
  Future<ChangeView> moveDown(String nodeId) =>
      _session.moveDown(nodeId: nodeId);

  @override
  Future<ChangeView> undo() => _session.undo();

  @override
  Future<ChangeView> redo() => _session.redo();

  @override
  Future<FlushOutcome> flushIfDue() => _session.flushIfDue();

  @override
  Future<SaveStatusView> saveStatus() => _session.saveStatus();

  @override
  Future<CheckReportView> checkReport() => _session.checkReport();

  @override
  Future<DesignView> design() => _session.design();

  @override
  Future<ChangeView> setDesign(DesignPatchView patch) =>
      _session.setDesign(patch: patch);

  @override
  Future<LanguagesView> languages() => _session.languages();

  @override
  Future<ChangeView> selectLanguage(String language) =>
      _session.selectLanguage(language: language);

  @override
  Future<UntranslatedView?> untranslated() => _session.untranslated();

  @override
  Future<IncludedTreeView> includedTree() => _session.includedTree();

  @override
  Future<String> jobText() => _session.jobText();

  @override
  Future<ChangeView> setJobText(String text) => _session.setJobText(text: text);

  @override
  Future<KeywordMatchView?> keywordMatch() => _session.keywordMatch();

  @override
  Future<ExportedPdfView> exportPdf(String folder) =>
      _session.exportPdf(folder: folder);
}
