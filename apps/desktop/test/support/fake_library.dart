import 'dart:async';
import 'dart:typed_data';

import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

import 'fake_agents.dart';
import 'fake_fill_form.dart';

/// A 1 by 1 white PNG: what the fake core answers a thumbnail request with.
final Uint8List whitePng = Uint8List.fromList(const [
  0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, //
  0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
  0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00,
  0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xFF, 0xFF, 0x3F,
  0x00, 0x05, 0xFE, 0x02, 0xFE, 0xDC, 0xCC, 0x59, 0xE7, 0x00, 0x00, 0x00,
  0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
]);

/// A resume of the fake library.
LibraryEntry fakeResume(
  String id,
  String name, {
  int versions = 1,
  bool archived = false,
  int modifiedUnixMs = 1,
  int? lastOpenedUnixMs,
}) => LibraryEntry(
  id: id,
  name: name,
  file: '${name.toLowerCase().replaceAll(' ', '-')}.json',
  damaged: false,
  modifiedUnixMs: modifiedUnixMs,
  versions: [
    for (var i = 0; i < versions; i++)
      LibraryVersion(
        id: 'v$id$i',
        name: i == 0 ? 'Main' : 'Version $i',
        score: 90,
      ),
  ],
  archived: archived,
  lastOpenedUnixMs: lastOpenedUnixMs,
  pendingImport: false,
);

/// The text of the sample import: two jobs, one date to confirm and 14 skills in one line.
const String sampleImportText = 'Alex Morgan\nSenior Data Engineer\n…';

/// The draft the fake core reads from [sampleImportText]: the design's review.
PendingImportView fakePending({
  String id = 'draft00000001',
  String name = 'alex-morgan-cv.pdf',
  ImportSourceKindView source = ImportSourceKindView.pdf,
  bool withDoubts = true,
}) {
  const dates = DoubtView(
    id: 1,
    kind: DoubtKindView.ambiguousDate,
    message: 'Clinic Labs: end date reads “02/21”',
    detail: 'Looks like February 2021. Confirm or edit.',
    node: 'entry00001',
    suggestedDates: DateRangeView(
      start: PartialDateView(year: 2018, month: 6),
      endKind: DateEndView.date,
      end: PartialDateView(year: 2021, month: 2),
    ),
    suggestedGroups: [],
  );
  const skills = DoubtView(
    id: 2,
    kind: DoubtKindView.groupedSkills,
    message: '14 skills in one line. Group them?',
    detail: '',
    node: 'group00001',
    suggestedGroups: [
      SkillGroupingView(
        label: 'Languages',
        skills: ['Python', 'SQL', 'Scala', 'Go'],
      ),
      SkillGroupingView(
        label: 'Data',
        skills: ['Spark', 'Flink', 'Kafka', 'dbt', 'Airflow'],
      ),
      SkillGroupingView(
        label: 'Cloud',
        skills: ['AWS', 'GCP', 'Terraform', 'Docker', 'Kubernetes'],
      ),
    ],
  );
  return PendingImportView(
    id: id,
    name: name,
    source: source,
    sections: 6,
    toCheck: withDoubts ? 2 : 0,
    summary: withDoubts ? '6 sections, 2 need a look' : '6 sections',
    pages: source == ImportSourceKindView.pdf ? 1 : null,
    words: 120,
    rows: [
      const ReviewRowView(
        kind: ReviewRowKindView.name,
        summary: 'Alex Morgan',
        needsCheck: false,
        doubts: [],
      ),
      const ReviewRowView(
        kind: ReviewRowKindView.headline,
        summary: 'Senior Data Engineer',
        needsCheck: false,
        doubts: [],
      ),
      const ReviewRowView(
        kind: ReviewRowKindView.contacts,
        summary: 'email · phone (formatted +49 1512 3456789) · 2 links',
        needsCheck: false,
        doubts: [],
      ),
      ReviewRowView(
        kind: ReviewRowKindView.section,
        sectionId: 'section0002',
        sectionKind: SectionKindView.experience,
        summary: '3 jobs',
        needsCheck: withDoubts,
        doubts: [if (withDoubts) dates],
      ),
      ReviewRowView(
        kind: ReviewRowKindView.section,
        sectionId: 'section0003',
        sectionKind: SectionKindView.skills,
        summary: '14 skills',
        needsCheck: withDoubts,
        doubts: [if (withDoubts) skills],
      ),
      const ReviewRowView(
        kind: ReviewRowKindView.section,
        sectionId: 'section0004',
        sectionKind: SectionKindView.education,
        summary: 'BSc Computer Science · TU Berlin · 2012–2016',
        needsCheck: false,
        doubts: [],
      ),
      const ReviewRowView(
        kind: ReviewRowKindView.notes,
        summary: '2 lines',
        needsCheck: false,
        doubts: [],
      ),
    ],
    notes: const ['Draft v2', 'Ref. 2231'],
  );
}

