import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/onboarding/controller/onboarding_controller.dart';
import 'package:rg_ui/rg_ui.dart';

/// Step 1: a welcome on the left and the ways to start on the right. 1, 2 and 3 pick a way,
/// Continue goes on and "Skip, open the library" leaves the onboarding.
class OnboardingStartStep extends ConsumerWidget {
  /// Creates the step.
  const OnboardingStartStep({super.key});

  /// Share of the width the left half takes (440 of 958).
  static const int _leftFlex = 440;

  /// Share of the width the right half takes (518 of 958).
  static const int _rightFlex = 518;

  /// Widths of the text on the left and of the choices on the right in the smallest window; in
  /// a larger window they stay this wide, centred in their halves.
  static const double _welcomeWidth = 344;
  static const double _choicesWidth = 437;

  static const double _labelSize = 10.5;
  static const double _titleSize = 28;
  static const double _leadSize = 14;

  static List<(OnboardingStart, RgIcons, String, String)> get _choices => [
    (
      OnboardingStart.importResume,
      RgIcons.upload,
      tr('Import a resume'),
      tr('PDF, DOCX or plain text'),
    ),
    (
      OnboardingStart.agent,
      RgIcons.terminal,
      tr('Have an agent draft it'),
      tr('Claude Code, Cursor and others, over a local connection'),
    ),
    (
      OnboardingStart.blankPage,
      RgIcons.plus,
      tr('Start with a blank page'),
      tr('Type your name and build from there'),
    ),
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final chosen = ref.watch(onboardingProvider.select((state) => state.start));
    final controller = ref.read(onboardingProvider.notifier);
    return CallbackShortcuts(
      bindings: {
        const RgKeyActivator(LogicalKeyboardKey.digit1): () =>
            controller.choose(_choices[0].$1),
        const RgKeyActivator(LogicalKeyboardKey.digit2): () =>
            controller.choose(_choices[1].$1),
        const RgKeyActivator(LogicalKeyboardKey.digit3): () =>
            controller.choose(_choices[2].$1),
      },
      child: FocusScope(
        autofocus: true,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const Expanded(flex: _leftFlex, child: _Welcome()),
            Expanded(
              flex: _rightFlex,
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 40),
                decoration: const BoxDecoration(
                  color: RgColors.bgSidebar,
                  border: Border(
                    left: BorderSide(color: RgColors.borderSubtle),
                  ),
                ),
                alignment: Alignment.center,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: _choicesWidth),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 10,
                    children: [
                      Text(
                        tr('HOW DO YOU WANT TO START?'),
                        style: RgTextStyles.groupLabel.copyWith(
                          fontSize: _labelSize,
                          color: RgColors.textTertiary,
                        ),
                      ),
                      for (var i = 0; i < _choices.length; i++)
                        RgChoiceCard(
                          icon: _choices[i].$2,
                          title: _choices[i].$3,
                          hint: _choices[i].$4,
                          keyLabel: '${i + 1}',
                          selected: chosen == _choices[i].$1,
                          onPressed: () => controller.choose(_choices[i].$1),
                        ),
                      Padding(
                        padding: const EdgeInsets.only(top: 10),
                        child: Row(
                          children: [
                            RgButton(
                              label: tr('Skip, open the library'),
                              kind: RgButtonKind.ghost,
                              onPressed: controller.skip,
                            ),
                            const Spacer(),
                            RgButton(
                              label: tr('Continue'),
                              icon: RgIcons.arrowRight,
                              kind: RgButtonKind.primary,
                              onPressed: controller.next,
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Welcome extends StatelessWidget {
  const _Welcome();

  @override
  Widget build(BuildContext context) {
    final computer = defaultTargetPlatform == TargetPlatform.macOS
        ? tr('this Mac')
        : tr('this computer');
    return Container(
      padding: const EdgeInsets.fromLTRB(48, 0, 48, 40),
      alignment: Alignment.center,
      child: ConstrainedBox(
        constraints: const BoxConstraints(
          maxWidth: OnboardingStartStep._welcomeWidth,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: RgSpacing.x4,
          children: [
            Text(
              tr('WELCOME'),
              style: RgTextStyles.groupLabel.copyWith(
                fontSize: OnboardingStartStep._labelSize,
                color: RgColors.textAccent,
              ),
            ),
            Text(
              tr('Bring the resume you already have, or start from scratch'),
              style: RgTextStyles.heading.copyWith(
                fontSize: OnboardingStartStep._titleSize,
                color: RgColors.textPrimary,
              ),
            ),
            Text(
              tr(
                'Write it once, keep a version for every job, and export a PDF that '
                'people and screening software both read correctly.',
              ),
              style: RgTextStyles.body.copyWith(
                fontSize: OnboardingStartStep._leadSize,
                height: 1.45,
                color: RgColors.textSecondary,
              ),
            ),
            Padding(
              padding: const EdgeInsets.only(top: RgSpacing.x2),
              child: Row(
                spacing: RgSpacing.x2,
                children: [
                  const RgIcon(RgIcons.lock, tone: RgIconTone.tertiary),
                  Flexible(
                    child: Text(
                      tr('Everything stays on {computer}. No account.', {
                        'computer': computer,
                      }),
                      style: RgTextStyles.hint.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
