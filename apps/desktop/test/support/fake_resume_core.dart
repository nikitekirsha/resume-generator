import 'dart:convert';
import 'dart:typed_data';

import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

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

/// A core that answers from memory; no native library is involved.
final class FakeResumeCore implements ResumeCore {
  FakeResumeCore({FakeCoreSession? session, this.entries, this.outlineSource})
    : session = session ?? FakeCoreSession();

  final FakeCoreSession session;
  final List<LibraryEntry>? entries;

  /// Serves outlines instead of the default square.
  final Future<List<GlyphOutline>> Function(List<GlyphRequest>)? outlineSource;
  final List<String> openedFolders = [];
  final List<List<GlyphRequest>> glyphBatches = [];
  bool sampleRequested = false;

  @override
  Future<CoreLibrary> openLibrary(String folder) async {
    openedFolders.add(folder);
    return _FakeLibrary(this);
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
  PhoneInputView readPhone(String text, {String? region}) {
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
  List<SuggestionView> suggestTerms(String prefix, {int limit = 6}) => [
    for (final term in vocabulary)
      if (term.toLowerCase().startsWith(prefix.toLowerCase()))
        SuggestionView(name: term),
  ].take(limit).toList();

  @override
  Future<List<ThemeOption>> builtInThemes() async => const [
    ThemeOption(id: 'standard', name: 'Standard'),
    ThemeOption(id: 'classic', name: 'Classic'),
    ThemeOption(id: 'minimal', name: 'Minimal'),
  ];

  @override
  Future<List<String>> bundledFonts() async => const ['Arimo', 'Inter'];
}

final class _FakeLibrary implements CoreLibrary {
  const _FakeLibrary(this._core);

  final FakeResumeCore _core;

  @override
  Future<List<LibraryEntry>> list() async =>
      _core.entries ??
      [
        const LibraryEntry(
          id: 'resume000001',
          name: 'Data engineer',
          file: 'data-engineer.json',
          damaged: false,
          modifiedUnixMs: 1,
          versions: [],
        ),
      ];

  @override
  Future<String?> createSampleIfEmpty() async {
    _core.sampleRequested = true;
    return null;
  }

  @override
  Future<CoreSession> openSession(String resumeId) async => _core.session;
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
    contactsCount: 5,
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
  Future<ChangeView> moveBefore(String nodeId, String? before) =>
      _intent('moveBefore $nodeId $before');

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
  ) async => _intent('replaceContact $contactId ${input.kind.name}');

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
  Future<ChangeView> undo() => _intent('undo');

  @override
  Future<ChangeView> redo() => _intent('redo');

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
      accent: patch.accent ?? current.accent,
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
}
