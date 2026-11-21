import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// The vertical hairline between groups of controls in an [RgFloatingToolbar].
class RgToolbarDivider extends StatelessWidget {
  /// Creates a divider.
  const RgToolbarDivider({super.key});

  /// Height of the hairline.
  static const double height = 16;

  @override
  Widget build(BuildContext context) {
    return const SizedBox(
      width: 1,
      height: height,
      child: ColoredBox(color: RgColors.borderDefault),
    );
  }
}
