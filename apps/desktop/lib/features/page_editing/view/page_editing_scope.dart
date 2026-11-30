import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:rg_ui/rg_ui.dart';

/// Gives the keys to the page editor while a field is being edited, and shows why an edit
/// failed. Wrap the pages of the canvas in it.
class PageEditingScope extends ConsumerWidget {
  /// Wraps [child].
  const PageEditingScope({required this.child, super.key});

  /// The pages.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(pageEditingProvider.notifier);
    ref.listen(pageEditingProvider.select((state) => state.failure), (
      _,
      failure,
    ) {
      if (failure != null) {
        RgToaster.maybeOf(
          context,
        )?.show(RgToastData(message: failure, kind: RgToastKind.error));
      }
    });
    return Focus(
      focusNode: controller.focusNode,
      skipTraversal: true,
      onKeyEvent: (_, event) => controller.handleKey(event),
      child: child,
    );
  }
}
