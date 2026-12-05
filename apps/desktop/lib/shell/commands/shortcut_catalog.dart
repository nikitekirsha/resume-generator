import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:rg_ui/rg_ui.dart' show RgKeyCombo;

import 'app_command.dart';

/// A command that has a keyboard shortcut: what the Keyboard pane lists.
@immutable
final class ShortcutEntry {
  /// The command [id] named [title] with its [defaultShortcut]. A [fixed] shortcut is a
  /// text-editing key that cannot be rebound.
  const ShortcutEntry(
    this.id,
    this.title,
    this.defaultShortcut, {
    this.fixed = false,
  });

  /// The id of the command, as in `AppCommand.id` (sections use `go-to-section-1` to `-9`).
  final String id;

  /// The name in the Keyboard pane.
  final String title;

  /// The shortcut the application ships with.
  final CommandShortcut defaultShortcut;

  /// Whether the shortcut is a text-editing key (⌘Z inside a field, ⌘⌫ at the start of a line)
  /// and therefore not rebindable.
  final bool fixed;
}

/// The commands with a shortcut, in the order the Keyboard pane lists them.
///
/// The command registry (`appCommands`) takes its shortcuts from here, so that the palette, the
/// window's keys, the tooltips and the Keyboard pane cannot disagree.
final List<ShortcutEntry> shortcutCatalog = [
  const ShortcutEntry(
    'search',
    'Command palette',
    CommandShortcut(LogicalKeyboardKey.keyK, 'K'),
  ),
  const ShortcutEntry(
    'settings',
    'Settings...',
    CommandShortcut(LogicalKeyboardKey.comma, ','),
  ),
  const ShortcutEntry(
    'export-pdf',
    'Export PDF',
    CommandShortcut(LogicalKeyboardKey.keyE, 'E'),
  ),
  const ShortcutEntry(
    'undo',
    'Undo',
    CommandShortcut(LogicalKeyboardKey.keyZ, 'Z'),
    fixed: true,
  ),
  const ShortcutEntry(
    'redo',
    'Redo',
    CommandShortcut(LogicalKeyboardKey.keyZ, 'Z', shift: true),
    fixed: true,
  ),
  const ShortcutEntry(
    'toggle-outline',
    'Show or hide the outline',
    CommandShortcut(LogicalKeyboardKey.backslash, '\\'),
  ),
  const ShortcutEntry(
    'toggle-inspector',
    'Show or hide the inspector',
    CommandShortcut(LogicalKeyboardKey.backslash, '\\', option: true),
  ),
  const ShortcutEntry(
    'zoom-in',
    'Zoom in',
    CommandShortcut(LogicalKeyboardKey.equal, '+'),
  ),
  const ShortcutEntry(
    'zoom-out',
    'Zoom out',
    CommandShortcut(LogicalKeyboardKey.minus, '−'),
  ),
  const ShortcutEntry(
    'zoom-actual',
    'Actual size',
    CommandShortcut(LogicalKeyboardKey.digit0, '0'),
  ),
  const ShortcutEntry(
    'zoom-fit',
    'Fit the page to the window',
    CommandShortcut(LogicalKeyboardKey.digit9, '9'),
  ),
  const ShortcutEntry(
    'mark-state',
    'Keep this state in the history',
    CommandShortcut(LogicalKeyboardKey.keyS, 'S'),
  ),
  const ShortcutEntry(
    'new-version',
    'New version...',
    CommandShortcut(LogicalKeyboardKey.keyN, 'N', shift: true),
  ),
  const ShortcutEntry(
    'previous-version',
    'Open the previous version',
    CommandShortcut(LogicalKeyboardKey.bracketLeft, '['),
  ),
  const ShortcutEntry(
    'next-version',
    'Open the next version',
    CommandShortcut(LogicalKeyboardKey.bracketRight, ']'),
  ),
  const ShortcutEntry(
    'next-language',
    'Switch to the next language',
    CommandShortcut(LogicalKeyboardKey.keyL, 'L', control: true),
  ),
  const ShortcutEntry(
    'go-to-library',
    'Go to library',
    CommandShortcut(LogicalKeyboardKey.keyL, 'L', shift: true),
  ),
  const ShortcutEntry(
    'fill-form',
    'Fill a form...',
    CommandShortcut(LogicalKeyboardKey.keyF, 'F', option: true),
  ),
  const ShortcutEntry(
    'duplicate-entry',
    'Duplicate this entry',
    CommandShortcut(LogicalKeyboardKey.keyD, 'D'),
  ),
  const ShortcutEntry(
    'delete-block',
    'Delete this entry',
    CommandShortcut(LogicalKeyboardKey.backspace, '⌫'),
    fixed: true,
  ),
  for (var i = 1; i <= 9; i++)
    ShortcutEntry(
      sectionShortcutId(i),
      'Go to section $i',
      CommandShortcut(_digits[i - 1], '$i', shift: true),
    ),
];

