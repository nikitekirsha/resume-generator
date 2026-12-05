import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/features/outline/view/outline_panel.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';
import 'package:resume_generator/features/tour/view/tour_target_marker.dart';
import 'package:rg_ui/rg_ui.dart';

import 'page_canvas.dart';

/// The editor: the outline on the left, the canvas with the pages of the open version in the
/// middle and the inspector on the right. While the resume opens, a skeleton stands
/// in for them.
class EditorScreen extends ConsumerWidget {
  /// Creates the editor screen.
  const EditorScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final editor = ref.watch(editorControllerProvider);
    final ui = ref.watch(editorUiProvider);
    return editor.when(
      data: (state) => Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          TourTargetMarker(
            target: TourTarget.outline,
            child: ui.outlineOpen
                ? OutlinePanel(editor: state)
                : OutlineRail(editor: state),
          ),
          Expanded(
            child: TourTargetMarker(
              target: TourTarget.page,
              child: PageCanvas(editor: state),
            ),
          ),
          if (ui.inspectorOpen)
            TourTargetMarker(
              target: TourTarget.inspector,
              child: InspectorPanel(editor: state),
            ),
        ],
      ),
      loading: () => const _Opening(),
      error: (error, _) => ColoredBox(
        color: RgColors.bgCanvas,
        child: Center(
          child: Text(
            '$error',
            style: RgTextStyles.body.copyWith(color: RgColors.textSecondary),
          ),
        ),
      ),
    );
  }
}

/// The skeleton shown while the resume opens (states board, `Opening a resume`).
class _Opening extends StatelessWidget {
  const _Opening();

  static const double _outlineWidth = 150;
  static const double _padding = 28;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(_padding),
      child: Row(
        spacing: RgSpacing.x6,
        children: [
          const SizedBox(width: _outlineWidth, child: RgSkeleton.outline()),
          Expanded(child: RgSkeleton.page(message: tr('Opening...'))),
        ],
      ),
    );
  }
}
