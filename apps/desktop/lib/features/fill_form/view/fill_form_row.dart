import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// One value of the form: its label, the value and a copy icon. Clicking anywhere on the row
/// copies the value; the row then says "Copied".
class FillFormRow extends StatelessWidget {
  /// A row that shows [display] under [label].
  const FillFormRow({
    required this.label,
    required this.display,
    required this.copied,
    required this.divider,
    required this.onCopy,
    super.key,
  });

  /// Width of the label column, from the design.
  static const double labelWidth = 92;

  /// Left padding of a copied row: its fill extends to the left of the label column.
  static const double _copiedInset = RgSpacing.x2;

  static const double _verticalPadding = 7;

  /// What forms call the value.
  final String label;

  /// What the row shows.
  final String display;

  /// Whether the value was just copied.
  final bool copied;

  /// Whether a line separates the row from the next one.
  final bool divider;

  /// Copies the value.
  final VoidCallback onCopy;

  @override
  Widget build(BuildContext context) {
    return RgPressable(
      onPressed: onCopy,
      semanticLabel: '$label, $display. Copy',
      mouseCursor: SystemMouseCursors.click,
      builder: (context, interaction) {
        final fill = copied
            ? RgColors.bgSelected
            : interaction.hovered
            ? RgColors.bgHover
            : null;
        return RgFocusRing(
          visible: interaction.focusVisible,
          radius: RgRadii.controlValue,
          child: Container(
            decoration: BoxDecoration(
              color: fill,
              borderRadius: fill == null ? null : RgRadii.control,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: EdgeInsets.fromLTRB(
                    copied ? _copiedInset : 0,
                    _verticalPadding,
                    RgSpacing.x2,
                    _verticalPadding,
                  ),
                  child: Row(
                    spacing: RgSpacing.x2,
                    children: [
                      SizedBox(
                        width: copied ? labelWidth - _copiedInset : labelWidth,
                        child: Text(
                          label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: RgTextStyles.small.copyWith(
                            color: copied
                                ? RgColors.textSecondary
                                : RgColors.textTertiary,
                          ),
                        ),
                      ),
                      Expanded(
                        child: Text(
                          display,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: RgTextStyles.body.copyWith(
                            color: RgColors.textPrimary,
                          ),
                        ),
                      ),
                      if (copied)
                        const RgBadge(
                          label: 'Copied',
                          kind: RgBadgeKind.success,
                        )
                      else
                        const RgTooltip(
                          message: 'Click a value to copy it',
                          child: RgIcon(
                            RgIcons.copy,
                            tone: RgIconTone.secondary,
                          ),
                        ),
                    ],
                  ),
                ),
                if (divider && !copied) const RgDivider(),
              ],
            ),
          ),
        );
      },
    );
  }
}
