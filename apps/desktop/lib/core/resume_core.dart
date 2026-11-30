import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

/// The Rust core as the application sees it.
///
/// The providers depend on these interfaces, not on the generated bindings, so widgets and
/// controllers are tested with a fake and without the native library. The value types are the
/// small mirrored structs of `rg_bridge`.
abstract interface class ResumeCore {
  /// Opens the data folder at [folder], creating it when missing.
  Future<CoreLibrary> openLibrary(String folder);

  /// The outlines of the glyphs in [requests], in the same order.
  Future<List<GlyphOutline>> glyphOutlines(List<GlyphRequest> requests);

  /// The built-in themes in display order.
  Future<List<ThemeOption>> builtInThemes();

  /// The bundled font families a version can use.
  Future<List<String>> bundledFonts();
}

/// The data folder with its resumes.
abstract interface class CoreLibrary {
  /// The resumes of the folder, newest first, then the files that cannot be used.
  Future<List<LibraryEntry>> list();

  /// Creates the sample resume when the library is empty and returns its id; `null` when the
  /// library has resumes already or the core was built without the sample.
  Future<String?> createSampleIfEmpty();

  /// Opens the resume with [resumeId] for editing.
  Future<CoreSession> openSession(String resumeId);
}

/// One open resume.
abstract interface class CoreSession {
  /// The laid-out document of the open version and the facts about it.
  Future<PageSnapshot> page();

  /// The outline: contacts, sections and versions.
  Future<OutlineView> outline();

  /// Save status, pages, words and screening score.
  Future<StatusBarView> statusBar();

  /// The screening check in numbers.
  Future<CheckSummary> checkSummary();

  /// Opens another version.
  Future<ChangeView> selectVersion(String versionId);

  /// Sets a text shared by every version; [field] is `<node id>.<field>`.
  Future<ChangeView> setSharedText(String field, String value);

  /// Shows or hides a node in the open version.
  Future<ChangeView> setIncluded(String nodeId, {required bool included});

  /// Moves a node one place up.
  Future<ChangeView> moveUp(String nodeId);

  /// Moves a node one place down.
  Future<ChangeView> moveDown(String nodeId);

  /// Reverts the last undo step.
  Future<ChangeView> undo();

  /// Reapplies the last undone step.
  Future<ChangeView> redo();

  /// Saves when the autosave policy says so; call it about every 100 ms.
  Future<FlushOutcome> flushIfDue();

  /// The save status as the status bar shows it.
  Future<SaveStatusView> saveStatus();

  /// The screening check with its findings.
  Future<CheckReportView> checkReport();

  /// The design of the open version.
  Future<DesignView> design();

  /// Changes the design of the open version.
  Future<ChangeView> setDesign(DesignPatchView patch);

  /// The languages of the resume and the open one.
  Future<LanguagesView> languages();

  /// Switches the editing language.
  Future<ChangeView> selectLanguage(String language);

  /// The texts the open language lacks, if any.
  Future<UntranslatedView?> untranslated();

  /// The "Included in" tree of the open version.
  Future<IncludedTreeView> includedTree();

  /// The job post of the open version; empty when there is none.
  Future<String> jobText();

  /// Sets the job post of the open version.
  Future<ChangeView> setJobText(String text);

  /// How the open version matches its job post; `null` without one.
  Future<KeywordMatchView?> keywordMatch();

  /// Writes the PDF of the open version into [folder] and says where it went.
  Future<ExportedPdfView> exportPdf(String folder);
}
