import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'update_controller.dart';

/// Checks for an update once the window is up, when the build has an update feed and the last
/// check is a day old or more.
class UpdateHost extends ConsumerStatefulWidget {
  /// Wraps [child].
  const UpdateHost({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  ConsumerState<UpdateHost> createState() => _UpdateHostState();
}

class _UpdateHostState extends ConsumerState<UpdateHost> {
  @override
  void initState() {
    super.initState();
    Future.microtask(() {
      if (mounted) ref.read(updateControllerProvider.notifier).checkIfDue();
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
