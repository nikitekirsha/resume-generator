import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// A keyboard shortcut that works on every keyboard layout.
///
/// A letter, digit or punctuation key matches by the character printed on it (the logical key), so
/// Latin layouts such as German, French or Dvorak keep their own letters. When the layout is not
/// Latin (Russian, Greek, Hebrew, Arabic...) the logical key is a letter of another script that no
/// shortcut names, and the key matches by its position instead: the physical key that carries
/// the same character on a US keyboard. ⌘K is therefore the key right of J on a Russian layout
/// too.
///
/// Modifiers match exactly, as in [SingleActivator]; either side of a modifier counts.
@immutable
class RgKeyActivator implements ShortcutActivator {
  /// An activator for [key] with exactly the given modifiers held.
  const RgKeyActivator(
    this.key, {
    this.control = false,
    this.shift = false,
    this.alt = false,
    this.meta = false,
  });

  /// The key as a US keyboard prints it.
  final LogicalKeyboardKey key;

  /// Whether Control is held.
  final bool control;

  /// Whether Shift is held.
  final bool shift;

  /// Whether Alt (⌥) is held.
  final bool alt;

  /// Whether Meta (⌘, the Windows key) is held.
  final bool meta;

  /// The key the [event] stands for: its logical key, or, when the layout is not Latin, the
  /// logical key of the US keyboard at the same position. Use it to look a key up in a table of
  /// logical keys.
  static LogicalKeyboardKey keyOf(KeyEvent event) {
    final logical = event.logicalKey;
    if (!_isOtherScript(logical)) return logical;
    return _usKeyAt[event.physicalKey] ?? logical;
  }

  static bool _isOtherScript(LogicalKeyboardKey key) {
    final id = key.keyId;
    return (id & LogicalKeyboardKey.planeMask) ==
            LogicalKeyboardKey.unicodePlane &&
        id >= _firstNonLatinCodePoint;
  }

  /// The first code point after Latin Extended-B; everything from here on belongs to another
  /// script.
  static const int _firstNonLatinCodePoint = 0x0250;

  @override
  Iterable<LogicalKeyboardKey>? get triggers => null;

  @override
  bool accepts(KeyEvent event, HardwareKeyboard state) {
    if (event is! KeyDownEvent && event is! KeyRepeatEvent) return false;
    if (keyOf(event) != key) return false;
    final pressed = state.logicalKeysPressed;
    return control == pressed.any(_controlKeys.contains) &&
        shift == pressed.any(_shiftKeys.contains) &&
        alt == pressed.any(_altKeys.contains) &&
        meta == pressed.any(_metaKeys.contains);
  }

  @override
  String debugDescribeKeys() => [
    if (control) 'Control',
    if (alt) 'Alt',
    if (meta) 'Meta',
    if (shift) 'Shift',
    key.debugName ?? key.keyLabel,
  ].join(' + ');

  @override
  bool operator ==(Object other) =>
      other is RgKeyActivator &&
      other.key == key &&
      other.control == control &&
      other.shift == shift &&
      other.alt == alt &&
      other.meta == meta;

  @override
  int get hashCode => Object.hash(key, control, shift, alt, meta);

  static final Set<LogicalKeyboardKey> _controlKeys = {
    LogicalKeyboardKey.control,
    LogicalKeyboardKey.controlLeft,
    LogicalKeyboardKey.controlRight,
  };
  static final Set<LogicalKeyboardKey> _shiftKeys = {
    LogicalKeyboardKey.shift,
    LogicalKeyboardKey.shiftLeft,
    LogicalKeyboardKey.shiftRight,
  };
  static final Set<LogicalKeyboardKey> _altKeys = {
    LogicalKeyboardKey.alt,
    LogicalKeyboardKey.altLeft,
    LogicalKeyboardKey.altRight,
  };
  static final Set<LogicalKeyboardKey> _metaKeys = {
    LogicalKeyboardKey.meta,
    LogicalKeyboardKey.metaLeft,
    LogicalKeyboardKey.metaRight,
  };

