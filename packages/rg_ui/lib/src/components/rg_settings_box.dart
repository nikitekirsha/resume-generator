import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/spacing.dart';
import 'rg_settings_card.dart';

/// A card of settings without rows: a surface with a border that holds one free-form [child]
/// (design: `Card / Location`, `Card / History`, `Card / Updates`).
class RgSettingsBox extends StatelessWidget {
  /// A box around [child].
  const RgSettingsBox({
    required this.child,
    this.padding = const EdgeInsets.all(RgSpacing.x4),
    super.key,
  });

  /// The inside padding.
  final EdgeInsets padding;

  /// The content.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: RgColors.bgSurface,
        border: Border.all(color: RgColors.borderSubtle),
        borderRadius: BorderRadius.circular(RgSettingsCard.radius),
      ),
      child: Padding(padding: padding, child: child),
    );
  }
}
