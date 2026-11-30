import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The mark in the margin beside a field the open version rewrote for itself. The design has no
/// separate mark, only its tooltip ("Rewritten for “Senior” only. Click to go back to the shared
/// text"), so this is a small accent dot; pressing it gives the field back to the shared text.
class OwnTextMark extends StatelessWidget {
  /// A mark for a field rewritten for [versionName].
  const OwnTextMark({
    required this.versionName,
    required this.onBackToShared,
    super.key,
  });

  /// The open version.
  final String versionName;

  /// Goes back to the shared text.
  final VoidCallback onBackToShared;

  /// Size of the clickable area, in logical pixels.
  static const double hitSize = 16;

  static const double _dot = 6;

  @override
  Widget build(BuildContext context) {
    return RgTooltip(
      message:
          'Rewritten for “$versionName” only. Click to go back to the shared text',
      child: RgPressable(
        onPressed: onBackToShared,
        semanticLabel: 'Own text for $versionName',
        mouseCursor: SystemMouseCursors.click,
        builder: (context, interaction) => SizedBox(
          width: hitSize,
          height: hitSize,
          child: Center(
            child: Container(
              width: _dot,
              height: _dot,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: interaction.hovered
                    ? RgColors.accentHover
                    : RgColors.accentDefault,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
