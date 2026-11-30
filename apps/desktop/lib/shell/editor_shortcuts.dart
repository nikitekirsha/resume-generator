import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/shell/commands/app_command.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:resume_generator/shell/commands/command_registry.dart';

/// The window's keyboard shortcuts, built from the same command list as the command palette
/// (`appCommands`): ⌘K the palette, ⌘E export, ⌘\ outline, ⌥⌘\ inspector, ⌘− ⌘+ ⌘0 ⌘9 zoom, ⌘S
/// keeps a state in the history, ⇧⌘N a new version, ⌘[ and ⌘] the previous and next version, ⌃L
/// the next language, ⇧⌘1 to ⇧⌘9 jump to a section, ⌘Z and ⇧⌘Z undo and redo (while a field is
/// edited the page editor takes them first), ⌘D duplicates the entry under the pointer or being
/// edited and ⌘⌫ deletes it after asking (while a field is edited ⌘⌫ deletes to the start of the
/// line instead). On Windows and Linux Ctrl and Alt take the place of ⌘ and ⌥.
class EditorShortcuts extends ConsumerWidget {
  /// Wraps [child] with the shortcuts.
  const EditorShortcuts({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // The shortcuts of the sections follow the outline.
    ref.watch(
      editorControllerProvider.select((state) => state.value?.outline.sections),
    );
    final host = CommandHost(ref, context);
    void openPalette() => showCommandPalette(context, ref);
    final apple = usesCommandKey;
    final bindings = <ShortcutActivator, VoidCallback>{};
    for (final command in appCommands(ref, openPalette: openPalette)) {
      final shortcut = command.shortcut;
      if (shortcut == null) continue;
      // The command is looked up again when the key is pressed: whether it is enabled and what it
      // does depend on the state of the window at that moment, not at the last build.
      bindings[shortcut.activator(apple: apple)] = () {
        for (final current in appCommands(ref, openPalette: openPalette)) {
          if (current.id == command.id) {
            current.run(host);
            return;
          }
        }
      };
    }
    // A focus scope, not a plain focus node: when a focused control is removed (a panel that
    // rebuilds), focus falls back to this scope, which is still under the shortcuts, instead of
    // to the root above them, where the window's shortcuts would stop working.
    return CallbackShortcuts(
      bindings: bindings,
      child: FocusScope(autofocus: true, child: child),
    );
  }
}
