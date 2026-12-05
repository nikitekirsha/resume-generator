import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/tour/controller/interface_tour_controller.dart';

import 'interface_tour_overlay.dart';

/// The layer of the editor window that shows the interface tour while it runs, and starts it the
/// first time the editor opens after the onboarding, once no agent's proposal is under review.
///
/// Place it as a child of a [Stack] that covers the window.
class InterfaceTourLayer extends ConsumerWidget {
  /// Creates the layer.
  const InterfaceTourLayer({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final step = ref.watch(interfaceTourProvider);
    final editorOpen = ref.watch(
      editorControllerProvider.select((state) => state.value != null),
    );
    final due = ref.watch(
      currentSettingsProvider.select(
        (settings) =>
            settings.onboardingCompleted && !settings.interfaceTourShown,
      ),
    );
    // A proposal under review has its own banner and popover on the page.
    final reviewing = ref.watch(
      proposalReviewProvider.select(
        (review) => review.isLoading || review.value != null,
      ),
    );
    if (step == null) {
      if (editorOpen && due && !reviewing) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (context.mounted && ref.read(interfaceTourProvider) == null) {
            ref.read(interfaceTourProvider.notifier).start();
          }
        });
      }
      return const SizedBox.shrink();
    }
    return Positioned.fill(child: InterfaceTourOverlay(step: step));
  }
}
