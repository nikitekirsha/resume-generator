import 'dart:convert';
import 'dart:typed_data';

import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/update.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

import 'fake_library.dart';

/// A scene with one page and one run that has [glyphCount] glyphs (ids 1 and up).
String sampleSceneJson({String name = 'Alex Morgan', int glyphCount = 3}) =>
    jsonEncode({
      'pages': [
        {
          'size': {'width': 595.276, 'height': 841.89},
          'items': [
            {
              'type': 'text',
              'font': 6,
              'size': 21.0,
              'color': '#111111',
              'origin': {'x': 231.0, 'y': 55.5},
              'ascent': 19.5,
              'descent': 7.2,
              'text': name,
              'glyphs': [
                for (var i = 0; i < glyphCount; i++)
                  {
                    'id': i + 1,
                    'x': 231.0 + i * 15,
                    'dy': 0.0,
                    'advance': 15.0,
                    'cluster': {'start': i, 'end': i + 1},
                  },
              ],
            },
          ],
        },
      ],
      'structure': <String, Object?>{},
      'lang': 'en',
      'title': '$name – Senior Data Engineer',
      'author': name,
    });

const savedStatus = StatusBarView(
  save: SaveStatusView(state: SaveState.saved),
  pages: 1,
  words: 195,
  screeningScore: 92,
);

ChangeView changeOf({
  int revision = 1,
  bool documentChanged = true,
  String? undoLabel,
  String? redoLabel,
}) => ChangeView(
  documentRevision: revision,
  documentChanged: documentChanged,
  selectionChanged: false,
  undoLabel: undoLabel,
  redoLabel: redoLabel,
  created: const [],
);

/// The settings of a fresh installation as the real core reports them.
SettingsView freshSettings() => const SettingsView(
  general: GeneralSettingsView(
    paperSize: PageSizeView.a4,
    themeId: 'standard',
    dateStyle: DateStyleView.shortMonth,
  ),
  editing: EditingSettingsView(
    suggestValues: true,
    formatPhoneNumbers: true,
    showBulletHints: true,
  ),
  export_: ExportSettingsView(
    fileNameTemplate: '{name} - {version}.pdf',
    embedStructuredData: true,
    clickableLinks: true,
  ),
  import_: ImportSettingsView(keepOriginal: false),
  storage: StorageSettingsView(
    backUpAutomatically: false,
    frequency: BackupFrequencyView.daily,
    keepLast: 30,
  ),
  agents: AgentSettingsView(serverOn: false, mode: AgentModeView.askFirst),
  keyboardOverrides: {},
  onboardingCompleted: false,
  interfaceTourShown: false,
);

/// The settings the fake core starts with: a fresh installation that has been through the
/// onboarding and has seen the interface tour, so that tests of other screens are neither sent
/// there nor covered by it.
SettingsView settledSettings() {
  final fresh = freshSettings();
  return SettingsView(
    general: fresh.general,
    editing: fresh.editing,
    export_: fresh.export_,
    import_: fresh.import_,
    storage: fresh.storage,
    agents: fresh.agents,
    lastUpdateCheckUnixMs: fresh.lastUpdateCheckUnixMs,
    keyboardOverrides: fresh.keyboardOverrides,
    onboardingCompleted: true,
    interfaceTourShown: true,
  );
}

/// A core that answers from memory; no native library is involved.
final class FakeResumeCore implements ResumeCore {
  FakeResumeCore({
    FakeCoreSession? session,
    List<LibraryEntry>? entries,
    this.outlineSource,
  }) : session = session ?? FakeCoreSession() {
    library = FakeLibrary(entries ?? [defaultResume]);
    library.sessionFor = (id) {
      final entry = library.entries.where((e) => e.id == id).firstOrNull;
      if (entry != null) this.session.resumeName = entry.name;
      return this.session;
    };
    library.onProposalApplied = (accepted, proposed) {
      this.session
        ..revision += 1
        ..undoLabel = accepted == proposed
            ? '$accepted changes from Claude Code'
            : '$accepted of $proposed changes from Claude Code';
      final after = sceneAfterProposal;
      if (after != null) this.session.sceneJson = after;
    };
  }

  /// The page the open resume shows once a review has applied accepted changes.
  String? sceneAfterProposal;

  /// The resume the library holds unless the test gives others.
  static final LibraryEntry defaultResume = fakeResume(
    'resume000001',
    'Data engineer',
    versions: 3,
  );

