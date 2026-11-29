import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:rg_ui/rg_ui.dart';
import 'package:window_manager/window_manager.dart';

/// The title bar of the macOS window: the system's traffic lights stay where the system puts
/// them and the application's own content starts to their right.
///
/// Windows and Linux keep the system title bar for now (a frameless window with caption buttons
/// on the right is a later step), so the shell shows this bar on macOS only.
class TitleBar extends ConsumerWidget {
  /// Creates the title bar; [draggable] lets the window be moved by it.
  const TitleBar({this.draggable = true, super.key});

  /// Height from the design (`Title bar`).
  static const double height = 44;

  /// Space the native traffic lights take from the left edge: the design's left padding, the
  /// three buttons and the gap after them.
  static const double trafficLightsInset = 80;

  /// Whether dragging the bar moves the window.
  final bool draggable;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final editor = ref.watch(editorControllerProvider).value;
    final version = editor?.outline.versions
        .where((version) => version.open)
        .firstOrNull;
    final bar = Container(
      height: height,
      padding: const EdgeInsets.only(
        left: trafficLightsInset,
        right: RgSpacing.x3,
      ),
      decoration: const BoxDecoration(
        color: RgColors.bgWindow,
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        children: [
          if (editor != null) ...[
            Text(
              editor.resumeName,
              style: RgTextStyles.bodyStrong.copyWith(
                color: RgColors.textPrimary,
              ),
            ),
            if (version != null) ...[
              const SizedBox(width: _breadcrumbGap),
              Text(
                '/',
                style: RgTextStyles.body.copyWith(color: RgColors.textDisabled),
              ),
              const SizedBox(width: _breadcrumbGap),
              Text(
                version.name,
                style: RgTextStyles.body.copyWith(
                  color: RgColors.textSecondary,
                ),
              ),
            ],
          ],
        ],
      ),
    );
    return draggable ? DragToMoveArea(child: bar) : bar;
  }

  static const double _breadcrumbGap = 6;
}
