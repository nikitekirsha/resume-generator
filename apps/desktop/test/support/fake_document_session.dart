import 'dart:convert';
import 'dart:async';
import 'dart:ui';

import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_page/rg_page.dart';

import 'fake_resume_core.dart';
import 'scene_hit.dart';

/// A bullet of the fake document.
final class FakeBullet {
  FakeBullet(this.id, this.text);
  final String id;
  String text;
}

/// An entry of the fake document.
final class FakeEntry {
  FakeEntry(this.id, this.title, this.bullets);
  final String id;
  String title;
  List<FakeBullet> bullets;
}

final class _Model {
  _Model(this.name, this.summary, this.entries);
  String name;
  String summary;
  List<FakeEntry> entries;

  _Model copy() => _Model(name, summary, [
    for (final entry in entries)
      FakeEntry(entry.id, entry.title, [
        for (final bullet in entry.bullets) FakeBullet(bullet.id, bullet.text),
      ]),
  ]);

  FakeBullet? bullet(String id) =>
      [for (final entry in entries) ...entry.bullets]
          .where((bullet) => bullet.id == id)
          .firstOrNull;

  FakeEntry? entryOf(String bulletId) => entries
      .where((entry) => entry.bullets.any((bullet) => bullet.id == bulletId))
      .firstOrNull;
}

final class _Step {
  _Step(this.label, this.before);
  final String label;
  final _Model before;
  _Model? after;
}

/// A session over a small document that lays itself out like the core does: monospaced text
/// wrapped at a fixed width, one scene run per line with source ranges in UTF-8 bytes, an
/// empty run for the empty field being edited, hit testing, undo with typing coalesced per
/// field, and the bullet intents (insert, split, paste lines, remove, move).
///
/// Fields: `header.name`, `summary01.prose` (multiline), `entry01.title`, and the bullets
/// `bullet01.bullet`, `bullet02.bullet`, `bullet03.bullet` of the entry `entry01`.
final class FakeDocumentSession extends FakeCoreSession {
  FakeDocumentSession() {
    _model = _Model(
      'Alex Morgan',
      'Data engineer with eight years of pipelines',
      [
        FakeEntry('entry01', 'Engineer', [
          FakeBullet('bullet01', 'Built the first'),
          FakeBullet('bullet02', 'Cut costs by half'),
          FakeBullet('bullet03', 'Led a team of four people daily'),
        ]),
      ],
    );
    sceneJson = _sceneJson();
  }

  /// Characters per line of a wrapped field.
  static const int columns = 24;

  /// Width of one character in points.
  static const double advance = 6;

  /// Height of a line in points; the line box is `lineBox`.
  static const double lineHeight = 12;
  static const double lineBox = 10;
  static const double fieldGap = 8;

  late _Model _model;
  final List<_Step> _undoSteps = [];
  final List<_Step> _redoSteps = [];
  String? _coalescing;
  String? editing;
  int _created = 3;
  SceneDocument? _parsed;

  /// The document's texts by field.
  Map<String, String> get texts => {
    'header.name': _model.name,
    'summary01.prose': _model.summary,
    for (final entry in _model.entries) ...{
      '${entry.id}.title': entry.title,
      for (final bullet in entry.bullets) '${bullet.id}.bullet': bullet.text,
    },
  };

  /// The ids of the bullets of the entry in order.
  List<String> get bulletIds => [
    for (final bullet in _model.entries.first.bullets) bullet.id,
  ];

  /// The texts of the bullets of the entry in order.
  List<String> get bulletTexts => [
    for (final bullet in _model.entries.first.bullets) bullet.text,
  ];

  /// How many steps undo would go through.
  int get undoDepth => _undoSteps.length;

  /// The fields whose text is the open version's own.
  final Set<String> ownTexts = {};

  /// The scene shows the hint of an empty contact line above the name.
  bool contactsHint = false;

  /// The calls to `setEditingField` in order.
  final List<String?> editingCalls = [];

  SceneDocument get scene => _parsed ??= SceneDocument.parse(sceneJson);

  /// A hidden node leaves the page blocks, as it leaves the page.
  @override
  Future<ChangeView> setIncluded(String nodeId, {required bool included}) {
    final change = super.setIncluded(nodeId, included: included);
    _changed();
    return change;
  }