  final FakeCoreSession session;

  /// The library the core opens.
  late final FakeLibrary library;

  /// Serves outlines instead of the default square.
  final Future<List<GlyphOutline>> Function(List<GlyphRequest>)? outlineSource;
  final List<String> openedFolders = [];

  /// The numbers read as a phone number and the region each was read in.
  final List<(String, String?)> phoneReads = [];

  /// The settings file: what [loadSettings] gives and [saveSettings] replaces.
  SettingsView settings = settledSettings();

  /// Where a damaged settings file was moved to when [loadSettings] is asked; `null` for a
  /// healthy file.
  String? damagedSettingsCopy;

  /// Fails [saveSettings] with this error when set.
  BridgeError? saveFailure;

  /// The settings written, oldest first.
  final List<SettingsView> savedSettings = [];

  /// The paths the settings were loaded from and saved to.
  final List<String> settingsPaths = [];

  /// What [isBackupDue] answers.
  bool backupDue = false;
  final List<List<GlyphRequest>> glyphBatches = [];
  bool get sampleRequested => library.sampleRequested;

  @override
  Future<CoreLibrary> openLibrary(String folder) async {
    openedFolders.add(folder);
    return library;
  }

  @override
  Future<List<GlyphOutline>> glyphOutlines(List<GlyphRequest> requests) async {
    glyphBatches.add(requests);
    if (outlineSource != null) return outlineSource!(requests);
    return [
      for (final request in requests)
        GlyphOutline(
          fontId: request.fontId,
          glyphId: request.glyphId,
          unitsPerEm: 1000,
          verbs: Uint8List.fromList([0, 1, 1, 1, 4]),
          points: Float32List.fromList([0, 0, 500, 0, 500, 700, 0, 700]),
        ),
    ];
  }

  /// What the vocabulary knows, for [suggestTerms].
  static const List<String> vocabulary = [
    'Python',
    'PyTorch',
    'pytest',
    'Postgres',
    'Spark',
  ];

  @override
  bool isContactValue(ContactInput input) => switch (input.kind) {
    ContactKindView.email => RegExp(
      r'^[^@\s]+@[^@\s]+\.[a-z]{2,}$',
    ).hasMatch(input.value.trim()),
    ContactKindView.phone =>
      readPhone(input.value, region: input.region).number != null,
    ContactKindView.link => RegExp(
      r'^\S+\.[a-z]{2,}(/\S*)?$',
    ).hasMatch(input.value.trim()),
    ContactKindView.location => input.value.trim().isNotEmpty,
  };

  @override
  PhoneInputView readPhone(String text, {String? region}) {
    phoneReads.add((text, region));
    final digits = text.replaceAll(RegExp(r'\D'), '');
    final international = text.trim().startsWith('+');
    if (digits.length < 10) {
      return PhoneInputView(display: text);
    }
    final national = international
        ? digits.substring(2)
        : digits.replaceFirst(RegExp('^0'), '');
    return PhoneInputView(
      display: '+49 ${national.substring(0, 3)} ${national.substring(3)}',
      number: '+49$national',
      region: 'DE',
    );
  }

  @override
  RecognitionView recognizeImportText(String text) {
    final lines = text.split('\n').where((l) => l.trim().isNotEmpty).length;
    final words = text.split(RegExp(r'\s+')).where((w) => w.isNotEmpty).length;
    final sections = RegExp(
      '^[A-Z]{4,}\$',
      multiLine: true,
    ).allMatches(text).length;
    return RecognitionView(
      words: lines == 0 ? 0 : words,
      sections: sections,
      jobs: sections > 0 ? 1 : 0,
    );
  }

  @override
  List<SuggestionView> suggestTerms(String prefix, {int limit = 6}) => [
    for (final term in vocabulary)
      if (term.toLowerCase().startsWith(prefix.toLowerCase()))
        SuggestionView(name: term),
  ].take(limit).toList();

  @override
  SettingsView defaultSettings() => freshSettings();

  @override
  Future<LoadedSettingsView> loadSettings(String path) async {
    settingsPaths.add(path);
    return LoadedSettingsView(
      settings: settings,
      damagedCopy: damagedSettingsCopy,
    );
  }

  @override
  Future<void> saveSettings(String path, SettingsView settings) async {
    settingsPaths.add(path);
    final failure = saveFailure;
    if (failure != null) throw failure;
    this.settings = settings;
    savedSettings.add(settings);
  }

