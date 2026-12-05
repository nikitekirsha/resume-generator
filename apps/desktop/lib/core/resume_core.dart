import 'dart:typed_data';

import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';
import 'package:resume_generator/src/bridge/api/update.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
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

  /// Reads a phone number typed into a contact: what the field shows and what is stored. A
  /// number without a country code is read in [region] (an ISO 3166 code).
  PhoneInputView readPhone(String text, {String? region});

  /// Whether [input] holds a value of its kind: an email address, a valid phone number or a
  /// web address.
  bool isContactValue(ContactInput input);

  /// What pasted text would be read as so far: words, sections and jobs.
  RecognitionView recognizeImportText(String text);

  /// Terms of the vocabulary that start with [prefix] or have a word that does, at most
  /// [limit]: the suggestions of a tag input.
  List<SuggestionView> suggestTerms(String prefix, {int limit = 6});

  /// The settings of a fresh installation.
  SettingsView defaultSettings();

  /// Reads the settings file at [path]. A missing or damaged file gives the defaults (a damaged
  /// one is moved aside and named in the result).
  Future<LoadedSettingsView> loadSettings(String path);

  /// Writes the settings to the file at [path].
  Future<void> saveSettings(String path, SettingsView settings);

  /// Whether an automatic backup is due at [nowUnixMs] (milliseconds since 1970).
  bool isBackupDue(SettingsView settings, int nowUnixMs);

  /// The regions phone numbers can be read in, sorted by name, with their calling codes.
  List<PhoneRegionView> phoneRegions();

  /// Sets the language of the texts the core writes (findings, undo steps, errors) and returns
  /// the one in use: [tag], or English when the interface does not have it.
  String setInterfaceLanguage(String tag);

  /// The paper size to start with for a person in [region] (an ISO 3166 code; `null` when
  /// unknown): US Letter in the Americas that use it and the Philippines, else A4.
  PageSizeView paperSizeFor(String? region);

  /// The command line an agent's configuration needs to reach this app: the bridge program next
  /// to [appExecutable], else (a development build, which passes its data
  /// [developmentFolder]) the one the repository builds, found from [searchFrom]. `null` when
  /// neither is known.
  Future<BridgeCommandView?> agentBridgeCommand({
    required String appExecutable,
    String? developmentFolder,
    required String searchFrom,
  });

  /// What the latest release ([releaseJson], the body of the release API's answer) means for
  /// [currentVersion] on [system] (`macos`, `windows` or `linux`). Throws a `BridgeError` for a
  /// release that cannot be used.
  UpdateCheckView checkForUpdate({
    required String currentVersion,
    required String releaseJson,
    required String system,
  });

  /// Checks that the file at [path] has the hash [checksums] (the text of `SHA256SUMS`) lists
  /// for [packageName]. Throws a `BridgeError` when it does not.
  Future<void> verifyUpdatePackage({
    required String path,
    required String checksums,
    required String packageName,
  });
}

/// The data folder with its resumes.
abstract interface class CoreLibrary {
  /// The resumes of the folder, newest first, then the files that cannot be used.
  Future<List<LibraryEntry>> list();

  /// Creates the sample resume when the library is empty and returns its id; `null` when the
  /// library has resumes already or the core was built without the sample.
  Future<String?> createSampleIfEmpty();

  /// Adds the example resumes when the library holds no resume and returns their ids; none when
  /// the library has resumes already.
  Future<List<String>> addExamplesIfEmpty();

  /// A list of the sidebar narrowed by [query] (case and diacritics are ignored; every word
  /// must be found), with the numbers beside "All resumes" and "Archived".
  Future<LibraryListing> listView(LibraryFilterView filter, String query);

  /// A new blank resume with the person's [name] (empty: "Untitled resume") written in
  /// [language]; returns its id. New resumes take the settings' defaults.
  Future<String> createBlank({String name = '', String language = 'en'});

  /// Copies a resume as "<title> copy"; returns the copy's id.
  Future<String> duplicate(String resumeId);

  /// Renames a resume that is not open; an open one is renamed through its session.
  Future<void> rename(String resumeId, String name);

  /// Archives a resume or brings it back to "All resumes".
  Future<void> setArchived(String resumeId, {required bool archived});

