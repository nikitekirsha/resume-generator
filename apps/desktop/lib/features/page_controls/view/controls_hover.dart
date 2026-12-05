import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../controller/page_controls_controller.dart';

/// Tells the page that the pointer is on a control of the hovered block (its handle or its
/// toolbar), so the controls stay while the pointer is on them.
class ControlsHover extends ConsumerWidget {
  /// Wraps [child].
  const ControlsHover({required this.child, super.key});

  /// The control.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(pageControlsProvider.notifier);
    return MouseRegion(
      onEnter: (_) => controller.enterControls(),
      onExit: (_) => controller.exitControls(),
      child: child,
    );
  }
}