  /// Shows or hides the hint of the empty contact line.
  void showContactsHint({required bool shown}) {
    contactsHint = shown;
    _changed();
  }

  // ---- layout

  String _sceneJson() {
    final items = <Map<String, Object?>>[];
    var top = 40.0;
    void field(String reference, String text, double x, {bool wrap = true}) {
      final lines = _lines(text, wrap ? columns : 1000);
      if (text.isEmpty && editing != reference) return;
      if (text.isEmpty) {
        items.add(_run(reference, '', x, top, 0, 0));
        top += lineHeight;
      }
      for (final line in lines) {
        items.add(
          _run(
            reference,
            text.substring(line.start, line.end),
            x,
            top,
            Utf8Offsets.fromUnit(text, line.start),
            Utf8Offsets.fromUnit(text, line.end),
          ),
        );
        top += lineHeight;
      }
      top += fieldGap;
    }

    if (contactsHint) {
      items.add(
        _run(
          'contacts',
          'Add email, phone or link',
          50,
          10,
          0,
          0,
          target: {'kind': 'value', 'node': 'contacts', 'value': 'email'},
          placeholder: true,
        ),
      );
    }
    field('header.name', _model.name, 50, wrap: false);
    items.add(
      _run(
        'entry01',
        '2020 - 2022',
        400,
        40,
        0,
        11,
        target: {'kind': 'value', 'node': 'entry01', 'value': 'dates'},
      ),
    );
    field('summary01.prose', _model.summary, 50);
    for (final entry in _model.entries) {
      field('${entry.id}.title', entry.title, 50, wrap: false);
      for (final bullet in entry.bullets) {
        field('${bullet.id}.bullet', bullet.text, 70);
      }
    }
    return jsonEncode({
      'pages': [
        {
          'size': {'width': 600.0, 'height': 800.0},
          'items': items,
        },
      ],
      'structure': <String, Object?>{},
      'lang': 'en',
      'title': _model.name,
      'author': _model.name,
    });
  }

  Map<String, Object?> _run(
    String field,
    String text,
    double x,
    double top,
    int startByte,
    int endByte, {
    Map<String, Object?>? target,
    bool placeholder = false,
  }) {
    final glyphs = <Map<String, Object?>>[];
    var byte = 0;
    var column = 0;
    for (final rune in text.runes) {
      final width = String.fromCharCode(rune).codeUnits.length == 1
          ? Utf8Offsets.length(String.fromCharCode(rune))
          : 4;
      glyphs.add({
        'id': 1,
        'x': x + column * advance,
        'dy': 0.0,
        'advance': advance,
        'cluster': {'start': byte, 'end': byte + width},
      });
      byte += width;
      column++;
    }
    return {
      'type': 'text',
      'font': 6,
      'size': 10.0,
      'color': '#111111',
      'origin': {'x': x, 'y': top + 8},
      'ascent': 8.0,
      'descent': 2.0,
      'text': text,
      'glyphs': glyphs,
      'source': {
        'target': target ?? {'kind': 'field', 'field': field},
        'range': {'start': startByte, 'end': endByte},
        'generated': false,
        if (placeholder) 'placeholder': true,
      },
    };
  }

  /// Greedy wrapping: breaks at the last space inside the line, which is not part of either
  /// line; a hard line break ends a line.
  static List<({int start, int end})> _lines(String text, int width) {
    final lines = <({int start, int end})>[];
    var start = 0;
    while (start <= text.length) {
      final newline = text.indexOf('\n', start);
      final paragraphEnd = newline < 0 ? text.length : newline;
      var lineStart = start;
      while (paragraphEnd - lineStart > width) {
        var cut = text.lastIndexOf(' ', lineStart + width);
        if (cut <= lineStart) cut = lineStart + width;
        lines.add((start: lineStart, end: cut));
        lineStart = text[cut] == ' ' ? cut + 1 : cut;
      }
      if (lineStart < paragraphEnd || paragraphEnd == start) {
        lines.add((start: lineStart, end: paragraphEnd));
      }
      if (newline < 0) break;
      start = newline + 1;
    }
    return lines.where((line) => text.isNotEmpty).toList();
  }