  /// Moves a resume to the trash, where it stays 30 days.
  Future<void> moveToTrash(String resumeId);

  /// The first page of a resume as a PNG [width] pixels wide.
  Future<Uint8List> thumbnail(String resumeId, int width);

  /// Writes the PDF of a resume into [folder] and says where it went.
  Future<ExportedPdfView> exportPdf(String resumeId, String folder);

  /// Writes a JSON copy of a resume, with every version and language, into [folder].
  Future<ExportedFileView> exportJson(String resumeId, String folder);

  /// Reads pasted text into a pending import. The stream reports the steps of reading and ends
  /// with the draft or with the failure.
  Stream<ImportEventView> readImportText(String text);

  /// Reads the file at [path] into a pending import like [readImportText].
  Stream<ImportEventView> readImportFile(String path);

  /// The pending import for the review.
  Future<PendingImportView> pendingImport(String id);

  /// The text the pending import was read from.
  Future<String> pendingImportText(String id);

  /// Accepts what the importer proposes for a doubt.
  Future<PendingImportView> confirmDoubt(String id, int doubt);

  /// Settles a doubt about dates with dates typed as text ("Feb 2021", "now"); an empty text
  /// leaves that date out. A text that is not a date fails and the doubt stays open.
  Future<PendingImportView> resolveDoubtDates(
    String id,
    int doubt, {
    required String start,
    required String end,
  });

  /// Settles a doubt about a missing text with what was typed.
  Future<PendingImportView> resolveDoubtText(
    String id,
    int doubt,
    String value,
  );

  /// Accepts a doubt as it is: a proposed grouping is not applied, a date stays as read.
  Future<PendingImportView> dismissDoubt(String id, int doubt);

  /// Drops the [index]-th group proposed for a doubt about grouping skills; its skills join a
  /// group called "Other".
  Future<PendingImportView> removeProposedGroup(
    String id,
    int doubt,
    int index,
  );

  /// Creates the resume from a pending import and returns its id.
  Future<String> createFromImport(String id);

  /// Throws a pending import away.
  Future<void> discardImport(String id);

  /// Opens the resume with [resumeId] for editing.
  Future<CoreSession> openSession(String resumeId);

  /// Reads the resume with [resumeId] for the Fill a form window. Nothing is written: the
  /// resume is not marked as opened and no editing session exists.
  Future<CoreFillForm> openFillForm(String resumeId);

  /// Gives the library the settings: new resumes take their paper size, theme and date style,
  /// exports their template, structured data and links, imports keep the original or not.
  /// Call it after loading the settings and after each change.
  Future<void> applySettings(SettingsView settings);

  /// The numbers of the Storage pane: resumes, versions, size and history snapshots.
  Future<StorageStatsView> storageStats();

  /// Writes a backup ZIP into [folder] and keeps as many backups as the settings allow.
  Future<BackupView> backUpNow(String folder);

  /// Restores the backup at [zip]: resumes the library lacks are added, those it has are
  /// replaced after their current state went to the history.
  Future<RestoreView> restoreFromBackup(String zip);

  /// Deletes every history snapshot of every resume and returns how many there were.
  Future<int> clearHistory();

  /// Deletes history older than 90 days and trash older than 30.
  Future<void> cleanUp();

  /// Moves the data folder to [folder]; see [MoveOutcomeView].
  Future<MoveOutcomeView> moveDataFolder(String folder);

  /// Turns the agent server on: it listens on a free port of 127.0.0.1 and writes its
  /// connection file into [folder]. The stream reports what the server and the proposals do
  /// until the server stops; a server that cannot start ends it with the error. Starting a
  /// running server does nothing.
  Stream<AgentEventView> startAgentServer(String folder);

  /// Turns the agent server off; pending proposals stay for review.
  Future<void> stopAgentServer();

  /// Whether the server runs, its port, the agents seen and the recent activity.
  Future<AgentServerView> agentServerStatus();

  /// The pending proposal of a resume with the decisions so far; `null` when there is none.
  Future<ProposalView?> proposal(String resumeId);

  /// The page of the pending proposal of a resume with the marks to paint over it; `null` when
  /// the resume has none.
  Future<ProposalPageView?> proposalPage(String resumeId);

