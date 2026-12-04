import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/onboarding/controller/onboarding_controller.dart';
import 'package:resume_generator/features/settings/controller/setting_choices.dart';
import 'package:resume_generator/features/settings/view/general_pane.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

/// Step 2: the paper size and the phone region, then "Open Resume Generator".
///
/// The design's "Allow agents on this Mac" comes with the agent server (stage 9).
class OnboardingDefaultsStep extends ConsumerWidget {
  /// Creates the step.
  const OnboardingDefaultsStep({super.key});

  /// Width of the card in the design.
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
                        'STEP 2 OF 2',
                        style: RgTextStyles.groupLabel.copyWith(
                          fontSize: _stepSize,
                          color: RgColors.textTertiary,
                        ),
                      ),
                      Text(
                        'Two quick defaults',
                        style: RgTextStyles.heading.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                      Text(
                        'Change any of this later in Settings.',
                        style: RgTextStyles.body.copyWith(
                          color: RgColors.textTertiary,
                        ),
                      ),
                    ],
                  ),
                  _Labeled(
                    label: 'Paper size',
                    child: RgSegmentedControl<PageSizeView>(
                      semanticLabel: 'Paper size',
                      value: state.paperSize,
                      onChanged: controller.setPaperSize,
                      segments: [
                        for (final entry in paperSizeNames.entries)
                          RgSegment(value: entry.key, label: entry.value),
                      ],
                    ),
                  ),
                  _Labeled(
                    label: 'Phone region',
                    child: PhoneRegionSelect(
                      value: state.phoneRegion,
                      onChanged: controller.setPhoneRegion,
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Row(
                      children: [
                        RgButton(
                          label: 'Back',
                          icon: RgIcons.back,
                          kind: RgButtonKind.ghost,
                          onPressed: controller.back,
                        ),
                        const Spacer(),
                        RgButton(
                          label: 'Open Resume Generator',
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