  void _changed() {
    revision++;
    sceneJson = _sceneJson();
    _parsed = null;
  }

  // ---- reading

  @override
  void setEditingField(String? field) {
    editingCalls.add(field);
    editing = field;
    sceneJson = _sceneJson();
    _parsed = null;
  }

  @override
  TextHitView? hitTest(int page, double x, double y) =>
      SceneHit.hitTest(scene, page, Offset(x, y));

  @override
  PageRectView? caretRect(TextTargetView target, int offset) =>
      SceneHit.caret(scene, target.reference, offset);

  @override
  List<PageRectView> selectionRects(
    TextTargetView target,
    int start,
    int end,
  ) => SceneHit.selection(scene, target.reference, start, end);

  @override
  EditableFieldView? editableField(String field) {
    final text = texts[field];
    if (text == null) return null;
    final id = field.split('.').first;
    final entry = _model.entryOf(id);
    final index = entry?.bullets.indexWhere((bullet) => bullet.id == id) ?? -1;
    return EditableFieldView(
      field: field,
      text: text,
      own: ownTexts.contains(field),
      fallback: false,
      generated: false,
      multiline: field.endsWith('.prose'),
      previousBullet: index > 0 ? entry!.bullets[index - 1].id : null,
      nextBullet: index >= 0 && index + 1 < entry!.bullets.length
          ? entry.bullets[index + 1].id
          : null,
    );
  }

  @override
  List<String> fieldOrder() => texts.keys.toList();

  @override
  List<String> ownFields() => [
    for (final field in ownTexts)
      if (texts.containsKey(field)) field,
  ];

  /// The id of the summary section and of the section the entries are in.
  static const String summarySection = 'summary01';
  static const String entriesSection = 'section0002';

  /// The text column of the page, in points.
  static const (double, double) column = (50, 580);

  @override
  PageBlocksView pageBlocks() {
    RectView? of(Set<String> nodes) {
      // The dates sit beside the name in this scene; they are not part of the entry's lines.
      Rect? rect;
      for (final item in scene.pages[0].items.whereType<SceneText>()) {
        final target = item.source?.target;
        if (target is! SceneFieldTarget ||
            !nodes.contains(target.field.split('.').first)) {
          continue;
        }
        final run = Rect.fromLTRB(
          item.origin.dx,
          item.origin.dy - item.ascent,
          item.origin.dx + 1,
          item.origin.dy + item.descent,
        );
        rect = rect == null ? run : rect.expandToInclude(run);
      }
      return rect == null
          ? null
          : RectView(
              x: column.$1,
              y: rect.top,
              width: column.$2 - column.$1,
              height: rect.height,
            );
    }

    PageBlockView? block(
      String node,
      BlockKindView kind,
      String section,
      Set<String> nodes, {
      BodyKindView? body,
    }) {
      final rect = of(nodes);
      return rect == null
          ? null
          : PageBlockView(
              node: node,
              kind: kind,
              section: section,
              body: body,
              page: 0,
              rect: rect,
            );
    }

    final entryNodes = {
      for (final entry in _model.entries) ...{
        entry.id,
        for (final bullet in entry.bullets) bullet.id,
      },
    };
    final blocks = [
      ?block(summarySection, BlockKindView.section, summarySection, {
        summarySection,
      }, body: BodyKindView.prose),
      if (entryNodes.isNotEmpty)
        ?block(
          entriesSection,
          BlockKindView.section,
          entriesSection,
          entryNodes,
          body: BodyKindView.entries,
        ),
      for (final entry in _model.entries) ...[
        ?block(entry.id, BlockKindView.entry, entriesSection, {
          entry.id,
          for (final bullet in entry.bullets) bullet.id,
        }),
        for (final bullet in entry.bullets)
          ?block(bullet.id, BlockKindView.bullet, entriesSection, {bullet.id}),
      ],
      ...extraBlocks,
    ];
    return PageBlocksView(
      blocks: [
        for (final block in blocks)
          if (!hiddenNodes.contains(block.node) &&
              !hiddenNodes.contains(block.section))
            block,
      ],
      columns: [ColumnView(left: column.$1, right: column.$2)],
    );
  }

