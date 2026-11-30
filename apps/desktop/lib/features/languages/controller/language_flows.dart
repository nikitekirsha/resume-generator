import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';

/// Switching the editing language from the keyboard.
abstract final class LanguageFlows {
  /// Switches to the language [offset] places after the open one, wrapping around.
  static Future<void> openNeighbour(WidgetRef ref, int offset) async {
    final languages = ref.read(editorControllerProvider).value?.views.languages;
    if (languages == null || languages.all.length < 2) return;
    final open = languages.all.indexOf(languages.current);
    await ref
        .read(editorControllerProvider.notifier)
        .selectLanguage(languages.all[(open + offset) % languages.all.length]);
  }
}