const List<LogicalKeyboardKey> _digits = [
  LogicalKeyboardKey.digit1,
  LogicalKeyboardKey.digit2,
  LogicalKeyboardKey.digit3,
  LogicalKeyboardKey.digit4,
  LogicalKeyboardKey.digit5,
  LogicalKeyboardKey.digit6,
  LogicalKeyboardKey.digit7,
  LogicalKeyboardKey.digit8,
  LogicalKeyboardKey.digit9,
];

/// The shortcut id of "Go to section [number]" (1 to 9).
String sectionShortcutId(int number) => 'go-to-section-$number';

/// The shortcut that always accompanies "Zoom in" ("+" needs ⇧ on many keyboards). It follows
/// "Zoom in" when that is rebound, and is not listed.
const String zoomInShiftedId = 'zoom-in-shifted';

/// The shortcuts in force: the defaults of [shortcutCatalog] with the user's overrides.
@immutable
final class ShortcutMap {
  /// The effective shortcuts for [overrides] (command id to the stored combination). A stored
  /// combination that cannot be read, or belongs to a command that has no shortcut or whose
  /// shortcut is fixed, is ignored.
  factory ShortcutMap(Map<String, String> overrides) =>
      ShortcutMap._(_read(overrides));

  const ShortcutMap._(this._overrides);

  /// The shortcuts as shipped.
  const ShortcutMap.defaults() : _overrides = const {};

  final Map<String, CommandShortcut> _overrides;

  static Map<String, CommandShortcut> _read(Map<String, String> stored) {
    final read = <String, CommandShortcut>{};
    for (final entry in shortcutCatalog) {
      final text = stored[entry.id];
      if (text == null || entry.fixed) continue;
      final shortcut = ShortcutCodec.decode(text);
      if (shortcut != null) read[entry.id] = shortcut;
    }
    return read;
  }

  /// The commands that can have a shortcut, in listing order.
  List<ShortcutEntry> get entries => shortcutCatalog;

  /// The shortcut of the command [id] now, or `null` when it has none.
  CommandShortcut? of(String id) {
    if (id == zoomInShiftedId) {
      return _overrides.containsKey('zoom-in') ? null : _default(id);
    }
    return _overrides[id] ?? _default(id);
  }

  /// The hint for the shortcut of the command [id], for tooltips; `null` when it has none.
  RgKeyCombo? combo(String id) => of(id)?.combo;

  /// Whether the command [id] has a shortcut other than the shipped one.
  bool isChanged(String id) => _overrides.containsKey(id);

  /// The title of another command whose shortcut is [shortcut], or `null` when it is free.
  String? takenBy(String id, CommandShortcut shortcut) {
    for (final entry in shortcutCatalog) {
      if (entry.id == id) continue;
      final other = of(entry.id);
      if (other != null && ShortcutCodec.same(other, shortcut)) {
        return entry.title;
      }
    }
    return null;
  }

  static CommandShortcut? _default(String id) {
    if (id == zoomInShiftedId) {
      return const CommandShortcut(LogicalKeyboardKey.equal, '+', shift: true);
    }
    for (final entry in shortcutCatalog) {
      if (entry.id == id) return entry.defaultShortcut;
    }
    return null;
  }
}

/// The shortcuts in force, following the settings.
final shortcutMapProvider = Provider<ShortcutMap>((ref) {
  final overrides = ref.watch(
    settingsProvider.select((state) => state.value?.keyboardOverrides),
  );
  return overrides == null
      ? const ShortcutMap.defaults()
      : ShortcutMap(overrides);
});

