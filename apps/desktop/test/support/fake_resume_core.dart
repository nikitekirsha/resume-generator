import 'dart:convert';
import 'dart:typed_data';

import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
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
  FakeResumeCore({FakeCoreSession? session, this.entries})
    : session = session ?? FakeCoreSession();

  final FakeCoreSession session;
  final List<LibraryEntry>? entries;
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

final class FakeCoreSession implements CoreSession {
  FakeCoreSession({String? sceneJson, StatusBarView? status})
    : sceneJson = sceneJson ?? sampleSceneJson(),
      status = status ?? savedStatus;

  String sceneJson;
  StatusBarView status;
  int revision = 0;
  final List<String> calls = [];
  ChangeView nextChange = changeOf();

  @override
  Future<PageSnapshot> page() async => PageSnapshot(
    sceneJson: sceneJson,
    pages: 1,
    words: status.words,
    overflowingFields: 0,
    documentRevision: revision,
  );

  @override
  Future<OutlineView> outline() async => const OutlineView(
    contactsCount: 5,
    contactsHidden: false,
    sections: [],
    versions: [
      VersionRowView(id: 'version00001', name: 'Senior', score: 92, open: true),
    ],
  );

  @override
  Future<StatusBarView> statusBar() async => status;

  @override
  Future<CheckSummary> checkSummary() async => const CheckSummary(
    score: 92,
    ready: true,
    errors: 0,
    hints: 2,
    passes: 10,
  );

  Future<ChangeView> _intent(String call) async {
    calls.add(call);
    revision = nextChange.documentRevision;
    return nextChange;
  }

  @override
  Future<ChangeView> selectVersion(String versionId) =>
      _intent('selectVersion $versionId');

  @override
  Future<ChangeView> setSharedText(String field, String value) =>
      _intent('setSharedText $field $value');

  @override
  Future<ChangeView> setIncluded(String nodeId, {required bool included}) =>
      _intent('setIncluded $nodeId $included');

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
}