  /// Blocks the scene does not hold, such as the contact line.
  final List<PageBlockView> extraBlocks = [];

  @override
  Future<ChangeView> duplicate(String nodeId) async {
    final id = 'entry${(++_created).toString().padLeft(2, '0')}';
    return _commit('Duplicate entry', (model) {
      final index = model.entries.indexWhere((entry) => entry.id == nodeId);
      final original = model.entries[index];
      model.entries.insert(
        index + 1,
        FakeEntry(id, original.title, [
          for (final bullet in original.bullets)
            FakeBullet(_newId(), bullet.text),
        ]),
      );
    }, created: [id]);
  }

  @override
  Future<ChangeView> moveBefore(String nodeId, String? before) async {
    calls.add('moveBefore $nodeId $before');
    if (_model.entryOf(nodeId) == null) return _change(null);
    return _commit('Move bullet', (model) {
      final list = model.entryOf(nodeId)!.bullets;
      final moved = list.removeAt(list.indexWhere((b) => b.id == nodeId));
      final at = before == null
          ? list.length
          : list.indexWhere((b) => b.id == before);
      list.insert(at, moved);
    });
  }

  // ---- intents

  ChangeView _commit(
    String label,
    void Function(_Model model) edit, {
    String? coalesce,
    List<String> created = const [],
  }) {
    calls.add(label);
    final before = _model.copy();
    final model = _model.copy();
    edit(model);
    final continuing =
        coalesce != null && coalesce == _coalescing && _undoSteps.isNotEmpty;
    if (continuing) {
      _undoSteps.last.after = model;
    } else {
      _undoSteps.add(_Step(label, before)..after = model);
    }
    _coalescing = coalesce;
    _redoSteps.clear();
    _model = model;
    _changed();
    return _change(label, created: created);
  }

  ChangeView _change(String? label, {List<String> created = const []}) =>
      ChangeView(
        documentRevision: revision,
        documentChanged: true,
        selectionChanged: false,
        label: label,
        undoLabel: _undoSteps.lastOrNull?.label,
        redoLabel: _redoSteps.lastOrNull?.label,
        created: created,
      );

  /// While set, `setText` waits for it: the core is busy laying out the page.
  Completer<void>? busy;

  /// Makes the next `setText` fail with this message.
  String? failNextSetText;

  /// The texts `setText` was called with, in order.
  final List<String> sentTexts = [];

  @override
  Future<ChangeView> setText(
    String field,
    String value, {
    required bool own,
  }) async {
    sentTexts.add(value);
    await busy?.future;
    if (own && value.isEmpty) {
      ownTexts.remove(field);
      return _commit('Typing', (_) {}, coalesce: 'own $field');
    }
    if (own && !ownTexts.contains(field)) {
      ownTexts.add(field);
      return _commit('Typing', (_) {}, coalesce: 'own $field');
    }
    if (field.endsWith('.keywords_label')) {
      return _commit('Typing', (_) {}, coalesce: field);
    }
    if (failNextSetText case final message?) {
      failNextSetText = null;
      throw BridgeError(kind: BridgeErrorKind.core, message: message);
    }
    if (texts[field] == value) {
      return ChangeView(
        documentRevision: revision,
        documentChanged: false,
        selectionChanged: false,
        undoLabel: _undoSteps.lastOrNull?.label,
        redoLabel: _redoSteps.lastOrNull?.label,
        created: const [],
      );
    }
    return _commit(
      'Typing',
      (model) => _write(model, field, value),
      coalesce: field,
    );
  }

  void _write(_Model model, String field, String value) {
    final id = field.split('.').first;
    if (field == 'header.name') {
      model.name = value;
    } else if (field == 'summary01.prose') {
      model.summary = value;
    } else if (field.endsWith('.title')) {
      model.entries.firstWhere((entry) => entry.id == id).title = value;
    } else {
      model.bullet(id)!.text = value;
    }
  }

  String _newId() => 'bullet${(++_created).toString().padLeft(2, '0')}';

