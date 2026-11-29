import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:rg_ui/rg_ui.dart';

import 'page_canvas.dart';

/// The editor: the page canvas of the open resume. The outline and the inspector join it in the
/// next steps.
class EditorScreen extends ConsumerWidget {
  /// Creates the editor screen.
  const EditorScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final editor = ref.watch(editorControllerProvider);
    return editor.when(
      data: (state) => PageCanvas(scene: state.scene, outlines: state.outlines),
      loading: () => const ColoredBox(color: RgColors.bgCanvas),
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
