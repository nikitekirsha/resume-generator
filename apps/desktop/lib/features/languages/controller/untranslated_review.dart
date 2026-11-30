import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';

/// The texts the open language lacks, with the text that prints in their place.
///
/// Read again when the document, the open language or the open version changes.
final untranslatedTextsProvider = FutureProvider.autoDispose
    .family<List<UntranslatedTextView>, ({int revision, String key})>((
      ref,
      request,
    ) async {
      final editor = ref.read(editorControllerProvider).value;
      return editor == null ? const [] : editor.session.untranslatedTexts();
    });

/// Where the review of untranslated texts stands: the field it visited last.
class UntranslatedReview extends Notifier<String?> {
  @override
  String? build() => null;

  /// Forgets the field visited last, for example when another language opens.
  void reset() => state = null;

  /// Moves the editor to the next untranslated text, after the one visited last (the first one
  /// at the start and after the last one), and starts editing it.
  Future<void> next() async {
    final session = ref.read(editorControllerProvider).value?.session;
    if (session == null) return;
    final fields = [
      for (final text in await session.untranslatedTexts()) text.field,
    ];
    if (fields.isEmpty) {
      state = null;
      return;
    }
    final last = state == null ? -1 : fields.indexOf(state!);
    final field = fields[(last + 1) % fields.length];
    state = field;
    ref.read(editorUiProvider.notifier).scrollTo(field.split('.').first);
    await ref.read(pageEditingProvider.notifier).startEditing(field);
  }
}

/// Provider of [UntranslatedReview].
final untranslatedReviewProvider =
    NotifierProvider<UntranslatedReview, String?>(UntranslatedReview.new);
