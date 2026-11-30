import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/model/page_blocks.dart';

/// The window's keyboard shortcuts: ⌘\ outline, ⌥⌘\ inspector, ⌘− ⌘+ ⌘0 ⌘9 zoom, ⌘Z and ⇧⌘Z undo
/// and redo (while a field is edited the page editor takes them first), ⌘D duplicates the entry
/// under the pointer or being edited and ⌘⌫ deletes it after asking (while a field is edited ⌘⌫
/// deletes to the start of the line instead). On Windows and Linux
/// Ctrl and Alt take the place of ⌘ and ⌥.
class EditorShortcuts extends ConsumerWidget {
  /// Wraps [child] with the shortcuts.
  const EditorShortcuts({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ui = ref.read(editorUiProvider.notifier);
    final editor = ref.read(editorControllerProvider.notifier);
    final controls = ref.read(pageControlsProvider.notifier);
    final apple =
        defaultTargetPlatform == TargetPlatform.macOS ||
        defaultTargetPlatform == TargetPlatform.iOS;
    SingleActivator key(
      LogicalKeyboardKey key, {
      bool option = false,
      bool shift = false,
    }) => SingleActivator(
      key,
      meta: apple,
      control: !apple,
      alt: option,
      shift: shift,
    );
    return CallbackShortcuts(
      bindings: {
        key(LogicalKeyboardKey.backslash): ui.toggleOutline,
        key(LogicalKeyboardKey.backslash, option: true): ui.toggleInspector,
        key(LogicalKeyboardKey.minus): ui.zoomOut,
        key(LogicalKeyboardKey.equal): ui.zoomIn,
        key(LogicalKeyboardKey.equal, shift: true): ui.zoomIn,
        key(LogicalKeyboardKey.digit0): ui.actualSize,
        key(LogicalKeyboardKey.digit9): ui.fit,
        key(LogicalKeyboardKey.keyZ): editor.undo,
        key(LogicalKeyboardKey.keyZ, shift: true): editor.redo,
        key(LogicalKeyboardKey.keyD): () {
          final block = controls.activeTarget;
          if (block != null && block.kind == PageBlockKind.entry) {
            controls.duplicate(block);
          }
        },
        key(LogicalKeyboardKey.backspace): () {
          final block = controls.activeTarget;
          if (block != null) controls.confirmDelete(context, block);
        },
      },
      child: Focus(autofocus: true, child: child),
    );
  }
}
