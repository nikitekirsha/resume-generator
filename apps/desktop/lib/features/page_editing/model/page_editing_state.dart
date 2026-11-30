import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';

/// The field being edited and what the editor knows about it.
@immutable
final class ActiveField {
  /// The field [field] (`<node id>.<field>`).
  const ActiveField({
    required this.field,
    required this.own,
    required this.multiline,
    this.previousBullet,
    this.nextBullet,
  });

  /// Reads what the core says about a field.
  factory ActiveField.of(EditableFieldView view) => ActiveField(
    field: view.field,
    own: view.own,
    multiline: view.multiline,
    previousBullet: view.previousBullet,
    nextBullet: view.nextBullet,
  );

  /// The field reference, `<node id>.<field>`.
  final String field;

  /// Edits go to the open version's own text rather than the shared one.
  final bool own;

  /// The field may hold line breaks.
  final bool multiline;

  /// For a bullet, the id of the bullet above it in the open version.
  final String? previousBullet;

  /// For a bullet, the id of the bullet below it in the open version.
  final String? nextBullet;

  /// Whether the field is the text of a bullet.
  bool get isBullet => field.endsWith(_bulletSuffix);

  /// For a bullet, its node id.
  String? get bulletId =>
      isBullet ? field.substring(0, field.length - _bulletSuffix.length) : null;

  /// The field reference of the bullet with node id [bulletId].
  static String bulletField(String bulletId) => '$bulletId$_bulletSuffix';

  static const String _bulletSuffix = '.bullet';

  @override
  bool operator ==(Object other) =>
      other is ActiveField &&
      other.field == field &&
      other.own == own &&
      other.multiline == multiline &&
      other.previousBullet == previousBullet &&
      other.nextBullet == nextBullet;

  @override
  int get hashCode =>
      Object.hash(field, own, multiline, previousBullet, nextBullet);
}

/// A rectangle on one page, in points from the page's top-left corner.
@immutable
final class PageRect {
  /// [rect] on page [page].
  const PageRect(this.page, this.rect);

  /// Reads the rectangle the core reports.
  factory PageRect.of(PageRectView view) => PageRect(
    view.page,
    Rect.fromLTWH(view.rect.x, view.rect.y, view.rect.width, view.rect.height),
  );

  /// Zero-based page index.
  final int page;

  /// The rectangle.
  final Rect rect;

  @override
  bool operator ==(Object other) =>
      other is PageRect && other.page == page && other.rect == rect;

  @override
  int get hashCode => Object.hash(page, rect);
}

/// What the page editor shows: the field being edited, its text as the user sees it, and where
/// the caret, the selection and the block outline are on the pages.
@immutable
final class PageEditingState {
  /// A state with nothing being edited.
  const PageEditingState({
    this.active,
    this.value = TextEditingValue.empty,
    this.caret,
    this.selection = const [],
    this.composing = const [],
    this.blocks = const [],
    this.failure,
  });

  /// The field being edited, or `null`.
  final ActiveField? active;

  /// The text of the field with the selection and the composing range, in UTF-16 indices. It
  /// is ahead of the page while the core lays out the latest keystrokes.
  final TextEditingValue value;

  /// The caret; `null` without a collapsed selection, while text is composed, and while the
  /// core has not laid out the text the caret belongs to.
  final PageRect? caret;

  /// Rectangles of the selected text.
  final List<PageRect> selection;

  /// Rectangles of the text being composed by an input method.
  final List<PageRect> composing;

  /// The outline of the block being edited, one rectangle per page it is on.
  final List<PageRect> blocks;

  /// Why the last edit failed, for the user; cleared by the next edit.
  final String? failure;

  /// Whether a field is being edited.
  bool get editing => active != null;

  /// This state with the given parts replaced.
  PageEditingState copyWith({
    ActiveField? active,
    TextEditingValue? value,
    PageRect? caret,
    bool clearCaret = false,
    List<PageRect>? selection,
    List<PageRect>? composing,
    List<PageRect>? blocks,
    String? failure,
    bool clearFailure = false,
  }) => PageEditingState(
    active: active ?? this.active,
    value: value ?? this.value,
    caret: clearCaret ? null : caret ?? this.caret,
    selection: selection ?? this.selection,
    composing: composing ?? this.composing,
    blocks: blocks ?? this.blocks,
    failure: clearFailure ? null : failure ?? this.failure,
  );

  @override
  bool operator ==(Object other) =>
      other is PageEditingState &&
      other.active == active &&
      other.value == value &&
      other.caret == caret &&
      listEquals(other.selection, selection) &&
      listEquals(other.composing, composing) &&
      listEquals(other.blocks, blocks) &&
      other.failure == failure;

  @override
  int get hashCode => Object.hash(
    active,
    value,
    caret,
    Object.hashAll(selection),
    Object.hashAll(composing),
    Object.hashAll(blocks),
    failure,
  );
}
