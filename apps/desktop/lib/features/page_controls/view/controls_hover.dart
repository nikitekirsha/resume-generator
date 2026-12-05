import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../controller/page_controls_controller.dart';

/// Tells the page that the pointer is on a control of the hovered block (its handle or its
/// toolbar), so the controls stay while the pointer is on them.
class ControlsHover extends ConsumerStatefulWidget {
  /// Wraps [child].
  const ControlsHover({required this.child, super.key});

  /// The control.
  final Widget child;

  @override
  ConsumerState<ControlsHover> createState() => _ControlsHoverState();
}

class _ControlsHoverState extends ConsumerState<ControlsHover> {
  late final PageControlsController _controller = ref.read(
    pageControlsProvider.notifier,
  );
  bool _inside = false;

  @override
  void dispose() {
    // A control removed under the pointer (its block was hidden or deleted) gets no exit
    // event, and the page would keep waiting for the pointer to leave it.
    if (_inside) _controller.exitControls();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) {
        _inside = true;
        _controller.enterControls();
      },
      onExit: (_) {
        _inside = false;
        _controller.exitControls();
      },
      child: widget.child,
    );
  }
}
