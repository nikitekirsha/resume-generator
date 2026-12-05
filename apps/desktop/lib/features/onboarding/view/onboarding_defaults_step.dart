import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/onboarding/controller/onboarding_controller.dart';
import 'package:resume_generator/features/settings/controller/setting_choices.dart';
import 'package:resume_generator/features/settings/view/general_pane.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

/// Step 2: the paper size, the phone region and whether to allow agents, then "Open Resume
/// Generator".
class OnboardingDefaultsStep extends ConsumerWidget {
  /// Creates the step.
  const OnboardingDefaultsStep({super.key});

  /// Width of the card.
  static const double cardWidth = 480;

  static const double _stepSize = 10.5;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(onboardingProvider);
    final controller = ref.read(onboardingProvider.notifier);
    return FocusScope(
      autofocus: true,
      child: Center(
        child: SizedBox(
          width: cardWidth,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: RgColors.bgSurface,
              border: Border.all(color: RgColors.borderSubtle),
              borderRadius: RgRadii.dialog,
            ),
            child: Padding(
              padding: const EdgeInsets.all(28),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 18,
                children: [
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: RgSpacing.x1,
                    children: [
                      Text(
                        tr('STEP 2 OF 2'),
                        style: RgTextStyles.groupLabel.copyWith(
                          fontSize: _stepSize,
                          color: RgColors.textTertiary,
                        ),
                      ),
                      Text(
                        tr('Two quick defaults'),
                        style: RgTextStyles.heading.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                      Text(
                        tr('Change any of this later in Settings.'),
                        style: RgTextStyles.body.copyWith(
                          color: RgColors.textTertiary,
                        ),
                      ),
                    ],
                  ),
                  _Labeled(
                    label: tr('Paper size'),
                    child: RgSegmentedControl<PageSizeView>(
                      semanticLabel: tr('Paper size'),
                      value: state.paperSize,
                      onChanged: controller.setPaperSize,
                      segments: [
                        for (final entry in paperSizeNames.entries)
                          RgSegment(value: entry.key, label: entry.value),
                      ],
                    ),
                  ),
                  _Labeled(
                    label: tr('Phone region'),
                    child: PhoneRegionSelect(
                      value: state.phoneRegion,
                      onChanged: controller.setPhoneRegion,
                    ),
                  ),
                  _AgentsRow(
                    allowed: state.allowAgents,
                    onChanged: controller.setAllowAgents,
                  ),
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Row(
                      children: [
                        RgButton(
                          label: tr('Back'),
                          icon: RgIcons.back,
                          kind: RgButtonKind.ghost,
                          onPressed: controller.back,
                        ),
                        const Spacer(),
                        RgButton(
                          label: tr('Open Resume Generator'),
                          kind: RgButtonKind.primary,
                          onPressed: controller.finish,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _AgentsRow extends StatelessWidget {
  const _AgentsRow({required this.allowed, required this.onChanged});

  final bool allowed;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final computer = defaultTargetPlatform == TargetPlatform.macOS
        ? tr('this Mac')
        : tr('this computer');
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      decoration: BoxDecoration(
        color: RgColors.bgWindow,
        border: Border.all(color: RgColors.borderSubtle),
        borderRadius: RgRadii.popover,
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
                  tr('Allow agents on {computer}', {'computer': computer}),
                  style: RgTextStyles.bodyStrong.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                Text(
                  tr(
                    'Lets tools like Claude Code propose edits. Each one is reviewed '
                    'by you. Off is fine.',
                  ),
                  style: RgTextStyles.smallParagraph.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
              ],
            ),
          ),
          RgSwitch(value: allowed, onChanged: onChanged),
        ],
      ),
    );
  }
}

class _Labeled extends StatelessWidget {
  const _Labeled({required this.label, required this.child});

  final String label;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x1,
      children: [
        Text(
          label,
          style: RgTextStyles.small.copyWith(color: RgColors.textSecondary),
        ),
        child,
      ],
    );
  }
}
