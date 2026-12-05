import 'package:flutter/foundation.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icons.dart';

/// A keyboard key that has no single printable character.
enum RgSpecialKey {
  /// The macOS Command key; Ctrl on Windows and Linux.
  command,

  /// The macOS Option key; Alt on Windows and Linux.
  option,

  /// The macOS Control key; Ctrl on Windows and Linux.
  control,

  /// The Shift key.
  shift,

  /// The Return key; Enter on Windows and Linux.
  enter,

  /// The Backspace key.
  backspace,

  /// The up arrow key.
  arrowUp,

  /// The down arrow key.
  arrowDown,

  /// The Escape key.
  escape,

  /// The Tab key.
  tab,

  /// The Space bar.
  space,

  /// The platform's logo key: Command on macOS, the Windows key elsewhere.
  logo,
}

/// What one key chip shows: a [text] or an [icon].
@immutable
class RgKeyFace {
  /// A chip with text.
  const RgKeyFace.text(String this.text) : icon = null;

  /// A chip with a key icon.
  const RgKeyFace.icon(RgIcons this.icon) : text = null;

  /// The chip text, or null for an icon chip.
  final String? text;

  /// The chip icon, or null for a text chip.
  final RgIcons? icon;

  /// A readable name for assistive technology.
  String get description => text ?? _iconName(icon!);

  static String _iconName(RgIcons icon) => switch (icon) {
    RgIcons.keyCommand => tr('Command'),
    RgIcons.keyOption => tr('Option'),
    RgIcons.keyControl => tr('Control'),
    RgIcons.keyShift => tr('Shift'),
    RgIcons.keyReturn => tr('Return'),
    RgIcons.keyBackspace => tr('Backspace'),
    RgIcons.keyArrowUp => tr('Up'),
    RgIcons.keyArrowDown => tr('Down'),
    RgIcons.keyWin => tr('Windows'),
    _ => icon.name,
  };

  @override
  bool operator ==(Object other) =>
      other is RgKeyFace && other.text == text && other.icon == icon;

  @override
  int get hashCode => Object.hash(text, icon);

  @override
  String toString() => 'RgKeyFace(${text ?? icon})';
}

/// A keyboard shortcut as data: modifiers plus one key.
///
/// The combination is stored in platform-neutral terms (⌘ means "the main
/// shortcut modifier") and resolved to chips for a [TargetPlatform] with
/// [faces]. macOS shows modifier icons; Windows and Linux show text chips
/// (⌘ and ⌃ become Ctrl, ⌥ becomes Alt) and keep the Windows key as an icon.
@immutable
class RgKeyCombo {
  /// A combination of [character] with the given modifiers.
  const RgKeyCombo(
    String this.character, {
    this.command = false,
    this.shift = false,
    this.option = false,
    this.control = false,
  }) : special = null;

  /// A combination of a [special] key with the given modifiers.
  const RgKeyCombo.special(
    RgSpecialKey this.special, {
    this.command = false,
    this.shift = false,
    this.option = false,
    this.control = false,
  }) : character = null;

  /// The printable key, or null when [special] is used.
  final String? character;

  /// The non-printable key, or null when [character] is used.
  final RgSpecialKey? special;

  /// Whether ⌘ (Ctrl on Windows and Linux) is held.
  final bool command;

  /// Whether Shift is held.
  final bool shift;

  /// Whether ⌥ (Alt on Windows and Linux) is held.
  final bool option;

  /// Whether ⌃ (Ctrl on Windows and Linux) is held.
  final bool control;

