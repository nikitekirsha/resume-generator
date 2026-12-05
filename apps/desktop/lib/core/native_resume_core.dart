import 'dart:typed_data';

import 'package:resume_generator/src/bridge/api/agents.dart' as agents_api;
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart' as bridge;
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/import.dart' as import_api;
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart' as inspector;
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart' as on_page;
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/session.dart';
import 'package:resume_generator/src/bridge/api/settings.dart' as settings_api;
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';
import 'package:resume_generator/src/bridge/api/update.dart' as update_api;
import 'package:resume_generator/src/bridge/api/update.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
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

  @override
  PhoneInputView readPhone(String text, {String? region}) =>
      on_page.readPhone(text: text, region: region);

  @override
  bool isContactValue(ContactInput input) =>
      on_page.isContactValue(input: input);

  @override
  RecognitionView recognizeImportText(String text) =>
      import_api.recognizeImportText(text: text);

  @override
  List<SuggestionView> suggestTerms(String prefix, {int limit = 6}) =>
      on_page.suggestTerms(prefix: prefix, limit: limit);

  @override
  SettingsView defaultSettings() => settings_api.defaultSettings();

  @override
  Future<LoadedSettingsView> loadSettings(String path) =>
      settings_api.loadSettings(path: path);

  @override
  Future<void> saveSettings(String path, SettingsView settings) =>
      settings_api.saveSettings(path: path, settings: settings);

  @override
  bool isBackupDue(SettingsView settings, int nowUnixMs) =>
      settings_api.isBackupDue(settings: settings, nowUnixMs: nowUnixMs);

  @override
  List<PhoneRegionView> phoneRegions() => settings_api.phoneRegions();

  @override
  String setInterfaceLanguage(String tag) =>
      settings_api.setInterfaceLanguage(tag: tag);

  @override
  PageSizeView paperSizeFor(String? region) =>
      settings_api.paperSizeFor(region: region);

  @override
  Future<BridgeCommandView?> agentBridgeCommand({
    required String appExecutable,
    String? developmentFolder,
    required String searchFrom,
  }) => agents_api.agentBridgeCommand(
    appExecutable: appExecutable,
    developmentFolder: developmentFolder,
    searchFrom: searchFrom,
  );

  @override
  UpdateCheckView checkForUpdate({
    required String currentVersion,
    required String releaseJson,
    required String system,
  }) => update_api.checkForUpdate(
    currentVersion: currentVersion,
    releaseJson: releaseJson,
    system: system,
  );

  @override
  Future<void> verifyUpdatePackage({
    required String path,
    required String checksums,
    required String packageName,
  }) => update_api.verifyUpdatePackage(
    path: path,
    checksums: checksums,
    packageName: packageName,
  );
}

final class _NativeFillForm implements CoreFillForm {
  const _NativeFillForm(this._source);

  final FillFormSource _source;

  @override
  Future<String> name() => _source.name();

  @override
  Future<List<FormVersionView>> versions() => _source.versions();

  @override
  Future<FormFieldsView> fields({String? version, String? language}) =>
      _source.fields(version: version, language: language);

  @override
  Future<bool> reloadIfChanged() => _source.reloadIfChanged();
}

final class _NativeLibrary implements CoreLibrary {
  const _NativeLibrary(this._library);

  final Library _library;

  @override
  Future<List<LibraryEntry>> list() => _library.list();

  @override
  Future<String?> createSampleIfEmpty() => _library.createSampleIfEmpty();

  @override
  Future<List<String>> addExamplesIfEmpty() => _library.addExamplesIfEmpty();

  @override
  Future<LibraryListing> listView(LibraryFilterView filter, String query) =>
      _library.listView(filter: filter, query: query);

  @override
  Future<String> createBlank({String name = '', String language = 'en'}) =>
      _library.createBlank(name: name, language: language);

  @override
  Future<String> duplicate(String resumeId) =>
      _library.duplicate(resumeId: resumeId);

  @override
  Future<void> rename(String resumeId, String name) =>
      _library.rename(resumeId: resumeId, name: name);

  @override
  Future<void> setArchived(String resumeId, {required bool archived}) =>
      _library.setArchived(resumeId: resumeId, archived: archived);

  @override
  Future<void> moveToTrash(String resumeId) =>
      _library.moveToTrash(resumeId: resumeId);

  @override
  Future<Uint8List> thumbnail(String resumeId, int width) =>
      _library.thumbnail(resumeId: resumeId, width: width);

  @override
  Future<ExportedPdfView> exportPdf(String resumeId, String folder) =>
      _library.exportPdf(resumeId: resumeId, folder: folder);