/// Writing a shortcut as text for the settings file, and reading it back: modifiers then the
/// key, joined by `+`, for example `cmd+shift+n`. `cmd` is ⌘ on Apple platforms and Ctrl
/// elsewhere, `ctrl` the physical Control key on every platform.
abstract final class ShortcutCodec {
  static final Map<String, (LogicalKeyboardKey, String)> _keys = {
    'backslash': (LogicalKeyboardKey.backslash, '\\'),
    'equal': (LogicalKeyboardKey.equal, '+'),
    'minus': (LogicalKeyboardKey.minus, '−'),
    'bracketleft': (LogicalKeyboardKey.bracketLeft, '['),
    'bracketright': (LogicalKeyboardKey.bracketRight, ']'),
    'comma': (LogicalKeyboardKey.comma, ','),
    'period': (LogicalKeyboardKey.period, '.'),
    'slash': (LogicalKeyboardKey.slash, '/'),
    'semicolon': (LogicalKeyboardKey.semicolon, ';'),
    'quote': (LogicalKeyboardKey.quote, "'"),
    'backquote': (LogicalKeyboardKey.backquote, '`'),
    'space': (LogicalKeyboardKey.space, 'Space'),
    for (var i = 0; i <= 9; i++) 'digit$i': (_digit(i), '$i'),
    for (var i = 0; i < 26; i++)
      String.fromCharCode(0x61 + i): (
        _letter(i),
        String.fromCharCode(0x41 + i),
      ),
    for (var i = 1; i <= 12; i++) 'f$i': (_function(i), 'F$i'),
  };

  static LogicalKeyboardKey _digit(int i) =>
      LogicalKeyboardKey(LogicalKeyboardKey.digit0.keyId + i);

  static LogicalKeyboardKey _letter(int i) =>
      LogicalKeyboardKey(LogicalKeyboardKey.keyA.keyId + i);

  static LogicalKeyboardKey _function(int i) =>
      LogicalKeyboardKey(LogicalKeyboardKey.f1.keyId + i - 1);

  /// The text stored for [shortcut], or `null` when its key cannot be stored.
  static String? encode(CommandShortcut shortcut) {
    for (final MapEntry(key: name, value: (logical, _)) in _keys.entries) {
      if (logical == shortcut.key) {
        return [
          if (!shortcut.control) 'cmd',
          if (shortcut.control) 'ctrl',
          if (shortcut.option) 'alt',
          if (shortcut.shift) 'shift',
          name,
        ].join('+');
      }
    }
    return null;
  }

  /// The shortcut stored as [text], or `null` when it is not a combination this application
  /// can bind.
  static CommandShortcut? decode(String text) {
    final parts = text.toLowerCase().split('+');
    if (parts.length < 2) return null;
    final key = _keys[parts.last];
    if (key == null) return null;
    final modifiers = parts.sublist(0, parts.length - 1);
    const known = {'cmd', 'ctrl', 'alt', 'shift'};
    if (modifiers.any((m) => !known.contains(m)) ||
        modifiers.toSet().length != modifiers.length) {
      return null;
    }
    final control = modifiers.contains('ctrl');
    final command = modifiers.contains('cmd');
    final alt = modifiers.contains('alt');
    if (control && command) return null;
    // Every shortcut needs ⌘ (Ctrl) or Control; a bare key would steal typing.
    if (!control && !command) return null;
    return CommandShortcut(
      key.$1,
      key.$2,
      shift: modifiers.contains('shift'),
      option: alt,
      control: control,
    );
  }

  /// The shortcut for the key just pressed with the given modifiers, or `null` when the key is
  /// not bindable or neither ⌘ (Ctrl) nor Control is held (a letter alone would steal typing).
  /// [apple] says whether ⌘ is the main modifier.
  static CommandShortcut? fromKey(
    LogicalKeyboardKey key, {
    required bool meta,
    required bool controlKey,
    required bool alt,
    required bool shift,
    required bool apple,
  }) {
    for (final (logical, label) in _keys.values) {
      if (logical != key) continue;
      final command = apple ? meta : controlKey;
      final control = apple && controlKey;
      if (command && control) return null;
      if (!command && !control) return null;
      return CommandShortcut(
        key,
        label,
        shift: shift,
        option: alt,
        control: control,
      );
    }
    return null;
  }

  /// Whether two shortcuts are the same keys.
  static bool same(CommandShortcut a, CommandShortcut b) =>
      a.key == b.key &&
      a.shift == b.shift &&
      a.option == b.option &&
      a.control == b.control;
}
