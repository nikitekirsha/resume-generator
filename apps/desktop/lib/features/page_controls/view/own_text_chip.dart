import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The chip above a field whose text only the open version has: the "Own text" badge, what it
/// means, and a button that gives the field back to the shared text (design: `Toolbar / Own
/// text chip`).
class OwnTextChip extends StatelessWidget {
  /// A chip for a field rewritten for [versionName].
  const OwnTextChip({
    required this.versionName,
    required this.onBackToShared,
    super.key,
  });

  /// The open version.
  final String versionName;

  /// Goes back to the shared text.
  final VoidCallback onBackToShared;

  /// The tooltip of the badge.
  String get tooltip =>
      'Rewritten for "$versionName" only. Click to go back to the shared text';

  @override
  Widget build(BuildContext context) {
    return RgFloatingToolbar.chip(
      children: [
        RgTooltip(
          message: tooltip,
          child: const RgBadge(label: 'Own text', kind: RgBadgeKind.accent),
        ),
        Text(
          'Rewritten for "$versionName" only',
          style: RgTextStyles.small.copyWith(color: RgColors.textSecondary),
        ),
        RgButton(
          label: 'Back to shared',
          kind: RgButtonKind.ghost,
          onPressed: onBackToShared,
        ),
      ],
    );
  }

  /// Height of the chip.
  static const double height = 36;
}
