import 'package:flutter/widgets.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_page/rg_page.dart';

import '../model/page_editing_state.dart';

/// What the page says about the text of one field: where a point, a line end or the line above
/// or below is, and what to draw for the caret and the selection. Everything comes from the
/// core's current layout; text is a field's text in UTF-16 indices, as the editor holds it.
final class PageTextGeometry {
  /// Reads from [session].
  const PageTextGeometry(this._session);

  final CoreSession _session;

  /// Space between the text of the active field and its outline, in points.
  static const double blockPadding = 3;

  /// The page the first line of [field] is on.
  int? pageOf(String field) =>
      _session.caretRect(TextTargetView(reference: field), 0)?.page;

  /// The index in [text] of [field] nearest to [point] on [page]: the position under it, or,
  /// outside the text, the nearest line's end, or the start or the end of the field.
  int? unitNear({
    required String field,
    required String text,
    required int page,
    required Offset point,
  }) {
    final hit = _session.hitTest(page, point.dx, point.dy);
    if (hit != null && hit.target.reference == field) {
      return Utf8Offsets.toUnit(text, hit.offset);
    }
    final lines = _lines(field, text);
    if (lines.isEmpty) return null;
    final nearest = _nearestLine(lines, page, point.dy);
    if (nearest.page != page) return point.dy < 0 ? 0 : text.length;
    if (point.dy < lines.first.rect.top && lines.first.page == page) return 0;
    if (point.dy > lines.last.rect.bottom && lines.last.page == page) {
      return text.length;
    }
    final x = point.dx.clamp(
      nearest.rect.left + _inset,
      nearest.rect.right - _inset,
    );
    final inside = _session.hitTest(
      nearest.page,
      x.toDouble(),
      nearest.rect.center.dy,
    );
    if (inside == null || inside.target.reference != field) return null;
    return Utf8Offsets.toUnit(text, inside.offset);
  }

  /// Where the caret goes when it moves one line [down] or up from [extent] and wants to stay
  /// at x [goal] (the caret's own x when `null`): the index on the neighbouring line, the
  /// start or the end of the field when there is none, and the x kept for the next move.
  ({int unit, double? goal}) vertical({
    required String field,
    required String text,
    required int extent,
    required bool down,
    double? goal,
  }) {
    final caret = _session.caretRect(
      TextTargetView(reference: field),
      Utf8Offsets.fromUnit(text, extent),
    );
    final edge = down ? text.length : 0;
    if (caret == null) return (unit: edge, goal: goal);
    final rect = PageRect.of(caret).rect;
    final x = goal ?? rect.left;
    final y = down ? rect.bottom + rect.height / 2 : rect.top - rect.height / 2;
    final unit = unitNear(
      field: field,
      text: text,
      page: caret.page,
      point: Offset(x, y),
    );
    return (unit: unit ?? edge, goal: x);
  }

  /// The start or the end of the line of [field] that holds index [at], or `null` when the
  /// page does not tell.
  int? lineEdge({
    required String field,
    required String text,
    required int at,
    required bool end,
  }) {
    final target = TextTargetView(reference: field);
    final caret = _session.caretRect(target, Utf8Offsets.fromUnit(text, at));
    if (caret == null) return null;
    final middle = caret.rect.y + caret.rect.height / 2;
    final line = _session
        .selectionRects(target, 0, Utf8Offsets.length(text))
        .where((rect) => rect.page == caret.page)
        .where(
          (rect) =>
              middle >= rect.rect.y && middle <= rect.rect.y + rect.rect.height,
        )
        .firstOrNull;
    if (line == null) return null;
    final x = end
        ? line.rect.x + line.rect.width - _inset
        : line.rect.x + _inset;
    final hit = _session.hitTest(
      line.page,
      x,
      line.rect.y + line.rect.height / 2,
    );
    if (hit == null || hit.target.reference != field) return null;
    return Utf8Offsets.toUnit(text, hit.offset);
  }

  /// The caret, the selection, the composing range and the block outline of [field] for
  /// [value], as the core has laid the text out. With [wide] the outline spans the text column
  /// of its page, as the design draws a bullet or a paragraph being edited.
  ({
    PageRect? caret,
    List<PageRect> selection,
    List<PageRect> composing,
    List<PageRect> blocks,
  })
  rects(String field, TextEditingValue value, {bool wide = false}) {
    final text = value.text;
    final target = TextTargetView(reference: field);
    int bytes(int unit) => Utf8Offsets.fromUnit(text, unit);
    List<PageRect> range(int start, int end) => _session
        .selectionRects(target, bytes(start), bytes(end))
        .map(PageRect.of)
        .toList();
    final selection = value.selection;
    final composing = value.composing;
    final composingNow = composing.isValid && !composing.isCollapsed;
    final caretView = selection.isValid
        ? _session.caretRect(target, bytes(selection.extentOffset))
        : null;
    final caret = caretView == null ? null : PageRect.of(caretView);
    final lines = _lines(field, text);
    return (
      caret: selection.isCollapsed && !composingNow ? caret : null,
      selection: selection.isValid && !selection.isCollapsed
          ? range(selection.start, selection.end)
          : const [],
      composing: composingNow
          ? range(composing.start, composing.end)
          : const [],
      blocks: _blocks(
        lines.isEmpty && caret != null ? [caret] : lines,
        wide: wide,
      ),
    );
  }

  List<PageRect> _lines(String field, String text) => _session
      .selectionRects(
        TextTargetView(reference: field),
        0,
        Utf8Offsets.length(text),
      )
      .map(PageRect.of)
      .toList();

  /// The line of [lines] nearest to y [dy] on [page]; a line on another page is far.
  PageRect _nearestLine(List<PageRect> lines, int page, double dy) {
    double gap(PageRect line) {
      if (line.page != page) return double.infinity;
      if (dy < line.rect.top) return line.rect.top - dy;
      if (dy > line.rect.bottom) return dy - line.rect.bottom;
      return 0;
    }

    return lines.reduce((a, b) => gap(b) < gap(a) ? b : a);
  }

  /// One rectangle per page around [lines], a little larger than the text.
  List<PageRect> _blocks(List<PageRect> lines, {required bool wide}) {
    final byPage = <int, Rect>{};
    for (final line in lines) {
      final rect = byPage[line.page];
      byPage[line.page] = rect == null
          ? line.rect
          : rect.expandToInclude(line.rect);
    }
    final columns = wide ? _session.pageBlocks().columns : const <ColumnView>[];
    return [
      for (final MapEntry(:key, :value) in byPage.entries)
        PageRect(
          key,
          (key < columns.length && columns[key].right > columns[key].left
                  ? Rect.fromLTRB(
                      columns[key].left,
                      value.top,
                      columns[key].right,
                      value.bottom,
                    )
                  : value)
              .inflate(blockPadding),
        ),
    ];
  }

  /// How far inside a line's edge a point is taken to be on the line.
  static const double _inset = 0.01;
}