  /// The keys that can carry a shortcut, by position on a US keyboard.
  static final Map<PhysicalKeyboardKey, LogicalKeyboardKey> _usKeyAt = {
    PhysicalKeyboardKey.keyA: LogicalKeyboardKey.keyA,
    PhysicalKeyboardKey.keyB: LogicalKeyboardKey.keyB,
    PhysicalKeyboardKey.keyC: LogicalKeyboardKey.keyC,
    PhysicalKeyboardKey.keyD: LogicalKeyboardKey.keyD,
    PhysicalKeyboardKey.keyE: LogicalKeyboardKey.keyE,
    PhysicalKeyboardKey.keyF: LogicalKeyboardKey.keyF,
    PhysicalKeyboardKey.keyG: LogicalKeyboardKey.keyG,
    PhysicalKeyboardKey.keyH: LogicalKeyboardKey.keyH,
    PhysicalKeyboardKey.keyI: LogicalKeyboardKey.keyI,
    PhysicalKeyboardKey.keyJ: LogicalKeyboardKey.keyJ,
    PhysicalKeyboardKey.keyK: LogicalKeyboardKey.keyK,
    PhysicalKeyboardKey.keyL: LogicalKeyboardKey.keyL,
    PhysicalKeyboardKey.keyM: LogicalKeyboardKey.keyM,
    PhysicalKeyboardKey.keyN: LogicalKeyboardKey.keyN,
    PhysicalKeyboardKey.keyO: LogicalKeyboardKey.keyO,
    PhysicalKeyboardKey.keyP: LogicalKeyboardKey.keyP,
    PhysicalKeyboardKey.keyQ: LogicalKeyboardKey.keyQ,
    PhysicalKeyboardKey.keyR: LogicalKeyboardKey.keyR,
    PhysicalKeyboardKey.keyS: LogicalKeyboardKey.keyS,
    PhysicalKeyboardKey.keyT: LogicalKeyboardKey.keyT,
    PhysicalKeyboardKey.keyU: LogicalKeyboardKey.keyU,
    PhysicalKeyboardKey.keyV: LogicalKeyboardKey.keyV,
    PhysicalKeyboardKey.keyW: LogicalKeyboardKey.keyW,
    PhysicalKeyboardKey.keyX: LogicalKeyboardKey.keyX,
    PhysicalKeyboardKey.keyY: LogicalKeyboardKey.keyY,
    PhysicalKeyboardKey.keyZ: LogicalKeyboardKey.keyZ,
    PhysicalKeyboardKey.digit0: LogicalKeyboardKey.digit0,
    PhysicalKeyboardKey.digit1: LogicalKeyboardKey.digit1,
    PhysicalKeyboardKey.digit2: LogicalKeyboardKey.digit2,
    PhysicalKeyboardKey.digit3: LogicalKeyboardKey.digit3,
    PhysicalKeyboardKey.digit4: LogicalKeyboardKey.digit4,
    PhysicalKeyboardKey.digit5: LogicalKeyboardKey.digit5,
    PhysicalKeyboardKey.digit6: LogicalKeyboardKey.digit6,
    PhysicalKeyboardKey.digit7: LogicalKeyboardKey.digit7,
    PhysicalKeyboardKey.digit8: LogicalKeyboardKey.digit8,
    PhysicalKeyboardKey.digit9: LogicalKeyboardKey.digit9,
    PhysicalKeyboardKey.comma: LogicalKeyboardKey.comma,
    PhysicalKeyboardKey.period: LogicalKeyboardKey.period,
    PhysicalKeyboardKey.slash: LogicalKeyboardKey.slash,
    PhysicalKeyboardKey.semicolon: LogicalKeyboardKey.semicolon,
    PhysicalKeyboardKey.quote: LogicalKeyboardKey.quote,
    PhysicalKeyboardKey.backquote: LogicalKeyboardKey.backquote,
    PhysicalKeyboardKey.backslash: LogicalKeyboardKey.backslash,
    PhysicalKeyboardKey.bracketLeft: LogicalKeyboardKey.bracketLeft,
    PhysicalKeyboardKey.bracketRight: LogicalKeyboardKey.bracketRight,
    PhysicalKeyboardKey.equal: LogicalKeyboardKey.equal,
    PhysicalKeyboardKey.minus: LogicalKeyboardKey.minus,
  };
}
