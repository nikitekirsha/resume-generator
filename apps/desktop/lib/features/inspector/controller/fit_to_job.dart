import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:rg_ui/rg_ui.dart';

/// Runs "Fit to the job" on the open version and tells the user what it did, with an Undo that
/// reverts the whole step. Shared by the Content tab, the version menu and the command palette.
Future<void> fitToTheJob(WidgetRef ref, BuildContext context) async {
  final toaster = RgToaster.maybeOf(context);
  final editor = ref.read(editorControllerProvider.notifier);
  final unticked = await editor.fitToJob();
  toaster?.show(
    unticked == 0
        ? const RgToastData(
            message: 'Nothing to untick: every bullet has a keyword.',
            kind: RgToastKind.info,
          )
        : RgToastData(
            message:
                'Fitted to the job: $unticked ${unticked == 1 ? 'point' : 'points'} unticked.',
            kind: RgToastKind.info,
            actionLabel: 'Undo',
            onAction: editor.undo,
          ),
  );
}

/// Shows the keyword match of the job post in the Content tab.
void showKeywordMatch(WidgetRef ref) {
  ref.read(editorUiProvider.notifier)
    ..showTab(InspectorTab.content)
    ..matchKeywords();
}