  @override
  Future<ExportedFileView> exportJson(String resumeId, String folder) =>
      _library.exportJson(resumeId: resumeId, folder: folder);

  @override
  Stream<ImportEventView> readImportText(String text) =>
      _library.readImportText(text: text);

  @override
  Stream<ImportEventView> readImportFile(String path) =>
      _library.readImportFile(path: path);

  @override
  Future<PendingImportView> pendingImport(String id) =>
      _library.pendingImport(id: id);

  @override
  Future<String> pendingImportText(String id) =>
      _library.pendingImportText(id: id);

  @override
  Future<PendingImportView> confirmDoubt(String id, int doubt) =>
      _library.confirmDoubt(id: id, doubt: doubt);

  @override
  Future<PendingImportView> resolveDoubtDates(
    String id,
    int doubt, {
    required String start,
    required String end,
  }) => _library.resolveDoubtDatesText(
    id: id,
    doubt: doubt,
    start: start,
    end: end,
  );

  @override
  Future<PendingImportView> resolveDoubtText(
    String id,
    int doubt,
    String value,
  ) => _library.resolveDoubtText(id: id, doubt: doubt, value: value);

  @override
  Future<PendingImportView> dismissDoubt(String id, int doubt) =>
      _library.dismissDoubt(id: id, doubt: doubt);

  @override
  Future<PendingImportView> removeProposedGroup(
    String id,
    int doubt,
    int index,
  ) => _library.removeProposedGroup(id: id, doubt: doubt, index: index);

  @override
  Future<String> createFromImport(String id) =>
      _library.createFromImport(id: id);

  @override
  Future<void> discardImport(String id) => _library.discardImport(id: id);

  @override
  Future<CoreSession> openSession(String resumeId) async =>
      _NativeSession(await _library.openSession(resumeId: resumeId));

  @override
  Future<CoreFillForm> openFillForm(String resumeId) async =>
      _NativeFillForm(await _library.openFillForm(resumeId: resumeId));

  @override
  Future<void> applySettings(SettingsView settings) =>
      _library.applySettings(settings: settings);

  @override
  Future<StorageStatsView> storageStats() => _library.storageStats();

  @override
  Future<BackupView> backUpNow(String folder) =>
      _library.backUpNow(folder: folder);

  @override
  Future<RestoreView> restoreFromBackup(String zip) =>
      _library.restoreFromBackup(zip: zip);

  @override
  Future<int> clearHistory() => _library.clearHistory();

  @override
  Future<void> cleanUp() => _library.cleanUp();

  @override
  Future<MoveOutcomeView> moveDataFolder(String folder) =>
      _library.moveDataFolder(folder: folder);

  @override
  Stream<AgentEventView> startAgentServer(String folder) =>
      _library.startAgentServer(folder: folder);

  @override
  Future<void> stopAgentServer() => _library.stopAgentServer();

  @override
  Future<AgentServerView> agentServerStatus() => _library.agentServerStatus();

  @override
  Future<ProposalView?> proposal(String resumeId) =>
      _library.proposal(resumeId: resumeId);

  @override
  Future<ProposalPageView?> proposalPage(String resumeId) =>
      _library.proposalPage(resumeId: resumeId);

  @override
  Future<ProposalOutcomeView> decideProposalChange(
    String resumeId,
    int index, {
    required bool accept,
  }) => _library.decideProposalChange(
    resumeId: resumeId,
    index: index,
    accept: accept,
  );

  @override
  Future<ProposalOutcomeView> acceptAllProposalChanges(String resumeId) =>
      _library.acceptAllProposalChanges(resumeId: resumeId);

  @override
  Future<ProposalOutcomeView> rejectAllProposalChanges(String resumeId) =>
      _library.rejectAllProposalChanges(resumeId: resumeId);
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
  List<String> fieldOrder() => _session.fieldOrder();

  @override
  List<String> ownFields() => _session.ownFields();

  @override
  void setEditingField(String? field) => _session.setEditingField(field: field);

  @override
  Future<ChangeView> duplicate(String nodeId) =>
      _session.duplicate(nodeId: nodeId);

  @override
  Future<ChangeView> moveBefore(String nodeId, String? before) =>
      _session.moveBefore(nodeId: nodeId, before: before);

  @override
  Future<ChangeView> insertSection(SectionKindView kind, {String? after}) =>
      _session.insertSection(kind: kind, after: after);

  @override
  Future<ChangeView> addToSection(String sectionId, {String? after}) =>
      _session.addToSection(sectionId: sectionId, after: after);

  @override
  Future<ChangeView> addTag(
    String owner,
    TagKindView kind,
    String text, {
    int? index,
  }) => _session.addTag(owner: owner, kind: kind, text: text, index: index);

