import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';

/// The last row of an [RgSettingsCard] when it only holds buttons (design: the row of
/// "Back up now" and "Restore from backup...").
class RgSettingsActionRow extends StatelessWidget {
  /// A row of [children], placed from the left.
  const RgSettingsActionRow({required this.children, super.key});

  static const EdgeInsets _padding = EdgeInsets.fromLTRB(
    RgSpacing.x4,
    10,
    RgSpacing.x4,
    RgSpacing.x3,
  );

  /// The buttons.
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: const BoxDecoration(
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Padding(
        padding: _padding,
        child: Row(spacing: RgSpacing.x2, children: children),
      ),
    );
  }
}
