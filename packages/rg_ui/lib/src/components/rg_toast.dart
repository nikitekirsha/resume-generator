import 'package:flutter/widgets.dart';

import '../icons/rg_icon.dart';
import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/shadows.dart';
import '../tokens/text_styles.dart';
import 'rg_button.dart';
import 'rg_toast_data.dart';

/// A toast: a short message with an icon and an optional action button.
///
/// This is the visual only; [RgToaster] shows, stacks and dismisses toasts.
class RgToast extends StatelessWidget {
  /// Creates a toast for [data]. [onAction] runs when its action is pressed.
  const RgToast({required this.data, this.onAction, super.key});

  /// The widest a toast grows before its message wraps.
  static const double maxWidth = 480;

  /// Gap between the icon, the message and the action.
  static const double gap = 10;

  /// Padding of a toast without an action.
  static const EdgeInsets _padding = EdgeInsets.symmetric(
    vertical: 10,
    horizontal: 14,
  );

  /// Padding of a toast with an action: the 28 px button sits closer to the
  /// right edge.
  static const EdgeInsets _actionPadding = EdgeInsets.fromLTRB(14, 10, 8, 10);

  /// The toast content.
  final RgToastData data;

  /// Called when the action button is pressed.
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final failed = data.kind == RgToastKind.error;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: maxWidth),
      child: Container(
        padding: data.actionLabel == null ? _padding : _actionPadding,
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(
            color: failed ? RgColors.statusDanger : RgColors.borderDefault,
          ),
          borderRadius: RgRadii.dialog,
          boxShadow: RgShadows.toast,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: gap,
          children: [
            RgIcon(data.kind.icon, tone: data.kind.tone),
            Flexible(
              child: Text(
                data.message,
                style: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
              ),
            ),
            if (data.actionLabel != null)
              RgButton(
                label: data.actionLabel!,
                kind: RgButtonKind.ghost,
                onPressed: onAction,
              ),
          ],
        ),
      ),
    );
  }
}