  @override
  Future<ChangeView> insertBullet(
    String anchor,
    BulletPlacementView placement,
    String text,
  ) async {
    final id = _newId();
    return _commit('Add bullet', (model) {
      final entry = model.entryOf(anchor)!;
      final index = entry.bullets.indexWhere((bullet) => bullet.id == anchor);
      entry.bullets.insert(
        placement == BulletPlacementView.after ? index + 1 : index,
        FakeBullet(id, text),
      );
    }, created: [id]);
  }

  @override
  Future<ChangeView> splitBullet(
    String bullet, {
    required String before,
    required String after,
    required bool own,
  }) async {
    final id = _newId();
    return _commit('New bullet', (model) {
      final entry = model.entryOf(bullet)!;
      final index = entry.bullets.indexWhere((b) => b.id == bullet);
      entry.bullets[index].text = before;
      entry.bullets.insert(index + 1, FakeBullet(id, after));
    }, created: [id]);
  }

  @override
  Future<ChangeView> pasteIntoBullet(
    String bullet, {
    required String before,
    required String pasted,
    required String after,
    required bool own,
  }) async {
    final lines = pasted
        .replaceAll('\r\n', '\n')
        .split('\n')
        .map((line) => line.replaceFirst(RegExp(r'^\s*[•*-]\s+'), '').trim())
        .where((line) => line.isNotEmpty)
        .toList();
    final first = lines.isEmpty ? '' : lines.removeAt(0);
    var head = '$before$first';
    if (lines.isEmpty) {
      head = '$head$after';
    } else {
      lines[lines.length - 1] = '${lines.last}$after';
    }
    final ids = [for (final _ in lines) _newId()];
    return _commit(lines.isEmpty ? 'Paste' : 'Paste lines', (model) {
      final entry = model.entryOf(bullet)!;
      final index = entry.bullets.indexWhere((b) => b.id == bullet);
      entry.bullets[index].text = head;
      entry.bullets.insertAll(index + 1, [
        for (var i = 0; i < lines.length; i++) FakeBullet(ids[i], lines[i]),
      ]);
    }, created: ids);
  }

  @override
  Future<ChangeView> removeNode(String nodeId) async {
    calls.add('removeNode $nodeId');
    if (!texts.keys.any((field) => field.startsWith('$nodeId.'))) {
      return _change(null);
    }
    return _commit('Delete bullet', (model) {
      if (model.entries.any((entry) => entry.id == nodeId)) {
        model.entries.removeWhere((entry) => entry.id == nodeId);
      } else {
        model.entryOf(nodeId)!.bullets.removeWhere((b) => b.id == nodeId);
      }
    });
  }

  Future<ChangeView> _move(String nodeId, int by) async {
    final entry = _model.entryOf(nodeId);
    if (entry == null) {
      calls.add('${by < 0 ? 'moveUp' : 'moveDown'} $nodeId');
      return _change(null);
    }
    final index = entry.bullets.indexWhere((b) => b.id == nodeId);
    final to = index + by;
    if (to < 0 || to >= entry.bullets.length) {
      calls.add('move refused');
      return ChangeView(
        documentRevision: revision,
        documentChanged: false,
        selectionChanged: false,
        created: const [],
      );
    }
    return _commit('Move bullet', (model) {
      final list = model.entryOf(nodeId)!.bullets;
      list.insert(to, list.removeAt(index));
    });
  }

  @override
  Future<ChangeView> moveUp(String nodeId) => _move(nodeId, -1);

  @override
  Future<ChangeView> moveDown(String nodeId) => _move(nodeId, 1);

  @override
  Future<ChangeView> undo() async {
    calls.add('undo');
    final step = _undoSteps.isEmpty ? null : _undoSteps.removeLast();
    if (step == null) return _change(null);
    _redoSteps.add(step);
    _model = step.before.copy();
    _coalescing = null;
    _changed();
    return _change(step.label);
  }

  @override
  Future<ChangeView> redo() async {
    calls.add('redo');
    final step = _redoSteps.isEmpty ? null : _redoSteps.removeLast();
    if (step == null) return _change(null);
    _undoSteps.add(step);
    _model = step.after!.copy();
    _coalescing = null;
    _changed();
    return _change(step.label);
  }
}
