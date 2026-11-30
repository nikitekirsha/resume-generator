import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../controller/page_controls_controller.dart';

/// Marks the presses inside [child] as taken by a control, so the page under it does not start
/// editing the text beneath the control.
class PointerClaim extends ConsumerWidget {
  /// Wraps [child].
  const PointerClaim({required this.child, super.key});

  /// The control.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) => Listener(
    onPointerDown: (_) =>
        ref.read(pageControlsProvider.notifier).claimPointer(),
    child: child,
  );
}
