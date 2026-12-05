import 'package:flutter/widgets.dart';

import '../i18n/rg_strings.dart';
import '../icons/rg_icon.dart';
import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/text_styles.dart';
import 'rg_button.dart';
import 'rg_icon_button.dart';

/// The meaning of an [RgBanner], which sets its colors and icon.
enum RgBannerKind {
  /// A neutral notice.
  info(RgIcons.help, RgIconTone.secondary),

  /// Something needs attention.
  warning(RgIcons.alert, RgIconTone.warning),

  /// Something failed.
  error(RgIcons.alert, RgIconTone.danger),

  /// A new version of the app is ready.
  update(RgIcons.zap, RgIconTone.accent);

  const RgBannerKind(this.icon, this.tone);

  /// The glyph in front of the message.
  final RgIcons icon;

  /// The tone of [icon].
  final RgIconTone tone;
}

/// An inline strip under the title bar: an icon, one line of text, an action
/// and an optional close button.
///
/// The strip is [height] high and as wide as its parent. The action is a
/// secondary button, or a primary one for [RgBannerKind.update]. The close
/// button shows when [onClose] is set.
class RgBanner extends StatelessWidget {
  /// Creates a banner of [kind] saying [message].
  const RgBanner({
    required this.kind,
    required this.message,
    this.actionLabel,
    this.onAction,
    this.onClose,
    super.key,
  }) : assert(
         (actionLabel == null) == (onAction == null),
         'actionLabel and onAction go together',
       );

  /// Height of the strip.
  static const double height = 40;

  /// Gap between the icon, the message and the buttons.
  static const double gap = 10;

  /// The meaning of the banner.
  final RgBannerKind kind;

  /// The text, one line.
  final String message;

  /// The label of the action button, such as "Retry".
  final String? actionLabel;

  /// Called when the action button is pressed.
  final VoidCallback? onAction;

  /// Called when the close button is pressed; the button is hidden when null.
  final VoidCallback? onClose;

  @override
  Widget build(BuildContext context) {
    final (fill, border, text) = switch (kind) {
      RgBannerKind.info => (
        RgColors.bgSurface,
        RgColors.borderDefault,
        RgColors.textSecondary,
      ),
      RgBannerKind.warning => (
        RgColors.statusWarningBg,
        RgColors.statusWarning,
        RgColors.textPrimary,
      ),
      RgBannerKind.error => (
        RgColors.statusDangerBg,
        RgColors.statusDanger,
        RgColors.textPrimary,
      ),
      RgBannerKind.update => (
        RgColors.bgSelected,
        RgColors.accentSoftBorder,
        RgColors.textPrimary,
      ),
    };
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        height: height,
        padding: const EdgeInsets.only(left: 14, right: 10),
        decoration: BoxDecoration(
          color: fill,
          border: Border.all(color: border),
          borderRadius: RgRadii.popover,
        ),
        child: Row(
          spacing: gap,
          children: [
            RgIcon(kind.icon, tone: kind.tone),
            Expanded(
              child: Text(
                message,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.body.copyWith(color: text),
              ),
            ),
            if (actionLabel != null)
              RgButton(
                label: actionLabel!,
                kind: kind == RgBannerKind.update
                    ? RgButtonKind.primary
                    : RgButtonKind.secondary,
                onPressed: onAction,
              ),
            if (onClose != null)
              RgIconButton(
                icon: RgIcons.close,
                label: tr('Close'),
                onPressed: onClose,
              ),
          ],
        ),
      ),
    );
  }
}
