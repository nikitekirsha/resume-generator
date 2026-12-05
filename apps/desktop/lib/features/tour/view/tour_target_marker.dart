import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/tour/controller/interface_tour_controller.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';

/// Marks [child] as the part of the window the interface tour calls [target], so the tour can
/// find where it is. It adds nothing to the layout.
class TourTargetMarker extends ConsumerStatefulWidget {
  /// Marks [child] as [target].
  const TourTargetMarker({
    required this.target,
    required this.child,
    super.key,
  });

  /// What the tour calls this part.
  final TourTarget target;

  /// The part itself.
  final Widget child;

  @override
  ConsumerState<TourTargetMarker> createState() => _TourTargetMarkerState();
}

class _TourTargetMarkerState extends ConsumerState<TourTargetMarker> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) ref.read(tourTargetsLaidOutProvider.notifier).laidOut();
    });
  }

  @override
  Widget build(BuildContext context) {
    return KeyedSubtree(
      key: ref.watch(tourTargetKeysProvider)[widget.target],
      child: widget.child,
    );
  }
}
