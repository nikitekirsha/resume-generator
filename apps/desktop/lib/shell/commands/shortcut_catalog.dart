import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:rg_ui/rg_ui.dart' show RgKeyCombo, tr;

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
List<ShortcutEntry> get shortcutCatalog => [
  ShortcutEntry(
    'search',
    tr('Command palette'),
    const CommandShortcut(LogicalKeyboardKey.keyK, 'K'),
  ),
  ShortcutEntry(
    'settings',
    tr('Settings...'),
    const CommandShortcut(LogicalKeyboardKey.comma, ','),
  ),
  ShortcutEntry(
    'export-pdf',
    tr('Export PDF'),
    const CommandShortcut(LogicalKeyboardKey.keyE, 'E'),
  ),
  ShortcutEntry(
    'undo',
    tr('Undo'),
    const CommandShortcut(LogicalKeyboardKey.keyZ, 'Z'),
    fixed: true,
  ),
  ShortcutEntry(
    'redo',
    tr('Redo'),
    const CommandShortcut(LogicalKeyboardKey.keyZ, 'Z', shift: true),
    fixed: true,
  ),
  ShortcutEntry(
    'toggle-outline',
    tr('Show or hide the outline'),
    const CommandShortcut(LogicalKeyboardKey.backslash, '\\'),
  ),
  ShortcutEntry(
    'toggle-inspector',
    tr('Show or hide the inspector'),
    const CommandShortcut(LogicalKeyboardKey.backslash, '\\', option: true),
  ),
  ShortcutEntry(
    'zoom-in',
    tr('Zoom in'),
    const CommandShortcut(LogicalKeyboardKey.equal, '+'),
  ),
  ShortcutEntry(
    'zoom-out',
    tr('Zoom out'),
    const CommandShortcut(LogicalKeyboardKey.minus, '−'),
  ),
  ShortcutEntry(
    'zoom-actual',
    tr('Actual size'),
    const CommandShortcut(LogicalKeyboardKey.digit0, '0'),
  ),
  ShortcutEntry(
    'zoom-fit',
    tr('Fit the page to the window'),
    const CommandShortcut(LogicalKeyboardKey.digit9, '9'),
  ),
  ShortcutEntry(
    'mark-state',
    tr('Keep this state in the history'),
    const CommandShortcut(LogicalKeyboardKey.keyS, 'S'),
  ),
  ShortcutEntry(
    'new-version',
    tr('New version...'),
    const CommandShortcut(LogicalKeyboardKey.keyN, 'N', shift: true),
  ),
  ShortcutEntry(
    'previous-version',
    tr('Open the previous version'),
    const CommandShortcut(LogicalKeyboardKey.bracketLeft, '['),
  ),
  ShortcutEntry(
    'next-version',
    tr('Open the next version'),
    const CommandShortcut(LogicalKeyboardKey.bracketRight, ']'),
  ),
  ShortcutEntry(
    'next-language',
    tr('Switch to the next language'),
    const CommandShortcut(LogicalKeyboardKey.keyL, 'L', control: true),
  ),
  ShortcutEntry(
    'go-to-library',
    tr('Go to library'),
    const CommandShortcut(LogicalKeyboardKey.keyL, 'L', shift: true),
  ),
  ShortcutEntry(
    'fill-form',
    tr('Fill a form...'),
    const CommandShortcut(LogicalKeyboardKey.keyF, 'F', option: true),
  ),
  ShortcutEntry(
    'duplicate-entry',
    tr('Duplicate this entry'),
    const CommandShortcut(LogicalKeyboardKey.keyD, 'D'),
  ),
  ShortcutEntry(
    'delete-block',
    tr('Delete this entry'),
    const CommandShortcut(LogicalKeyboardKey.backspace, '⌫'),
    fixed: true,
  ),
  for (var i = 1; i <= 9; i++)
    ShortcutEntry(
      sectionShortcutId(i),
      tr('Go to section {number}', {'number': i}),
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
    'space': (LogicalKeyboardKey.space, tr('Space')),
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
