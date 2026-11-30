import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:rg_ui/rg_ui.dart';

/// A source that could not be read: why, and the way out, which is another file or pasting the
/// text.
class ImportFailedScreen extends ConsumerWidget {
  /// The notice for [stage].
  const ImportFailedScreen({required this.stage, super.key});

  /// What failed.
  final ImportFailedStage stage;

  static (String, String) _words(BridgeError error) => switch (error.kind) {
    BridgeErrorKind.importNoTextLayer => (
      'This PDF has no text to read',
      'It looks like a scan: every page is a picture. Reading pictures is not '
          'supported yet. Export the original as a PDF with selectable text, or '
          'paste the text.',
    ),
    BridgeErrorKind.importEmpty => (
      'There is no text to read',
      'Nothing in it looks like a resume. Choose another file, or paste the text.',
    ),
    _ => ('This file can’t be read', _sentence(error.message)),
  };

  static String _sentence(String text) =>
      text.isEmpty ? text : '${text[0].toUpperCase()}${text.substring(1)}.';

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final flow = ref.read(importFlowProvider.notifier);
    final (title, message) = _words(stage.error);
    return Center(
      child: RgEmptyState(
        icon: RgIcons.alert,
        iconSize: 16,
        iconTone: RgIconTone.warning,
        title: title,
        message: message,
        actions: [
          RgButton(
            label: 'Choose another file…',
            icon: RgIcons.folder,
            onPressed: flow.chooseFile,
          ),
          RgButton(
            label: 'Paste the text instead',
            icon: RgIcons.clipboard,
            kind: RgButtonKind.primary,
            onPressed: flow.showPaste,
          ),
        ],
      ),
    );
  }
}
