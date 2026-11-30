import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The agent server card. The server itself comes later, so the card always reads "off" and its
/// controls do nothing yet.
class AgentTab extends StatelessWidget {
  /// Creates the tab.
  const AgentTab({super.key});

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 14,
      children: [
        Container(
          padding: const EdgeInsets.symmetric(
            horizontal: 14,
            vertical: RgSpacing.x3,
          ),
          decoration: BoxDecoration(
            color: RgColors.bgSurface,
            border: Border.all(color: RgColors.borderSubtle),
            borderRadius: RgRadii.popover,
          ),
          child: Row(
            spacing: 10,
            children: [
              const DecoratedBox(
                decoration: BoxDecoration(
                  color: RgColors.textDisabled,
                  shape: BoxShape.circle,
                ),
                child: SizedBox.square(dimension: 8),
              ),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 1,
                  children: [
                    Text(
                      'Agent server is off',
                      style: RgTextStyles.bodyStrong.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      'Nothing is listening',
                      style: RgTextStyles.code.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
              ),
              RgSwitch(value: false, onChanged: (_) {}),
            ],
          ),
        ),
        Text(
          'Tools like Claude Code or Cursor can read your resumes and propose edits while the server is on. '
          'It listens on this Mac only, and every proposed change waits for your approval.',
          style: RgTextStyles.bodyParagraph.copyWith(
            color: RgColors.textSecondary,
          ),
        ),
        RgButton(
          label: 'Turn the agent server on',
          kind: RgButtonKind.primary,
          expand: true,
          onPressed: () {},
        ),
      ],
    );
  }
}
