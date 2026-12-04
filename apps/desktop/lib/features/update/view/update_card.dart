import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/features/update/controller/update_controller.dart';
import 'package:resume_generator/features/update/model/update_state.dart';
import 'package:resume_generator/features/update/model/update_text.dart';
import 'package:rg_ui/rg_ui.dart';

/// The card of the General pane with the version and, when this build has an update feed, what
/// the last check found and the button for the next step. Without a feed it shows the version
/// only.
class UpdateCard extends ConsumerWidget {
  /// Creates the card.
  const UpdateCard({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final hasFeed = ref.watch(
      appConfigProvider.select((config) => config.updateFeed != null),
    );
    final state = hasFeed ? ref.watch(updateControllerProvider) : null;
    final now = ref.watch(appClockProvider)();
    final label = state == null ? null : updateButtonLabel(state);
    final failed = state is UpdateFailed;
    return RgSettingsBox(
      padding: const EdgeInsets.symmetric(
        horizontal: RgSpacing.x4,
        vertical: RgSpacing.x3,
      ),
      child: Row(
        spacing: RgSpacing.x4,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 2,
              children: [
                Text(
                  updateTitle(),
                  style: RgTextStyles.bannerTitle.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                if (state != null)
                  Semantics(
                    liveRegion: true,
                    child: Text(
                      updateHint(state, now),
                      style: RgTextStyles.small.copyWith(
                        color: failed
                            ? RgColors.statusDanger
                            : RgColors.textTertiary,
                      ),
                    ),
                  ),
              ],
            ),
          ),
          if (label != null)
            RgButton(
              label: label,
              kind: state is UpdateReady || state is UpdateAvailable
                  ? RgButtonKind.primary
                  : RgButtonKind.secondary,
              onPressed: () =>
                  ref.read(updateControllerProvider.notifier).primaryAction(),
            ),
        ],
      ),
    );
  }
}