  /// Accepts or rejects one change of the pending proposal. Deciding the last one applies the
  /// accepted changes as one undo step.
  Future<ProposalOutcomeView> decideProposalChange(
    String resumeId,
    int index, {
    required bool accept,
  });

  /// Accepts every change that still applies and applies them as one undo step.
  Future<ProposalOutcomeView> acceptAllProposalChanges(String resumeId);

  /// Rejects every change not decided yet; changes already accepted are applied.
  Future<ProposalOutcomeView> rejectAllProposalChanges(String resumeId);
}

/// A resume read for the Fill a form window.
abstract interface class CoreFillForm {
  /// The title of the resume.
  Future<String> name();

  /// The versions in the order of the outline.
  Future<List<FormVersionView>> versions();

  /// The fields of [version] (the first one when `null`) in [language] (the resume's main
  /// language when `null`).
  Future<FormFieldsView> fields({String? version, String? language});

  /// Reads the resume again when its file changed since it was read; says whether it did.
  Future<bool> reloadIfChanged();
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

  /// Sets the text of [field] (`<node id>.<field>`) in the open language: the open version's
  /// own text when [own], else the text shared by every version. Typing in one field is one
  /// undo step.
  Future<ChangeView> setText(String field, String value, {required bool own});

  /// Adds a bullet next to [anchor]; the change names the new bullet in `created`.
  Future<ChangeView> insertBullet(
    String anchor,
    BulletPlacementView placement,
    String text,
  );

  /// Return inside a bullet: it keeps [before] and a new bullet below it gets [after].
  Future<ChangeView> splitBullet(
    String bullet, {
    required String before,
    required String after,
    required bool own,
  });

  /// Pastes [pasted] between [before] and [after] in a bullet; each line after the first becomes
  /// a bullet, named in `created`.
  Future<ChangeView> pasteIntoBullet(
    String bullet, {
    required String before,
    required String pasted,
    required String after,
    required bool own,
  });

  /// Deletes a node, such as an empty bullet, from every version.
  Future<ChangeView> removeNode(String nodeId);

  /// The text position under a point of page [page], in points from the page's top-left
  /// corner; `null` when the point is not on text. Answers from the page the core has laid out.
  TextHitView? hitTest(int page, double x, double y);

  /// The caret rectangle before byte [offset] of the text of [target].
  PageRectView? caretRect(TextTargetView target, int offset);

  /// The rectangles that cover bytes [start] to [end] of the text of [target], one per line.
  List<PageRectView> selectionRects(TextTargetView target, int start, int end);

  /// [field] as the open version shows it, or `null` when it is not shown.
  EditableFieldView? editableField(String field);

  /// The text fields of the open version in the order Tab visits them, empty ones included.
  List<String> fieldOrder();

  /// The fields whose text the open version rewrote for itself, as field references.
  List<String> ownFields();

  /// Names the field being edited (or `null`). The page keeps a line for it while it is empty,
  /// so the caret has a place; read the page again after changing it.
  void setEditingField(String? field);

  /// Copies an entry below itself; the change names the copy in `created`.
  Future<ChangeView> duplicate(String nodeId);

  /// Moves a node in front of [before], a node of the same list, or to the end of the list.
  Future<ChangeView> moveBefore(String nodeId, String? before);

  /// Adds a section of [kind] right below the section [after] (the end when `null`).
  Future<ChangeView> insertSection(SectionKindView kind, {String? after});

  /// Adds an empty entry, skill group, language or item to a section right below [after] (a
  /// node of it; the end when `null`); the change names it in `created`.
  Future<ChangeView> addToSection(String sectionId, {String? after});

  /// Adds a tag to the line of [owner]: a skill to a group, a keyword to an entry, an item to a
  /// section.
  Future<ChangeView> addTag(
    String owner,
    TagKindView kind,
    String text, {
    int? index,
  });

  /// Adds a contact; `null` when a phone number is not a valid number yet.
  Future<ChangeView?> addContact(ContactInput input);

  /// Sets the value of a contact; `null` when a phone number is not a valid number yet.
  Future<ChangeView?> setContact(String contactId, ContactInput input);

  /// Turns a contact into another kind; `null` when a phone number is not valid yet.
  Future<ChangeView?> replaceContact(String contactId, ContactInput input);

