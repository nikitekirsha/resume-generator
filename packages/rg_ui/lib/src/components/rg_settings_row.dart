import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// One setting in an [RgSettingsCard]: a title with an optional hint on the left and a control
/// on the right, under a hairline.
class RgSettingsRow extends StatelessWidget {
  /// A row titled [title]; [hint] explains it and [trailing] is its control.
  const RgSettingsRow({
    required this.title,
    this.hint,
    this.monospaceHint = false,
    this.trailing,
    super.key,
  });

  static const EdgeInsets _padding = EdgeInsets.symmetric(
    horizontal: RgSpacing.x4,
    vertical: 10,
  );

  /// The setting's name.
  final String title;

  /// A line under the title in the tertiary color.
  final String? hint;

  /// Whether [hint] is set in the code face, as a path is.
  final bool monospaceHint;

  /// The control at the far end.
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final hintStyle = monospaceHint ? RgTextStyles.code : RgTextStyles.small;
    return DecoratedBox(
      decoration: const BoxDecoration(
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Padding(
        padding: _padding,
        child: Row(
          spacing: RgSpacing.x4,
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  Text(
                    title,
                    style: RgTextStyles.body.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                  if (hint != null)
                    Text(
                      hint!,
                      style: hintStyle.copyWith(color: RgColors.textTertiary),
                    ),
                ],
              ),
            ),
            ?trailing,
          ],
        ),
      ),
    );
  }
}
