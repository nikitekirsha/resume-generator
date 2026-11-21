import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// A 1 px horizontal hairline in `border/subtle` that fills the width it is
/// given. It separates groups in menus and panels.
class RgDivider extends StatelessWidget {
  /// Creates a divider.
  const RgDivider({super.key});

  /// Thickness of the line.
  static const double thickness = 1;

  @override
  Widget build(BuildContext context) {
    return const ExcludeSemantics(
      child: SizedBox(
        height: thickness,
        width: double.infinity,
        child: ColoredBox(color: RgColors.borderSubtle),
      ),
    );
  }
}