  @override
  Future<ChangeView?> addContact(ContactInput input) =>
      _session.addContact(input: input);

  @override
  Future<ChangeView?> setContact(String contactId, ContactInput input) =>
      _session.setContact(contactId: contactId, input: input);

  @override
  Future<ChangeView?> replaceContact(String contactId, ContactInput input) =>
      _session.replaceContact(contactId: contactId, input: input);

  @override
  Future<ChangeView> setDate(
    String entryId,
    DateFieldView field,
    String text,
  ) => _session.setDate(entryId: entryId, field: field, text: text);

  @override
  Future<ChangeView> setItemsInRow(String sectionId, {required bool inRow}) =>
      _session.setItemsInRow(sectionId: sectionId, inRow: inRow);

  @override
  PageBlocksView pageBlocks() => _session.pageBlocks();

  @override
  EntryDatesView entryDates(String entryId) =>
      _session.entryDates(entryId: entryId);

  @override
  ContactView? contact(String contactId) =>
      _session.contact(contactId: contactId);

  @override
  TagLineView? tagLine(String nodeId) => _session.tagLine(nodeId: nodeId);

  @override
  SectionInfoView? sectionInfo(String sectionId) =>
      _session.sectionInfo(sectionId: sectionId);

  @override
  Future<ChangeView> setIncluded(String nodeId, {required bool included}) =>
      _session.setIncluded(nodeId: nodeId, included: included);

  @override
  Future<ChangeView> moveUp(String nodeId) => _session.moveUp(nodeId: nodeId);

  @override
  Future<ChangeView> moveDown(String nodeId) =>
      _session.moveDown(nodeId: nodeId);

  @override
  Future<FlushOutcome> saveNow() => _session.saveNow();

  @override
  Future<ChangeView> undo() => _session.undo();

  @override
  Future<ChangeView> redo() => _session.redo();

  @override
  Future<HistoryLabelsView> historyLabels() => _session.historyLabels();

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

  @override
  Future<ChangeView> ignoreKeyword(String keyword, {required bool ignored}) =>
      _session.ignoreKeyword(keyword: keyword, ignored: ignored);

  @override
  Future<ChangeView> includeKeyword(String keyword) =>
      _session.includeKeyword(keyword: keyword);

  @override
  Future<FitToJobView> fitToJob() => _session.fitToJob();

  @override
  Future<String> plainText() => _session.plainText();

  @override
  Future<CustomizationView> customization() => _session.customization();

  @override
  Future<ChangeView> customize(CustomizationPatchView patch) =>
      _session.customize(patch: patch);

  @override
  Future<void> saveTheme(String path, String name) =>
      _session.saveTheme(path: path, name: name);

  @override
  Future<ChangeView> importTheme(String path) =>
      _session.importTheme(path: path);

  @override
  Future<ChangeView> createVersion({
    required String name,
    required VersionStartView start,
    String? like,
    String? jobText,
  }) => _session.createVersion(
    name: name,
    start: start,
    like: like,
    jobText: jobText,
  );

  @override
  Future<ChangeView> duplicateVersion(String versionId) =>
      _session.duplicateVersion(versionId: versionId);

  @override
  Future<ChangeView> removeVersion(String versionId) =>
      _session.removeVersion(versionId: versionId);

  @override
  Future<ChangeView> moveVersionBefore(String versionId, String? before) =>
      _session.moveVersionBefore(versionId: versionId, before: before);

  @override
  Future<ChangeView> renameVersion(String versionId, String name) =>
      _session.renameVersion(versionId: versionId, name: name);

  @override
  Future<ChangeView> renameResume(String name) =>
      _session.renameResume(name: name);

  @override
  Future<List<LanguageRowView>> languageRows() => _session.languageRows();

  @override
  Future<ChangeView> addLanguage(String language) =>
      _session.addLanguage(language: language);

  @override
  Future<ChangeView> removeLanguage(String language) =>
      _session.removeLanguage(language: language);

  @override
  Future<ChangeView> setExportedLanguages(List<String> languages) =>
      _session.setExportedLanguages(languages: languages);

  @override
  Future<List<UntranslatedTextView>> untranslatedTexts() =>
      _session.untranslatedTexts();

  @override
  Future<void> markState() => _session.markState();

  @override
  Future<List<SnapshotView>> history() => _session.history();

  @override
  Future<StatePreviewView> previewState(String snapshotId) =>
      _session.previewState(snapshotId: snapshotId);

  @override
  Future<ChangeView> restoreState(String snapshotId) =>
      _session.restoreState(snapshotId: snapshotId);
}
