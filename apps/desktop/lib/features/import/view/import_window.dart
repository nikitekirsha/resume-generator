import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/shell/window_title_bar.dart';
import 'package:rg_ui/rg_ui.dart';

import 'import_drop_screen.dart';
import 'import_failed_screen.dart';
import 'import_linkedin_screen.dart';
import 'import_paste_screen.dart';
import 'import_reading_screen.dart';
import 'import_review_screen.dart';
import 'privacy_note.dart';

/// The import inside the main window: a title bar naming the source ("Import · alex-morgan-cv.pdf")
/// with a way back, and the screen of the import's current stage. Esc goes back to the library.
class ImportWindow extends ConsumerWidget {
  /// The import window for [chrome].
  const ImportWindow({
    this.chrome = WindowChrome.macos,
    this.draggable = true,
    super.key,
  });

  /// Which platform draws the title bar's window controls.
  final WindowChrome chrome;

  /// Whether the title bar moves the window when dragged.
  final bool draggable;

  static const double _padding = 32;
  static const double _gap = 20;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final stage = ref.watch(importFlowProvider);
    final flow = ref.read(importFlowProvider.notifier);
    return CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.escape): flow.cancel},
      child: FocusScope(
        autofocus: true,
        child: ColoredBox(
          color: RgColors.bgWindow,
          child: Column(
            children: [
              WindowTitleBar(
                chrome: chrome,
                draggable: draggable,
                content: Row(
                  children: [
                    RgTooltip(
                      message: 'Back to the library',
                      shortcut: const RgKeyCombo.special(RgSpecialKey.escape),
                      child: RgIconButton(
                        icon: RgIcons.back,
                        label: 'Back to the library',
                        onPressed: flow.cancel,
                      ),
                    ),
                    const Spacer(),
                    Text(
                      stage.title,
                      style: RgTextStyles.bodyStrong.copyWith(
                        color: RgColors.textSecondary,
                      ),
                    ),
                    const Spacer(),
                    // Balances the button on the left so the title stays centered.
                    const SizedBox(width: RgSpacing.control),
                  ],
                ),
              ),
              Expanded(child: _body(stage)),
            ],
          ),
        ),
      ),
    );
  }

  Widget _body(ImportStage stage) {
    if (stage is ImportReviewStage) return ImportReviewScreen(stage: stage);
    final Widget content = switch (stage) {
      ImportDropStage(linkedIn: false) => const ImportDropScreen(),
      ImportDropStage(linkedIn: true) => const ImportLinkedInScreen(),
      ImportPasteStage() => const ImportPasteScreen(),
      ImportReadingStage() => ImportReadingScreen(stage: stage),
      ImportFailedStage() => ImportFailedScreen(stage: stage),
      ImportReviewStage() => const SizedBox.shrink(),
    };
    return Padding(
      padding: const EdgeInsets.all(_padding),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: _gap,
        children: [
          Expanded(child: content),
          const PrivacyNote(),
        ],
      ),
    );
  }
}