  /// The chips of this combination for [platform], in display order.
  ///
  /// macOS and iOS order modifiers ⌃ ⌥ ⇧ ⌘; other platforms order them
  /// Ctrl, Alt, Shift. Ctrl appears once when both ⌘ and ⌃ are held.
  List<RgKeyFace> faces(TargetPlatform platform) {
    final apple =
        platform == TargetPlatform.macOS || platform == TargetPlatform.iOS;
    final key = special == null
        ? RgKeyFace.text(character!)
        : _specialFace(special!, apple);
    if (apple) {
      return [
        if (control) const RgKeyFace.icon(RgIcons.keyControl),
        if (option) const RgKeyFace.icon(RgIcons.keyOption),
        if (shift) const RgKeyFace.icon(RgIcons.keyShift),
        if (command) const RgKeyFace.icon(RgIcons.keyCommand),
        key,
      ];
    }
    return [
      if (command || control) const RgKeyFace.text('Ctrl'),
      if (option) const RgKeyFace.text('Alt'),
      if (shift) const RgKeyFace.text('Shift'),
      key,
    ];
  }

  /// This combination as one line of text for [platform], as menus show it.
  ///
  /// macOS uses the modifier glyphs without separators (`⇧⌘Z`); other
  /// platforms join key names with `+` (`Ctrl+Shift+Z`).
  String text(TargetPlatform platform) {
    final apple =
        platform == TargetPlatform.macOS || platform == TargetPlatform.iOS;
    final key = character?.toUpperCase() ?? _specialText(special!, apple);
    if (apple) {
      return [
        if (control) '⌃',
        if (option) '⌥',
        if (shift) '⇧',
        if (command) '⌘',
        key,
      ].join();
    }
    return [
      if (command || control) 'Ctrl',
      if (option) 'Alt',
      if (shift) 'Shift',
      key,
    ].join('+');
  }

  static String _specialText(RgSpecialKey key, bool apple) {
    return switch (key) {
      RgSpecialKey.command => apple ? '⌘' : 'Ctrl',
      RgSpecialKey.option => apple ? '⌥' : 'Alt',
      RgSpecialKey.control => apple ? '⌃' : 'Ctrl',
      RgSpecialKey.shift => apple ? '⇧' : 'Shift',
      RgSpecialKey.enter => apple ? '↵' : 'Enter',
      RgSpecialKey.backspace => apple ? '⌫' : 'Backspace',
      RgSpecialKey.arrowUp => apple ? '↑' : 'Up',
      RgSpecialKey.arrowDown => apple ? '↓' : 'Down',
      RgSpecialKey.escape => 'Esc',
      RgSpecialKey.tab => apple ? '⇥' : 'Tab',
      RgSpecialKey.space => 'Space',
      RgSpecialKey.logo => apple ? '⌘' : 'Win',
    };
  }

  static RgKeyFace _specialFace(RgSpecialKey key, bool apple) {
    return switch (key) {
      RgSpecialKey.command =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyCommand)
            : const RgKeyFace.text('Ctrl'),
      RgSpecialKey.option =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyOption)
            : const RgKeyFace.text('Alt'),
      RgSpecialKey.control =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyControl)
            : const RgKeyFace.text('Ctrl'),
      RgSpecialKey.shift =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyShift)
            : const RgKeyFace.text('Shift'),
      RgSpecialKey.enter =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyReturn)
            : const RgKeyFace.text('Enter'),
      RgSpecialKey.backspace =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyBackspace)
            : const RgKeyFace.text('Backspace'),
      RgSpecialKey.arrowUp => const RgKeyFace.icon(RgIcons.keyArrowUp),
      RgSpecialKey.arrowDown => const RgKeyFace.icon(RgIcons.keyArrowDown),
      RgSpecialKey.escape => const RgKeyFace.text('Esc'),
      RgSpecialKey.tab => const RgKeyFace.text('Tab'),
      RgSpecialKey.space => const RgKeyFace.text('Space'),
      RgSpecialKey.logo =>
        apple
            ? const RgKeyFace.icon(RgIcons.keyCommand)
            : const RgKeyFace.icon(RgIcons.keyWin),
    };
  }

  @override
  bool operator ==(Object other) =>
      other is RgKeyCombo &&
      other.character == character &&
      other.special == special &&
      other.command == command &&
      other.shift == shift &&
      other.option == option &&
      other.control == control;

  @override
  int get hashCode =>
      Object.hash(character, special, command, shift, option, control);
}
