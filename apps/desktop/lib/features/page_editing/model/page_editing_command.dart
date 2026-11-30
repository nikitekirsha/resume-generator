import 'package:flutter/services.dart';
import 'package:rg_ui/rg_ui.dart';

/// What a key does while a field is being edited.
enum PageEditingCommand {
  /// ⇧⌘O: make the text the open version's own, or go back to the shared text.
  toggleOwnText,

  /// Esc: stop editing.
  stopEditing,

  /// Return: the next bullet, or the end of editing in a field that is not a bullet. With Shift
  /// a line break where the field allows one.
  enter,

  /// Tab: the next field in reading order.
  nextField,

  /// Shift+Tab: the previous field.
  previousField,

  /// Backspace: the character before the caret, or the empty bullet.
  deleteBackward,

  /// Delete: the character after the caret.
  deleteForward,

  /// ⌥⌫: the word before the caret.
  deleteWordBackward,

  /// ⌥⌦: the word after the caret.
  deleteWordForward,

  /// ⌘⌫: everything between the start of the line and the caret.
  deleteToLineStart,

  /// ←: a character to the left.
  moveLeft,

  /// →: a character to the right.
  moveRight,

  /// ⌥←: a word to the left.
  moveWordLeft,

  /// ⌥→: a word to the right.
  moveWordRight,

  /// ⌘← or Home: the start of the line.
  moveLineStart,

  /// ⌘→ or End: the end of the line.
  moveLineEnd,

  /// ↑: the line above.
  moveUp,

  /// ↓: the line below.
  moveDown,

  /// ⌘↑: the start of the field.
  moveToStart,

  /// ⌘↓: the end of the field.
  moveToEnd,

  /// ⌥↑: the bullet moves up.
  moveBulletUp,

  /// ⌥↓: the bullet moves down.
  moveBulletDown,

  /// ⌘A: the whole field.
  selectAll,

  /// ⌘C.
  copy,

  /// ⌘X.
  cut,

  /// ⌘V: text goes in; several lines in a bullet make several bullets.
  paste,

  /// ⌘Z.
  undo,

  /// ⇧⌘Z.
  redo,
}

/// A key and the modifiers that make it one [command].
final class PageEditingBinding {
  const PageEditingBinding(
    this.key,
    this.command, {
    this.primary = false,
    this.option = false,
    this.shift = false,
    this.extendable = false,
  });

  /// The key.
  final LogicalKeyboardKey key;

  /// The command.
  final PageEditingCommand command;

  /// Whether ⌘ (Ctrl on Windows and Linux) is held.
  final bool primary;

  /// Whether ⌥ (Alt) is held.
  final bool option;

  /// Whether Shift is held.
  final bool shift;

  /// Shift also matches, and means "extend the selection".
  final bool extendable;
}

/// The keys of the page editor in one table: it drives the key handler and gives the hints
/// under a bullet and the shortcuts dialog their text.
abstract final class PageEditingKeymap {
  /// The command for [key] with the modifiers held, or `null`. [extend] tells whether Shift
  /// extends the selection for a movement.
  static ({PageEditingCommand command, bool extend})? lookup(
    LogicalKeyboardKey key, {
    required bool primary,
    required bool option,
    required bool shift,
    required bool apple,
  }) {
    for (final binding in apple ? _apple : _other) {
      if (binding.key != key ||
          binding.primary != primary ||
          binding.option != option) {
        continue;
      }
      if (binding.extendable) {
        return (command: binding.command, extend: shift);
      }
      if (binding.shift == shift) {
        return (command: binding.command, extend: false);
      }
    }
    return null;
  }

  static const List<PageEditingBinding> _shared = [
    PageEditingBinding(
      LogicalKeyboardKey.escape,
      PageEditingCommand.stopEditing,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.enter,
      PageEditingCommand.enter,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.numpadEnter,
      PageEditingCommand.enter,
      extendable: true,
    ),
    PageEditingBinding(LogicalKeyboardKey.tab, PageEditingCommand.nextField),
    PageEditingBinding(
      LogicalKeyboardKey.tab,
      PageEditingCommand.previousField,
      shift: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.backspace,
      PageEditingCommand.deleteBackward,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.backspace,
      PageEditingCommand.deleteBackward,
      shift: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.delete,
      PageEditingCommand.deleteForward,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowLeft,
      PageEditingCommand.moveLeft,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowRight,
      PageEditingCommand.moveRight,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowUp,
      PageEditingCommand.moveUp,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowDown,
      PageEditingCommand.moveDown,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowUp,
      PageEditingCommand.moveBulletUp,
      option: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowDown,
      PageEditingCommand.moveBulletDown,
      option: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.home,
      PageEditingCommand.moveLineStart,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.end,
      PageEditingCommand.moveLineEnd,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyA,
      PageEditingCommand.selectAll,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyC,
      PageEditingCommand.copy,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyX,
      PageEditingCommand.cut,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyV,
      PageEditingCommand.paste,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyO,
      PageEditingCommand.toggleOwnText,
      primary: true,
      shift: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyZ,
      PageEditingCommand.undo,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.keyZ,
      PageEditingCommand.redo,
      primary: true,
      shift: true,
    ),
  ];

  /// macOS: ⌥ moves and deletes by word, ⌘ by line and to the ends of the field.
  static const List<PageEditingBinding> _apple = [
    ..._shared,
    PageEditingBinding(
      LogicalKeyboardKey.backspace,
      PageEditingCommand.deleteWordBackward,
      option: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.delete,
      PageEditingCommand.deleteWordForward,
      option: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.backspace,
      PageEditingCommand.deleteToLineStart,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowLeft,
      PageEditingCommand.moveWordLeft,
      option: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowRight,
      PageEditingCommand.moveWordRight,
      option: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowLeft,
      PageEditingCommand.moveLineStart,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowRight,
      PageEditingCommand.moveLineEnd,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowUp,
      PageEditingCommand.moveToStart,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowDown,
      PageEditingCommand.moveToEnd,
      primary: true,
      extendable: true,
    ),
  ];

  /// Windows and Linux: Ctrl moves and deletes by word and goes to the ends of the field.
  static const List<PageEditingBinding> _other = [
    ..._shared,
    PageEditingBinding(
      LogicalKeyboardKey.backspace,
      PageEditingCommand.deleteWordBackward,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.delete,
      PageEditingCommand.deleteWordForward,
      primary: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowLeft,
      PageEditingCommand.moveWordLeft,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.arrowRight,
      PageEditingCommand.moveWordRight,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.home,
      PageEditingCommand.moveToStart,
      primary: true,
      extendable: true,
    ),
    PageEditingBinding(
      LogicalKeyboardKey.end,
      PageEditingCommand.moveToEnd,
      primary: true,
      extendable: true,
    ),
  ];

  /// The hints under the bullet being edited: what the keys do, in the order of the design.
  static const List<KeyHint> bulletHints = [
    KeyHint('new bullet', [RgKeyCombo.special(RgSpecialKey.enter)]),
    KeyHint('delete empty', [RgKeyCombo.special(RgSpecialKey.backspace)]),
    KeyHint('move', [
      RgKeyCombo.special(RgSpecialKey.arrowUp, option: true),
      RgKeyCombo.special(RgSpecialKey.arrowDown),
    ]),
    KeyHint('paste lines', [RgKeyCombo('V', command: true)]),
  ];
}

/// A line of the keyboard hints: what the [keys] do.
final class KeyHint {
  const KeyHint(this.label, this.keys);

  /// What the keys do.
  final String label;

  /// The keys, one chip group each.
  final List<RgKeyCombo> keys;
}
