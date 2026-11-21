import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';
import 'rg_key_combo.dart';
import 'rg_shortcut.dart';

/// The visual of a tooltip without any behavior: the surface with a message
/// and an optional shortcut, or the rich form with a title and a description.
///
/// `RgTooltip` shows it in an overlay; it is public so that the forms can be
/// shown statically, for example in documentation.
class RgTooltipBubble extends StatelessWidget {
  /// The plain form: a [message] with an optional [shortcut].
  const RgTooltipBubble.plain({
    required String this.message,
    this.shortcut,
    this.platform,
    super.key,
  }) : title = null,
       description = null;

  /// The rich form: a bold [title] and a [description] sentence.
  const RgTooltipBubble.rich({
    required String this.title,
    required String this.description,
    super.key,
  }) : message = null,
       shortcut = null,
       platform = null;

  /// Corner radius of the plain forms; the rich form uses [RgRadii.control].
  static const double plainRadius = 5;

  /// Height of the plain form without its 1 px border: 24 px in the design.
  static const double plainMinInnerHeight = 22;

  /// The tooltip drop shadow: `0 4 12`, black at 40%.
  static const List<BoxShadow> shadow = [
    BoxShadow(color: Color(0x66000000), offset: Offset(0, 4), blurRadius: 12),
  ];

  /// The message.
  final String? message;

  /// The title.
  final String? title;

  /// The description.
  final String? description;

  /// The shortcut.
  final RgKeyCombo? shortcut;

  /// The platform.
  final TargetPlatform? platform;

  @override
  Widget build(BuildContext context) {
    final rich = message == null;
    final Widget content;
    if (rich) {
      content = Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 2,
        children: [
          Text(
            title!,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: RgTextStyles.smallStrong.copyWith(
              color: RgColors.textPrimary,
            ),
          ),
          Text(
            description!,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: RgTextStyles.smallParagraph.copyWith(
              color: RgColors.textSecondary,
            ),
          ),
        ],
      );
    } else {
      content = Row(
        mainAxisSize: MainAxisSize.min,
        spacing: RgSpacing.x2,
        children: [
          Flexible(
            child: Text(
              message!,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: RgTextStyles.small.copyWith(color: RgColors.textPrimary),
            ),
          ),
          if (shortcut != null)
            RgShortcut(shortcut!, platform: platform, spacing: RgSpacing.x2),
        ],
      );
    }
    return DecoratedBox(
      decoration: BoxDecoration(
        color: rich || shortcut != null
            ? RgColors.bgRaised
            : RgColors.bgPressed,
        border: Border.all(color: RgColors.borderDefault),
        borderRadius: rich
            ? RgRadii.control
            : const BorderRadius.all(Radius.circular(plainRadius)),
        boxShadow: shadow,
      ),
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: rich ? 0 : plainMinInnerHeight),
        child: Align(
          alignment: Alignment.centerLeft,
          widthFactor: 1,
          heightFactor: 1,
          child: Padding(
            padding: rich
                ? const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: RgSpacing.x2,
                  )
                : const EdgeInsets.symmetric(horizontal: RgSpacing.x2),
            child: content,
          ),
        ),
      ),
    );
  }
}