  @override
  bool isBackupDue(SettingsView settings, int nowUnixMs) => backupDue;

  @override
  String setInterfaceLanguage(String tag) {
    interfaceLanguages.add(tag);
    return tag;
  }

  /// The languages [setInterfaceLanguage] was given, in order.
  final List<String> interfaceLanguages = [];

  @override
  List<PhoneRegionView> phoneRegions() => const [
    PhoneRegionView(code: 'FR', name: 'France', callingCode: 33),
    PhoneRegionView(code: 'DE', name: 'Germany', callingCode: 49),
    PhoneRegionView(code: 'US', name: 'United States', callingCode: 1),
  ];

  @override
  PageSizeView paperSizeFor(String? region) =>
      const {'US', 'CA', 'MX', 'PH'}.contains(region?.toUpperCase())
      ? PageSizeView.usLetter
      : PageSizeView.a4;

  /// What [agentBridgeCommand] answers: the bridge next to the app.
  BridgeCommandView? bridgeCommand = const BridgeCommandView(
    program:
        '/Applications/Resume Generator.app/Contents/MacOS/resume-generator',
    args: ['mcp'],
    line: '"/Applications/Resume Generator.app/Contents/MacOS/resume-generator" mcp',
    exists: true,
  );

  @override
  Future<BridgeCommandView?> agentBridgeCommand({
    required String appExecutable,
    String? developmentFolder,
    required String searchFrom,
  }) async => bridgeCommand;

  /// What [checkForUpdate] answers; a `BridgeError` is thrown.
  Object updateCheck = const UpdateCheckView(latestVersion: '0.1.0');

  /// The arguments of the calls to [checkForUpdate].
  final List<({String currentVersion, String releaseJson, String system})>
  updateChecks = [];

  /// The files [verifyUpdatePackage] was asked about; a `BridgeError` set here is thrown.
  BridgeError? updateVerificationFailure;
  final List<String> verifiedPackages = [];

  @override
  UpdateCheckView checkForUpdate({
    required String currentVersion,
    required String releaseJson,
    required String system,
  }) {
    updateChecks.add((
      currentVersion: currentVersion,
      releaseJson: releaseJson,
      system: system,
    ));
    final answer = updateCheck;
    if (answer is BridgeError) throw answer;
    return answer as UpdateCheckView;
  }

  @override
  Future<void> verifyUpdatePackage({
    required String path,
    required String checksums,
    required String packageName,
  }) async {
    verifiedPackages.add(path);
    final failure = updateVerificationFailure;
    if (failure != null) throw failure;
  }

  @override
  Future<List<ThemeOption>> builtInThemes() async => const [
    ThemeOption(id: 'standard', name: 'Standard'),
    ThemeOption(id: 'classic', name: 'Classic'),
    ThemeOption(id: 'minimal', name: 'Minimal'),
  ];

  @override
  Future<List<String>> bundledFonts() async => const ['Arimo', 'Inter'];
}

