import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:rg_ui/rg_ui.dart';

/// Exports the open version as PDF and says how it went in a toast: "Downloaded" with a way to
/// show the file, or the reason the check blocked it. Shared by the title bar and the palette.
Future<void> exportPdfWithToast(WidgetRef ref, BuildContext context) async {
  final toaster = RgToaster.maybeOf(context);
  final reveal = ref.read(fileRevealerProvider);
  final outcome = await ref.read(editorControllerProvider.notifier).exportPdf();
  switch (outcome) {
    case ExportDone(:final fileName, :final path):
      toaster?.show(
        RgToastData(
          message: tr('Downloaded: {file}', {'file': fileName}),
          actionLabel: revealLabel,
          onAction: () => reveal(path),
        ),
      );
    case ExportBlocked(:final message):
      toaster?.show(
        RgToastData(message: _sentence(message), kind: RgToastKind.error),
      );
  }
}

String _sentence(String text) =>
    text.isEmpty ? text : '${text[0].toUpperCase()}${text.substring(1)}';
