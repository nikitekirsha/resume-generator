import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

/// A key that runs a command with ⌘ (Ctrl on Windows and Linux), and optionally ⇧ and ⌥ (Alt).
@immutable
final class CommandShortcut {
  /// The [key] shown as [label] ("K", "\\", "−").
  const CommandShortcut(
    this.key,
    this.label, {
    this.shift = false,
    this.option = false,
    this.control = false,
  });

  /// The key.
  final LogicalKeyboardKey key;

  /// The text of the key in a shortcut hint.
  final String label;

  /// Whether ⇧ is held.
  final bool shift;

  /// Whether ⌥ (Alt) is held.
  final bool option;

  /// Whether the physical Control key is used on every platform, not ⌘.
  final bool control;

  /// The activator for the platform: ⌘ on Apple platforms, Ctrl elsewhere. It matches the key
  /// on any keyboard layout.
  RgKeyActivator activator({required bool apple}) => RgKeyActivator(
    key,
    meta: apple && !control,
    control: control || !apple,
    alt: option,
    shift: shift,
  );

  /// The hint shown in the palette and in tooltips.
  RgKeyCombo get combo => RgKeyCombo(
    label,
    command: !control,
    control: control,
    shift: shift,
    option: option,
  );
}

/// What a command needs to run: the widget tree it was started from.
@immutable
final class CommandHost {
  /// The [ref] and [context] of the window.
  const CommandHost(this.ref, this.context);

  /// Providers.
  final WidgetRef ref;

  /// A context below the toaster, for toasts and dialogs.
  final BuildContext context;
}

/// One thing the user can do, listed in the command palette and bound to a shortcut when it has
/// one. The palette and the keyboard use the same list, so a shortcut is never missing from the
/// palette and the palette never shows a shortcut that does not work.
@immutable
final class AppCommand {
  /// A command named [title] in [group].
  const AppCommand({
    required this.id,
    required this.title,
    required this.group,
    required this.icon,
    required this.run,
    this.shortcut,
    this.inPalette = true,
    this.enabled = true,
  });

  /// A stable name, used to remember recent commands.
  final String id;

  /// What the palette shows.
  final String title;

  /// The palette group the command is listed in.
  final String group;

  /// The icon in front of the title.
  final RgIcons icon;

  /// The key that runs it, if any.
  final CommandShortcut? shortcut;

  /// Whether the palette lists it; some shortcuts only make sense on the page.
  final bool inPalette;

  /// Whether the palette lists it now (there is no job post to fit to, nothing to undo). Its
  /// shortcut works either way: the core decides what an undo with nothing to undo does.
  final bool enabled;

  /// Does it.
  final void Function(CommandHost host) run;
}

/// Whether the shortcuts use ⌘ (Apple platforms) or Ctrl.
bool get usesCommandKey =>
    defaultTargetPlatform == TargetPlatform.macOS ||
    defaultTargetPlatform == TargetPlatform.iOS;

/// The last commands run from the palette, newest first.
class RecentCommands extends Notifier<List<String>> {
  /// How many are remembered.
  static const int limit = 6;

  @override
  List<String> build() => const [];

  /// Remembers that [id] was just run.
  void record(String id) =>
      state = [id, ...state.where((other) => other != id)].take(limit).toList();
}

/// The commands run lately, for the palette's "Recent" group.
final recentCommandsProvider = NotifierProvider<RecentCommands, List<String>>(
  RecentCommands.new,
);
