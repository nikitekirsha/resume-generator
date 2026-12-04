import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/onboarding/controller/onboarding_controller.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/shell/window_title_bar.dart';
import 'package:rg_ui/rg_ui.dart';

import 'onboarding_defaults_step.dart';
import 'onboarding_start_step.dart';

/// The first-run window: a bare title bar over step 1 (a way to start) or step 2 (two defaults).
class OnboardingWindow extends ConsumerWidget {
  /// The onboarding for [chrome].
  const OnboardingWindow({
    this.chrome = WindowChrome.macos,
    this.draggable = true,
    super.key,
  });

  /// Which platform draws the title bar's window controls.
  final WindowChrome chrome;

  /// Whether the title bar moves the window when dragged.
  final bool draggable;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final step = ref.watch(onboardingProvider.select((state) => state.step));
    return ColoredBox(
      color: RgColors.bgWindow,
      child: Column(
        children: [
          WindowTitleBar(
            chrome: chrome,
            draggable: draggable,
            content: const SizedBox.shrink(),
          ),
          Expanded(
            child: step == 1
                ? const OnboardingStartStep()
                : const OnboardingDefaultsStep(),
          ),
        ],
      ),
    );
  }
}