/// The library of the fake core: a list that the calls change the way the core's would.
final class FakeLibrary extends Object
    with FakeAgentLibrary
    implements CoreLibrary {
  /// A library holding [entries].
  FakeLibrary(List<LibraryEntry> entries) : entries = [...entries];

  /// What the library holds, newest first.
  final List<LibraryEntry> entries;

  /// The pending imports the core can give back, by id.
  final Map<String, PendingImportView> pending = {};

  /// The text each pending import was read from.
  final Map<String, String> originals = {};

  /// Fails reading with this error when set.
  BridgeError? importFailure;

  /// What the next read gives; the sample review when null.
  PendingImportView? nextDraft;

  /// Calls that changed something, as `name argument`.
  final List<String> calls = [];

  /// The resume the next [createFromImport] and [createBlank] return.
  String createdId = 'resume000099';

  /// Whether the sample resume was requested.
  bool sampleRequested = false;

  final List<String> openedSessions = [];

  /// The resume the Fill a form window reads, whichever id it asks for.
  FakeFillForm fillForm = FakeFillForm();

  /// The ids the Fill a form window read.
  final List<String> openedFillForms = [];
  CoreSession Function(String id)? sessionFor;

  /// The settings the library was given, oldest first.
  final List<SettingsView> appliedSettings = [];

  /// What [storageStats] answers.
  StorageStatsView stats = const StorageStatsView(
    resumes: 3,
    versions: 7,
    bytes: 41000000,
    snapshots: 126,
  );

  /// Fails [backUpNow], [restoreFromBackup], [clearHistory] and [moveDataFolder] with this
  /// error when set.
  BridgeError? storageFailure;

  /// What [restoreFromBackup] answers.
  RestoreView restoreResult = const RestoreView(
    added: [],
    replaced: [],
    unreadable: [],
  );

  /// What [moveDataFolder] answers.
  MoveOutcomeView moveOutcome = const MoveOutcomeView(
    moved: true,
    files: 12,
    resumesInTarget: 0,
  );

  /// How many history snapshots [clearHistory] reports.
  int clearedSnapshots = 126;

  /// When [backUpNow] says the backup was made, in milliseconds since 1970.
  int backupTakenUnixMs = 1;

  @override
  Future<void> applySettings(SettingsView settings) async {
    appliedSettings.add(settings);
  }

  @override
  Future<StorageStatsView> storageStats() async => stats;

  @override
  Future<BackupView> backUpNow(String folder) async {
    calls.add('backUpNow $folder');
    final failure = storageFailure;
    if (failure != null) throw failure;
    return BackupView(
      path: '$folder/Resume Generator backup.zip',
      takenUnixMs: backupTakenUnixMs,
      removed: 0,
    );
  }

  @override
  Future<RestoreView> restoreFromBackup(String zip) async {
    calls.add('restoreFromBackup $zip');
    final failure = storageFailure;
    if (failure != null) throw failure;
    return restoreResult;
  }

  @override
  Future<int> clearHistory() async {
    calls.add('clearHistory');
    final failure = storageFailure;
    if (failure != null) throw failure;
    return clearedSnapshots;
  }

  @override
  Future<void> cleanUp() async {
    calls.add('cleanUp');
  }

  @override
  Future<MoveOutcomeView> moveDataFolder(String folder) async {
    calls.add('moveDataFolder $folder');
    final failure = storageFailure;
    if (failure != null) throw failure;
    return moveOutcome;
  }

  @override
  Future<List<LibraryEntry>> list() async => [...entries];

  @override
  Future<String?> createSampleIfEmpty() async {
    sampleRequested = true;
    return null;
  }

  /// The names the fake gives the example resumes, as the core names them.
  static const List<String> exampleNames = [
    'Example: Product designer',
    'Example: Backend engineer, German and English',
    'Example: Data analyst, Spanish',
  ];

  @override
  Future<List<String>> addExamplesIfEmpty() async {
    calls.add('addExamplesIfEmpty');
    if (entries.isNotEmpty) return const [];
    final ids = [
      for (var i = 0; i < exampleNames.length; i++) 'example00000$i',
    ];
    for (var i = 0; i < ids.length; i++) {
      entries.add(fakeResume(ids[i], exampleNames[i], versions: 2));
    }
    return ids;
  }

  @override
  Future<LibraryListing> listView(
    LibraryFilterView filter,
    String query,
  ) async {
    final words = query
        .toLowerCase()
        .split(RegExp(r'\s+'))
        .where((word) => word.isNotEmpty)
        .toList();
    bool matches(LibraryEntry entry) {
      final haystack =
          '${entry.name} ${entry.versions.map((v) => v.name).join(' ')}'
              .toLowerCase();
      return words.every(haystack.contains);
    }

    bool inFilter(LibraryEntry entry) => switch (filter) {
      LibraryFilterView.all => !entry.archived,
      LibraryFilterView.recent =>
        !entry.archived && entry.lastOpenedUnixMs != null,
      LibraryFilterView.archived => entry.archived,
    };
    return LibraryListing(
      entries: [
        for (final entry in entries)
          if (inFilter(entry) && matches(entry)) entry,
      ],
      allCount: entries.where((entry) => !entry.archived).length,
      archivedCount: entries.where((entry) => entry.archived).length,
    );
  }

  @override
  Future<String> createBlank({String name = '', String language = 'en'}) async {
    calls.add('createBlank $name $language');
    entries.insert(
      0,
      fakeResume(createdId, name.isEmpty ? 'Untitled resume' : name),
    );
    return createdId;
  }

  @override
  Future<String> duplicate(String resumeId) async {
    calls.add('duplicate $resumeId');
    final source = entries.firstWhere((entry) => entry.id == resumeId);
    const copyId = 'resume000077';
    entries.insert(
      0,
      fakeResume(
        copyId,
        '${source.name} copy',
        versions: source.versions.length,
      ),
    );
    return copyId;
  }

  void _replace(String id, LibraryEntry Function(LibraryEntry entry) change) {
    final at = entries.indexWhere((entry) => entry.id == id);
    if (at >= 0) entries[at] = change(entries[at]);
  }

  @override
  Future<void> rename(String resumeId, String name) async {
    calls.add('rename $resumeId $name');
    _replace(
      resumeId,
      (e) => LibraryEntry(
        id: e.id,
        name: name,
        file: e.file,
        damaged: e.damaged,
        modifiedUnixMs: e.modifiedUnixMs,
        versions: e.versions,
        archived: e.archived,
        lastOpenedUnixMs: e.lastOpenedUnixMs,
        source: e.source,
        pendingImport: e.pendingImport,
      ),
    );
  }

  @override
  Future<void> setArchived(String resumeId, {required bool archived}) async {
    calls.add('setArchived $resumeId $archived');
    _replace(
      resumeId,
      (e) => LibraryEntry(
        id: e.id,
        name: e.name,
        file: e.file,
        damaged: e.damaged,
        modifiedUnixMs: e.modifiedUnixMs,
        versions: e.versions,
        archived: archived,
        lastOpenedUnixMs: e.lastOpenedUnixMs,
        source: e.source,
        pendingImport: e.pendingImport,
      ),
    );
  }

  @override
  Future<void> moveToTrash(String resumeId) async {
    calls.add('moveToTrash $resumeId');
    entries.removeWhere((entry) => entry.id == resumeId);
  }

  @override
  Future<Uint8List> thumbnail(String resumeId, int width) async => whitePng;

  @override
  Future<ExportedPdfView> exportPdf(String resumeId, String folder) async {
    calls.add('exportPdf $resumeId');
    return ExportedPdfView(
      fileName: 'Alex Morgan.pdf',
      path: '$folder/Alex Morgan.pdf',
    );
  }

  @override
  Future<ExportedFileView> exportJson(String resumeId, String folder) async {
    calls.add('exportJson $resumeId');
    return ExportedFileView(
      fileName: 'Data engineer.json',
      path: '$folder/Data engineer.json',
    );
  }

  Stream<ImportEventView> _read(
    String name,
    ImportSourceKindView source,
    String text,
  ) async* {
    const steps = ImportStepView.values;
    for (final step in steps) {
      yield ImportEventView(
        progress: ImportProgressView(step: step, finished: false),
      );
      yield ImportEventView(
        progress: ImportProgressView(
          step: step,
          finished: true,
          pages:
              step == ImportStepView.readText &&
                  source == ImportSourceKindView.pdf
              ? 1
              : null,
        ),
      );
    }
    final failure = importFailure;
    if (failure != null) {
      yield ImportEventView(failure: failure);
      return;
    }
    final draft = nextDraft ?? fakePending(name: name, source: source);
    pending[draft.id] = draft;
    originals[draft.id] = text;
    entries.insert(
      0,
      LibraryEntry(
        id: draft.id,
        name: draft.name,
        file: '',
        damaged: false,
        modifiedUnixMs: 1,
        versions: const [],
        archived: false,
        source: draft.source,
        pendingImport: true,
        reviewSummary: draft.summary,
        reviewToCheck: draft.toCheck,
      ),
    );
    yield ImportEventView(finished: draft);
  }

  @override
  Stream<ImportEventView> readImportText(String text) =>
      _read('Untitled import', ImportSourceKindView.text, text);

  @override
  Stream<ImportEventView> readImportFile(String path) {
    final name = path.split('/').last;
    final source = switch (name.split('.').last.toLowerCase()) {
      'pdf' => ImportSourceKindView.pdf,
      'docx' => ImportSourceKindView.docx,
      'zip' => ImportSourceKindView.linkedInZip,
      'json' => ImportSourceKindView.json,
      _ => ImportSourceKindView.text,
    };
    return _read(name, source, 'Text of $name');
  }

  @override
  Future<PendingImportView> pendingImport(String id) async => pending[id]!;

  @override
  Future<String> pendingImportText(String id) async => originals[id] ?? '';

  PendingImportView _without(String id, int doubt) {
    final draft = pending[id]!;
    final rows = [
      for (final row in draft.rows)
        ReviewRowView(
          kind: row.kind,
          sectionId: row.sectionId,
          sectionKind: row.sectionKind,
          summary: row.summary,
          needsCheck: row.doubts.any((d) => d.id != doubt) && row.needsCheck,
          doubts: [
            for (final d in row.doubts)
              if (d.id != doubt) d,
          ],
        ),
    ];
    final toCheck = rows.where((row) => row.needsCheck).length;
    return pending[id] = PendingImportView(
      id: draft.id,
      name: draft.name,
      source: draft.source,
      sections: draft.sections,
      toCheck: toCheck,
      summary: toCheck == 0
          ? '${draft.sections} sections'
          : '${draft.sections} sections, $toCheck need a look',
      pages: draft.pages,
      words: draft.words,
      rows: rows,
      notes: draft.notes,
    );
  }

  @override
  Future<PendingImportView> confirmDoubt(String id, int doubt) async {
    calls.add('confirmDoubt $doubt');
    return _without(id, doubt);
  }

  @override
  Future<PendingImportView> resolveDoubtDates(
    String id,
    int doubt, {
    required String start,
    required String end,
  }) async {
    calls.add('resolveDoubtDates $doubt $start|$end');
    if (end == 'soon') {
      throw const BridgeError(
        kind: BridgeErrorKind.invalidArgument,
        message: '“soon” is not a date',
      );
    }
    return _without(id, doubt);
  }

  @override
  Future<PendingImportView> resolveDoubtText(
    String id,
    int doubt,
    String value,
  ) async {
    calls.add('resolveDoubtText $doubt $value');
    return _without(id, doubt);
  }

  @override
  Future<PendingImportView> dismissDoubt(String id, int doubt) async {
    calls.add('dismissDoubt $doubt');
    return _without(id, doubt);
  }

  @override
  Future<PendingImportView> removeProposedGroup(
    String id,
    int doubt,
    int index,
  ) async {
    calls.add('removeProposedGroup $doubt $index');
    final draft = pending[id]!;
    final rows = [
      for (final row in draft.rows)
        ReviewRowView(
          kind: row.kind,
          sectionId: row.sectionId,
          sectionKind: row.sectionKind,
          summary: row.summary,
          needsCheck: row.needsCheck,
          doubts: [
            for (final d in row.doubts)
              if (d.id == doubt)
                DoubtView(
                  id: d.id,
                  kind: d.kind,
                  message: d.message,
                  detail: d.detail,
                  node: d.node,
                  suggestedGroups: [
                    for (var i = 0; i < d.suggestedGroups.length; i++)
                      if (i != index) d.suggestedGroups[i],
                  ],
                )
              else
                d,
          ],
        ),
    ];
    return pending[id] = PendingImportView(
      id: draft.id,
      name: draft.name,
      source: draft.source,
      sections: draft.sections,
      toCheck: draft.toCheck,
      summary: draft.summary,
      pages: draft.pages,
      words: draft.words,
      rows: rows,
      notes: draft.notes,
    );
  }

  @override
  Future<String> createFromImport(String id) async {
    calls.add('createFromImport $id');
    pending.remove(id);
    entries.removeWhere((entry) => entry.id == id);
    entries.insert(0, fakeResume(createdId, 'Alex Morgan'));
    return createdId;
  }

  @override
  Future<void> discardImport(String id) async {
    calls.add('discardImport $id');
    pending.remove(id);
    entries.removeWhere((entry) => entry.id == id);
  }

  @override
  Future<CoreFillForm> openFillForm(String resumeId) async {
    openedFillForms.add(resumeId);
    return fillForm;
  }

  @override
  Future<CoreSession> openSession(String resumeId) async {
    openedSessions.add(resumeId);
    return sessionFor!(resumeId);
  }
}
