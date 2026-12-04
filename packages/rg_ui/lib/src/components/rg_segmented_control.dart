import 'package:flutter/widgets.dart';

import '../interaction/rg_roving_group.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/text_styles.dart';
import 'rg_segment.dart';

/// A row of mutually exclusive [segments] with one selected, for a choice
/// between a few short options such as "A4 | US Letter".
///
/// The control is 30 px high and shares its width equally between the
/// segments, so it fills the width it is given; with [expand] off every
/// segment is as wide as its label and the control is only as wide as they are. The selected segment is
/// raised; keyboard focus shows as a 1 px `border/focus` outline inside the
/// segment, because the control clips its content like the design does.
/// Left and Right select the neighbouring segment and move focus to it; Tab
/// reaches only the selected segment. The control is disabled when
/// [onChanged] is null.
class RgSegmentedControl<T> extends StatelessWidget {
  /// Creates a control showing [segments] with [value] selected.
  const RgSegmentedControl({
    required this.segments,
    required this.value,
    required this.onChanged,
    this.semanticLabel,
    this.expand = true,
    super.key,
  });

  /// Height of the control.
  static const double height = 30;

  /// Height of a segment.
  static const double segmentHeight = 24;

  /// Space between the segments and between the segments and the border.
  static const double inset = 2;

  /// Space left and right of a label when the segments hug their labels.
  static const double hugPadding = 12;

  /// The choices, in order.
  final List<RgSegment<T>> segments;

  /// The value of the selected segment.
  final T value;

  /// Called with the value of the segment the user picked; null disables the
  /// control.
  final ValueChanged<T>? onChanged;

  /// Names the choice for assistive technology.
  final String? semanticLabel;

  /// Whether the segments share the width they are given; off, each hugs its label.
  final bool expand;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: semanticLabel,
      child: RgRovingGroup<T>(
        value: value,
        onChanged: onChanged,
        axis: Axis.horizontal,
        child: Container(
          height: height,
          padding: const EdgeInsets.all(inset),
          decoration: BoxDecoration(
            color: RgColors.bgInput,
            borderRadius: RgRadii.control,
            border: Border.all(color: RgColors.borderSubtle),
          ),
          child: Row(
            mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
            spacing: inset,
            children: [
              for (final segment in segments)
                _share(
                  RgRovingItem<T>(
                    value: segment.value,
                    enabled: segment.enabled,
                    builder: (context, interaction, selected) {
                      final Color color;
                      if (!interaction.enabled) {
                        color = RgColors.textDisabled;
                      } else if (selected ||
                          interaction.hovered ||
                          interaction.pressed) {
                        color = RgColors.textPrimary;
                      } else {
                        color = RgColors.textSecondary;
                      }
                      return Container(
                        height: segmentHeight,
                        padding: expand
                            ? null
                            : const EdgeInsets.symmetric(
                                horizontal: hugPadding,
                              ),
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: selected ? RgColors.bgRaised : null,
                          borderRadius: RgRadii.chip,
                          border: interaction.focusVisible
                              ? Border.all(color: RgColors.borderFocus)
                              : null,
                        ),
                        child: Text(
                          segment.label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style:
                              (selected
                                      ? RgTextStyles.smallStrong
                                      : RgTextStyles.small)
                                  .copyWith(color: color),
                        ),
                      );
                    },
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _share(Widget segment) => expand ? Expanded(child: segment) : segment;
}
