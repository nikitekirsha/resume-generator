import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';

/// A 1 px divider between groups of items in an [RgMenu].
class RgMenuSeparator extends StatelessWidget {
  /// Creates a separator.
  const RgMenuSeparator({super.key});

  @override
  Widget build(BuildContext context) {
    return const SizedBox(
      height: 1,
      child: ColoredBox(color: RgColors.borderSubtle),
    );
  }
}