base class FakeCoreSession implements CoreSession {
  FakeCoreSession({String? sceneJson, StatusBarView? status})
    : sceneJson = sceneJson ?? sampleSceneJson(),
      status = status ?? savedStatus;

  String sceneJson;
  StatusBarView status;
  int revision = 0;
  final List<String> calls = [];

  /// Overrides the change an intent returns; by default every intent changes the document.
  ChangeView? nextChange;

  /// Names of the undo and redo steps the next intents report.
  String? undoLabel;
  String? redoLabel;

  List<SectionRowView> sections = const [
    SectionRowView(
      id: 'section0001',
      kind: SectionKindView.summary,
      label: 'Summary',
      hidden: false,
    ),
    SectionRowView(
      id: 'section0002',
      kind: SectionKindView.experience,
      label: 'Experience',
      count: 3,
      hidden: false,
    ),
    SectionRowView(
      id: 'section0003',
      kind: SectionKindView.projects,
      label: 'Projects',
      count: 2,
      hidden: true,
    ),
  ];
  bool contactsHidden = false;
  int contactsCount = 5;
  List<VersionRowView> versions = const [
    VersionRowView(id: 'version00001', name: 'Senior', score: 92, open: true),
    VersionRowView(id: 'version00002', name: 'Startup', score: 81, open: false),
  ];
  DesignView designValue = const DesignView(
    themeId: 'standard',
    themeName: 'Standard',
    page: PageSizeView.a4,
    density: DensityView.compact,
    fitToOnePage: true,
    accent: AccentView.themeDefault,
  );
  LanguagesView languagesValue = const LanguagesView(
    current: 'en',
    primary: 'en',
    all: ['en', 'de'],
  );
  UntranslatedView? untranslatedValue;
  String job = '';
  KeywordMatchView? match;
  CheckReportView report = const CheckReportView(
    score: 92,
    ready: true,
    errors: [],
    hints: [
      FindingView(
        title: 'Scala is listed in Skills only',
        detail: 'Back it with a bullet, or drop it.',
        target: 'section0002',
      ),
      FindingView(
        title: '3 bullets have no numbers',
        detail: 'Results with figures read stronger.',
      ),
    ],
    passes: [
      FindingView(title: 'Text is selectable, single column', detail: ''),
      FindingView(title: 'Dates are consistent, newest first', detail: ''),
    ],
  );
  final List<String> hiddenNodes = ['section0003'];
  Object? exportError;

  @override
  Future<PageSnapshot> page() async => PageSnapshot(
    sceneJson: sceneJson,
    pages: 1,
    words: status.words,
    overflowingFields: 0,
    documentRevision: revision,
  );

  @override
  Future<OutlineView> outline() async => OutlineView(
    resumeName: resumeName,
    contactsCount: contactsCount,
    contactsHidden: contactsHidden,
    sections: [
      for (final row in sections)
        SectionRowView(
          id: row.id,
          kind: row.kind,
          label: row.label,
          count: row.count,
          hidden: hiddenNodes.contains(row.id),
        ),
    ],
    versions: versions,
  );

  @override
  Future<StatusBarView> statusBar() async => status;

  @override
  Future<CheckSummary> checkSummary() async => CheckSummary(
    score: report.score,
    ready: report.ready,
    errors: report.errors.length,
    hints: report.hints.length,
    passes: report.passes.length,
  );

  Future<ChangeView> _intent(String call, {bool selection = false}) async {
    calls.add(call);
    final fixed = nextChange;
    revision = fixed?.documentRevision ?? revision + 1;
    return fixed ??
        ChangeView(
          documentRevision: revision,
          documentChanged: !selection,
          selectionChanged: selection,
          undoLabel: undoLabel,
          redoLabel: redoLabel,
          created: const [],
        );
  }

  @override
  Future<ChangeView> selectVersion(String versionId) {
    versions = [
      for (final row in versions)
        VersionRowView(
          id: row.id,
          name: row.name,
          score: row.score,
          open: row.id == versionId,
        ),
    ];
    return _intent('selectVersion $versionId', selection: true);
  }

  @override
  Future<ChangeView> setText(String field, String value, {required bool own}) =>
      _intent('setText $field $value own=$own');

  @override
  Future<ChangeView> insertBullet(
    String anchor,
    BulletPlacementView placement,
    String text,
  ) => _intent('insertBullet $anchor ${placement.name} $text');

  @override
  Future<ChangeView> splitBullet(
    String bullet, {
    required String before,
    required String after,
    required bool own,
  }) => _intent('splitBullet $bullet $before|$after');

  @override
  Future<ChangeView> pasteIntoBullet(
    String bullet, {
    required String before,
    required String pasted,
    required String after,
    required bool own,
  }) => _intent('pasteIntoBullet $bullet');

  @override
  Future<ChangeView> removeNode(String nodeId) => _intent('removeNode $nodeId');

  @override
  TextHitView? hitTest(int page, double x, double y) => null;

  @override
  PageRectView? caretRect(TextTargetView target, int offset) => null;

  @override
  List<PageRectView> selectionRects(
    TextTargetView target,
    int start,
    int end,
  ) => const [];

  @override
  EditableFieldView? editableField(String field) => null;

  @override
  void setEditingField(String? field) {}

  /// What the on-page controls read, set by the test.
  PageBlocksView blocks = const PageBlocksView(blocks: [], columns: []);
  final Map<String, EntryDatesView> dates = {};
  final Map<String, ContactView> contacts = {};
  final Map<String, TagLineView> tagLines = {};
  final Map<String, SectionInfoView> sectionInfos = {};

  @override
  Future<ChangeView> duplicate(String nodeId) => _intent('duplicate $nodeId');

  @override
  Future<ChangeView> moveBefore(String nodeId, String? before) {
    if (sections.any((row) => row.id == nodeId)) {
      sections = _reordered(sections, nodeId, before, (row) => row.id);
      undoLabel = 'Move section';
    }
    return _intent('moveBefore $nodeId $before');
  }

  @override
  Future<ChangeView> moveVersionBefore(String versionId, String? before) {
    versions = _reordered(versions, versionId, before, (row) => row.id);
    undoLabel = 'Move version';
    return _intent('moveVersionBefore $versionId $before');
  }

  List<T> _reordered<T>(
    List<T> rows,
    String moved,
    String? before,
    String Function(T row) idOf,
  ) {
    final row = rows.firstWhere((candidate) => idOf(candidate) == moved);
    final rest = [...rows]..remove(row);
    final at = before == null
        ? rest.length
        : rest.indexWhere((candidate) => idOf(candidate) == before);
    return rest..insert(at, row);
  }

  @override
  Future<ChangeView> insertSection(SectionKindView kind, {String? after}) =>
      _intent('insertSection ${kind.name} $after');

  @override
  Future<ChangeView> addToSection(String sectionId, {String? after}) =>
      _intent('addToSection $sectionId $after');

  @override
  Future<ChangeView> addTag(
    String owner,
    TagKindView kind,
    String text, {
    int? index,
  }) {
    final line = tagLines[owner];
    if (line != null) {
      final tags = [...line.tags];
      tags.insert(
        index ?? tags.length,
        TagView(id: 'tag${tags.length + 1}', text: text),
      );
      tagLines[owner] = TagLineView(
        owner: owner,
        kind: kind,
        label: line.label,
        tags: tags,
      );
    }
    return _intent('addTag $owner $text $index');
  }

  @override
  Future<ChangeView?> addContact(ContactInput input) async {
    if (input.kind == ContactKindView.phone &&
        input.value.replaceAll(RegExp(r'\D'), '').length < 10) {
      return null;
    }
    return _intent('addContact ${input.kind.name} ${input.value}');
  }

  @override
  Future<ChangeView?> setContact(String contactId, ContactInput input) async {
    if (input.kind == ContactKindView.phone &&
        input.value.replaceAll(RegExp(r'\D'), '').length < 10) {
      return null;
    }
    return _intent('setContact $contactId ${input.value}');
  }

  @override
  Future<ChangeView?> replaceContact(
    String contactId,
    ContactInput input,
  ) async {
    if (input.kind == ContactKindView.phone &&
        input.value.replaceAll(RegExp(r'\D'), '').length < 10) {
      return null;
    }
    final change = await _intent(
      'replaceContact $contactId ${input.kind.name}',
    );
    return ChangeView(
      documentRevision: change.documentRevision,
      documentChanged: change.documentChanged,
      selectionChanged: change.selectionChanged,
      undoLabel: change.undoLabel,
      redoLabel: change.redoLabel,
      created: [replacedContact],
    );
  }

  /// The id [replaceContact] gives the contact it creates.
  String replacedContact = 'contact9';

  @override
  Future<ChangeView> setDate(String entryId, DateFieldView field, String text) {
    final current = dates[entryId];
    if (current != null) {
      final draft = text.contains('x')
          ? DateDraftView(text: text, reason: '"$text" is not a date')
          : null;
      dates[entryId] = EntryDatesView(
        start: current.start,
        endKind: current.endKind,
        end: current.end,
        startDraft: field == DateFieldView.start ? draft : current.startDraft,
        endDraft: field == DateFieldView.end ? draft : current.endDraft,
      );
    }
    return _intent('setDate $entryId ${field.name} $text');
  }

  @override
  Future<ChangeView> setItemsInRow(String sectionId, {required bool inRow}) =>
      _intent('setItemsInRow $sectionId $inRow');

  @override
  List<String> fieldOrder() => const [];

  @override
  List<String> ownFields() => const [];

  @override
  PageBlocksView pageBlocks() => blocks;

  @override
  EntryDatesView entryDates(String entryId) =>
      dates[entryId] ?? const EntryDatesView(endKind: DateEndView.none);

  @override
  ContactView? contact(String contactId) => contacts[contactId];

  @override
  TagLineView? tagLine(String nodeId) =>
      tagLines[nodeId] ??
      tagLines.values
          .where((line) => line.tags.any((tag) => tag.id == nodeId))
          .firstOrNull;

  @override
  SectionInfoView? sectionInfo(String sectionId) => sectionInfos[sectionId];

  @override
  Future<ChangeView> setIncluded(String nodeId, {required bool included}) {
    if (included) {
      hiddenNodes.remove(nodeId);
    } else {
      hiddenNodes.add(nodeId);
    }
    if (nodeId == 'contacts') contactsHidden = !included;
    undoLabel = included ? 'Show' : 'Hide';
    return _intent('setIncluded $nodeId $included');
  }

  @override
  Future<ChangeView> moveUp(String nodeId) => _intent('moveUp $nodeId');

  @override
  Future<ChangeView> moveDown(String nodeId) => _intent('moveDown $nodeId');

  @override
  Future<FlushOutcome> saveNow() async {
    calls.add('saveNow');
    return FlushOutcome.saved;
  }

  @override
  Future<ChangeView> undo() => _intent('undo');

  @override
  Future<ChangeView> redo() => _intent('redo');

  @override
  Future<HistoryLabelsView> historyLabels() async =>
      HistoryLabelsView(undoLabel: undoLabel, redoLabel: redoLabel);

  @override
  Future<FlushOutcome> flushIfDue() async {
    calls.add('flushIfDue');
    return FlushOutcome.notDue;
  }

  @override
  Future<SaveStatusView> saveStatus() async => status.save;

  @override
  Future<CheckReportView> checkReport() async => report;

  @override
  Future<DesignView> design() async => designValue;

  @override
  Future<ChangeView> setDesign(DesignPatchView patch) {
    final current = designValue;
    designValue = DesignView(
      themeId: patch.themeId ?? current.themeId,
      themeName: patch.themeId == null
          ? current.themeName
          : '${patch.themeId![0].toUpperCase()}${patch.themeId!.substring(1)}',
      page: patch.page ?? current.page,
      density: patch.density ?? current.density,
      fitToOnePage: patch.fitToOnePage ?? current.fitToOnePage,
      font: patch.font == null
          ? current.font
          : (patch.font!.isEmpty ? null : patch.font),
      accent: patch.customAccent != null
          ? AccentView.custom
          : patch.accent ?? current.accent,
      customAccent: patch.customAccent ?? current.customAccent,
    );
    undoLabel = 'Change design';
    return _intent('setDesign');
  }

  @override
  Future<LanguagesView> languages() async => languagesValue;

  @override
  Future<ChangeView> selectLanguage(String language) {
    languagesValue = LanguagesView(
      current: language,
      primary: languagesValue.primary,
      all: languagesValue.all,
    );
    return _intent('selectLanguage $language', selection: true);
  }

  @override
  Future<UntranslatedView?> untranslated() async => untranslatedValue;

  @override
  Future<IncludedTreeView> includedTree() async {
    final nodes = [
      for (final row in sections)
        IncludedNodeView(
          id: row.id,
          label: row.label,
          ticked: !hiddenNodes.contains(row.id),
          shown: !hiddenNodes.contains(row.id),
          depth: 0,
        ),
    ];
    return IncludedTreeView(
      versionName: versions.firstWhere((row) => row.open).name,
      shown: nodes.where((node) => node.shown).length,
      total: nodes.length,
      nodes: nodes,
    );
  }

  @override
  Future<String> jobText() async => job;

  @override
  Future<ChangeView> setJobText(String text) {
    job = text;
    return _intent('setJobText $text');
  }

  @override
  Future<KeywordMatchView?> keywordMatch() async =>
      job.trim().isEmpty ? null : match;

  @override
  Future<ExportedPdfView> exportPdf(String folder) async {
    calls.add('exportPdf $folder');
    final error = exportError;
    if (error != null) throw error;
    return ExportedPdfView(
      fileName: 'Alex Morgan - Senior.pdf',
      path: '$folder/Alex Morgan - Senior.pdf',
    );
  }

  /// What the inspector actions answer; tests set them.
  String plainTextValue = 'Alex Morgan\nSenior Data Engineer';
  int fitUnticked = 6;
  CustomizationView customizationValue = const CustomizationView(
    themeName: 'Standard',
    heading: HeadingChoiceView.rule,
    bullet: BulletView.dot,
    sectionGap: 14,
    sectionGapMin: 0,
    sectionGapMax: 40,
    lineHeight: 1.45,
    lineHeightMin: 1,
    lineHeightMax: 2,
  );
  final List<String> ignoredKeywords = [];
  final List<String> savedThemes = [];

  @override
  Future<ChangeView> ignoreKeyword(String keyword, {required bool ignored}) {
    if (ignored) {
      ignoredKeywords.add(keyword);
      final current = match;
      if (current != null) {
        match = KeywordMatchView(
          matched: current.matched,
          matchedKeywords: current.matchedKeywords,
          total: current.total - 1,
          titleMissing: current.titleMissing,
          missing: [
            for (final word in current.missing)
              if (word != keyword) word,
          ],
          elsewhere: current.elsewhere,
        );
      }
    }
    undoLabel = ignored ? 'Ignore keyword' : 'Count keyword';
    return _intent('ignoreKeyword $keyword $ignored');
  }

  @override
  Future<ChangeView> includeKeyword(String keyword) {
    final current = match;
    if (current != null) {
      match = KeywordMatchView(
        matched: current.matched + 1,
        matchedKeywords: [...current.matchedKeywords, keyword],
        total: current.total,
        titleMissing: current.titleMissing,
        missing: current.missing,
        elsewhere: [
          for (final hidden in current.elsewhere)
            if (hidden.keyword != keyword) hidden,
        ],
      );
    }
    undoLabel = 'Include keyword';
    return _intent('includeKeyword $keyword');
  }

  @override
  Future<FitToJobView> fitToJob() async {
    undoLabel = 'Fit to the job';
    return FitToJobView(
      change: await _intent('fitToJob'),
      unticked: fitUnticked,
    );
  }

  @override
  Future<String> plainText() async => plainTextValue;

  @override
  Future<CustomizationView> customization() async => customizationValue;

  @override
  Future<ChangeView> customize(CustomizationPatchView patch) {
    final current = customizationValue;
    customizationValue = CustomizationView(
      themeName: current.themeName,
      heading: patch.heading ?? current.heading,
      bullet: patch.bullet ?? current.bullet,
      sectionGap: patch.sectionGap ?? current.sectionGap,
      sectionGapMin: current.sectionGapMin,
      sectionGapMax: current.sectionGapMax,
      lineHeight: patch.lineHeight ?? current.lineHeight,
      lineHeightMin: current.lineHeightMin,
      lineHeightMax: current.lineHeightMax,
    );
    final design = designValue;
    designValue = DesignView(
      themeName: design.themeName,
      page: design.page,
      density: design.density,
      fitToOnePage: design.fitToOnePage,
      font: design.font,
      accent: design.accent,
      customAccent: design.customAccent,
    );
    undoLabel = 'Customize theme';
    return _intent('customize ${patch.heading?.name} ${patch.bullet?.name}');
  }

  @override
  Future<void> saveTheme(String path, String name) async {
    calls.add('saveTheme $path $name');
    savedThemes.add(path);
  }

  @override
  Future<ChangeView> importTheme(String path) {
    final design = designValue;
    designValue = DesignView(
      themeName: 'Imported',
      page: design.page,
      density: design.density,
      fitToOnePage: design.fitToOnePage,
      font: design.font,
      accent: design.accent,
      customAccent: design.customAccent,
    );
    return _intent('importTheme $path');
  }

  // -------------------------------------------------------------------------------------
  // Versions, languages and history

  /// The languages as the dialogs list them.
  List<LanguageRowView> languageRowsValue = const [
    LanguageRowView(tag: 'en', primary: true, exported: true, untranslated: 0),
    LanguageRowView(tag: 'de', primary: false, exported: true, untranslated: 0),
  ];

  /// The texts the open language lacks.
  List<UntranslatedTextView> untranslatedTextsValue = const [];

  /// The saved states, newest first.
  List<SnapshotView> snapshots = const [];

  /// What a preview of each state says, by state id.
  final Map<String, StatePreviewView> previews = {};

  int _created = 0;

  List<VersionRowView> _withOpen(String? id) => [
    for (final row in versions)
      VersionRowView(
        id: row.id,
        name: row.name,
        score: row.score,
        open: row.id == id,
      ),
  ];

  @override
  Future<ChangeView> createVersion({
    required String name,
    required VersionStartView start,
    String? like,
    String? jobText,
  }) {
    final id = 'created${++_created}';
    versions = [
      ..._withOpen(null),
      VersionRowView(id: id, name: name, score: 90, open: true),
    ];
    if (jobText != null && jobText.isNotEmpty) job = jobText;
    undoLabel = 'New version';
    return _intent(
      'createVersion $name ${start.name} ${like ?? '-'} ${jobText ?? '-'}',
      selection: true,
    );
  }

  @override
  Future<ChangeView> duplicateVersion(String versionId) {
    final source = versions.firstWhere((row) => row.id == versionId);
    final id = 'created${++_created}';
    versions = [
      ..._withOpen(null),
      VersionRowView(
        id: id,
        name: '${source.name} copy',
        score: source.score,
        open: true,
      ),
    ];
    undoLabel = 'Duplicate version';
    return _intent('duplicateVersion $versionId', selection: true);
  }

  @override
  Future<ChangeView> removeVersion(String versionId) {
    if (versions.length == 1) {
      throw const BridgeError(
        kind: BridgeErrorKind.core,
        message: 'the last version cannot be removed',
      );
    }
    final index = versions.indexWhere((row) => row.id == versionId);
    final wasOpen = versions[index].open;
    final rest = [...versions]..removeAt(index);
    versions = rest;
    if (wasOpen) versions = _withOpen(rest[index == 0 ? 0 : index - 1].id);
    undoLabel = 'Delete version';
    return _intent('removeVersion $versionId', selection: wasOpen);
  }

  /// The name of the open resume; opening a resume of the library takes its name.
  String resumeName = 'Data engineer';

  @override
  Future<ChangeView> renameResume(String name) {
    resumeName = name;
    undoLabel = 'Rename resume';
    return _intent('renameResume $name');
  }

  @override
  Future<ChangeView> renameVersion(String versionId, String name) {
    versions = [
      for (final row in versions)
        row.id == versionId
            ? VersionRowView(
                id: row.id,
                name: name,
                score: row.score,
                open: row.open,
              )
            : row,
    ];
    undoLabel = 'Rename version';
    return _intent('renameVersion $versionId $name');
  }

  @override
  Future<List<LanguageRowView>> languageRows() async => languageRowsValue;

  void _languagesChanged() {
    languagesValue = LanguagesView(
      current: languageRowsValue.any((row) => row.tag == languagesValue.current)
          ? languagesValue.current
          : languagesValue.primary,
      primary: languagesValue.primary,
      all: [for (final row in languageRowsValue) row.tag],
    );
  }

  @override
  Future<ChangeView> addLanguage(String language) {
    languageRowsValue = [
      ...languageRowsValue,
      LanguageRowView(
        tag: language,
        primary: false,
        exported: false,
        untranslated: 3,
      ),
    ];
    _languagesChanged();
    undoLabel = 'Add language';
    return _intent('addLanguage $language');
  }

  @override
  Future<ChangeView> removeLanguage(String language) {
    languageRowsValue = [
      for (final row in languageRowsValue)
        if (row.tag != language) row,
    ];
    _languagesChanged();
    undoLabel = 'Remove language';
    return _intent('removeLanguage $language');
  }

  @override
  Future<ChangeView> setExportedLanguages(List<String> languages) {
    languageRowsValue = [
      for (final row in languageRowsValue)
        LanguageRowView(
          tag: row.tag,
          primary: row.primary,
          exported: languages.contains(row.tag),
          untranslated: row.untranslated,
        ),
    ];
    undoLabel = 'Change exported languages';
    return _intent('setExportedLanguages ${languages.join(',')}');
  }

  @override
  Future<List<UntranslatedTextView>> untranslatedTexts() async =>
      untranslatedTextsValue;

  @override
  Future<void> markState() async {
    calls.add('markState');
    snapshots = [
      SnapshotView(
        id: 'marked${snapshots.length + 1}',
        reason: SnapshotReasonView.marked,
        detail: 'Marked with \u2318S',
        createdMs: DateTime.now().millisecondsSinceEpoch,
      ),
      ...snapshots,
    ];
  }

  @override
  Future<List<SnapshotView>> history() async => snapshots;

  @override
  Future<StatePreviewView> previewState(String snapshotId) async {
    calls.add('previewState $snapshotId');
    return previews[snapshotId] ??
        StatePreviewView(
          sceneJson: sceneJson,
          differs: const DiffSummaryView(
            bullets: 0,
            entries: 0,
            skills: 0,
            sections: 0,
            texts: 0,
            versions: 0,
            languages: 0,
          ),
        );
  }

  @override
  Future<ChangeView> restoreState(String snapshotId) {
    undoLabel = 'Restore state';
    return _intent('restoreState $snapshotId');
  }
}