  /// Types a date of an entry; something that is not a date stays a draft.
  Future<ChangeView> setDate(String entryId, DateFieldView field, String text);

  /// Shows the items of a section in a row or as bullets.
  Future<ChangeView> setItemsInRow(String sectionId, {required bool inRow});

  /// The sections, entries and bullets on the pages and the text column of each page.
  PageBlocksView pageBlocks();

  /// The dates of an entry and what was typed that is not a date yet.
  EntryDatesView entryDates(String entryId);

  /// A contact, or `null` when it does not exist.
  ContactView? contact(String contactId);

  /// The line of tags that holds or is owned by [nodeId].
  TagLineView? tagLine(String nodeId);

  /// The settings of a section.
  SectionInfoView? sectionInfo(String sectionId);

  /// Shows or hides a node in the open version.
  Future<ChangeView> setIncluded(String nodeId, {required bool included});

  /// Moves a node one place up.
  Future<ChangeView> moveUp(String nodeId);

  /// Moves a node one place down.
  Future<ChangeView> moveDown(String nodeId);

  /// Saves now whatever the autosave timing says; call it before leaving the resume.
  Future<FlushOutcome> saveNow();

  /// Reverts the last undo step.
  Future<ChangeView> undo();

  /// Reapplies the last undone step.
  Future<ChangeView> redo();

  /// The labels of the steps undo and redo would take now, for after something other than an
  /// intent changed the document (an agent).
  Future<HistoryLabelsView> historyLabels();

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

  /// Marks [keyword] of the job post as not relevant ([ignored]) or counts it again.
  Future<ChangeView> ignoreKeyword(String keyword, {required bool ignored});

  /// Shows the hidden content that carries [keyword] in the open version.
  Future<ChangeView> includeKeyword(String keyword);

  /// "Fit to the job": unticks the bullets without the job's keywords as one undo step.
  Future<FitToJobView> fitToJob();

  /// The open version as plain text in reading order: what a parser receives.
  Future<String> plainText();

  /// The values of the Customize panel for the open version's theme.
  Future<CustomizationView> customization();

  /// Applies Customize panel choices; the version's theme becomes a custom theme.
  Future<ChangeView> customize(CustomizationPatchView patch);

  /// Writes the open version's theme to a theme file at [path] named [name].
  Future<void> saveTheme(String path, String name);

  /// Reads the theme file at [path] and makes it the open version's theme.
  Future<ChangeView> importTheme(String path);

  /// Adds a version and opens it. [like] names the version to copy when [start] is
  /// [VersionStartView.like]; [jobText] is the job post, if any.
  Future<ChangeView> createVersion({
    required String name,
    required VersionStartView start,
    String? like,
    String? jobText,
  });

  /// Copies a version and opens the copy.
  Future<ChangeView> duplicateVersion(String versionId);

  /// Deletes a version; fails for the last one.
  Future<ChangeView> removeVersion(String versionId);

  /// Moves a version in front of [before], another version, or to the end of the list.
  Future<ChangeView> moveVersionBefore(String versionId, String? before);

  /// Renames a version.
  Future<ChangeView> renameVersion(String versionId, String name);

  /// Renames the open resume.
  Future<ChangeView> renameResume(String name);

  /// The languages of the resume with their status in the open version.
  Future<List<LanguageRowView>> languageRows();

  /// Adds a language, a separate translation of the same resume.
  Future<ChangeView> addLanguage(String language);

  /// Removes a language and everything written in it.
  Future<ChangeView> removeLanguage(String language);

  /// Chooses the languages "Export all versions" includes.
  Future<ChangeView> setExportedLanguages(List<String> languages);

  /// The texts the open language lacks, in reading order.
  Future<List<UntranslatedTextView>> untranslatedTexts();

  /// Keeps the current state in the history as "Saved".
  Future<void> markState();

  /// The saved states of the resume, newest first.
  Future<List<SnapshotView>> history();

  /// The first page of a saved state and what differs from the document now.
  Future<StatePreviewView> previewState(String snapshotId);

  /// Goes back to a saved state as one undo step; the current state is kept first.
  Future<ChangeView> restoreState(String snapshotId);
}
