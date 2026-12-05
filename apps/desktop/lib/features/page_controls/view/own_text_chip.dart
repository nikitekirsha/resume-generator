import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The chip above a field whose text only the open version has: the "Own text" badge, what it
/// means, and a button that gives the field back to the shared text.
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
  String get tooltip => tr(
    'Rewritten for "{version}" only. Click to go back to the shared text',
    {'version': versionName},
  );

  @override
  Widget build(BuildContext context) {
    return RgFloatingToolbar.chip(
      children: [
        RgTooltip(
          message: tooltip,
          child: RgBadge(label: tr('Own text'), kind: RgBadgeKind.accent),
        ),
        Text(
          tr('Rewritten for "{version}" only', {'version': versionName}),
          style: RgTextStyles.small.copyWith(color: RgColors.textSecondary),
        ),
        RgButton(
          label: tr('Back to shared'),
          kind: RgButtonKind.ghost,
          onPressed: onBackToShared,
        ),
      ],
    );
  }

  /// Height of the chip.
  static const double height = 36;
}
