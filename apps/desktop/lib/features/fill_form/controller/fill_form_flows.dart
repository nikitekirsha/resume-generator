import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/settings/controller/interface_language.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/fill_form_launch.dart';
import 'fill_form_launcher.dart';

/// Opening the Fill a form window from the editor: the title bar's menu, the Check tab, the
/// palette and the shortcut share this step.
abstract final class FillFormFlows {
  /// Opens the window for the open resume, listing the open version in the editing language, or
  /// brings the resume's window to the front. Says so in a toast when it could not.
  static Future<void> open(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final resumeId = ref.read(editorResumeIdProvider);
    final editor = ref.read(editorControllerProvider).value;
    if (resumeId == null || editor == null) return;
    final outcome = await ref
        .read(fillFormLauncherProvider)
        .open(
          FillFormLaunch(
            resumeId: resumeId,
            folder: ref.read(activeDataFolderProvider),
            versionId: editor.openVersion?.id,
            language: editor.views.languages.current,
            interfaceLanguage: ref.read(interfaceLanguageProvider).value,
          ),
        );
    switch (outcome) {
      case FillFormOpening.started || FillFormOpening.broughtToFront:
        break;
      case FillFormOpening.alreadyOpen:
        toaster?.show(
          RgToastData(
            message: tr('The Fill a form window is open already.'),
            kind: RgToastKind.info,
          ),
        );
      case FillFormOpening.failed:
        toaster?.show(
          RgToastData(
            message: tr('The Fill a form window could not be opened.'),
            kind: RgToastKind.error,
          ),
        );
    }
  }
}
