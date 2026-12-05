import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/shell/window_title_bar.dart';
import 'package:rg_ui/rg_ui.dart';

import 'import_drop_screen.dart';

/// Lets a file be dropped anywhere on the window it wraps: it starts an import. While a file is
/// dragged over the window, the drop zone covers everything below the title bar.
///
/// `desktop_drop` is used because it covers macOS, Windows and Linux with a small native part
/// and no extra toolchain.
class ImportDropTarget extends ConsumerStatefulWidget {
  /// Wraps [child].
  const ImportDropTarget({required this.child, super.key});

  /// The window.
  final Widget child;

  @override
  ConsumerState<ImportDropTarget> createState() => _ImportDropTargetState();
}

class _ImportDropTargetState extends ConsumerState<ImportDropTarget> {
  static const double _inset = 32;

  bool _over = false;

  @override
  Widget build(BuildContext context) {
    return DropTarget(
      onDragEntered: (_) => setState(() => _over = true),
      onDragExited: (_) => setState(() => _over = false),
      onDragDone: (details) {
        setState(() => _over = false);
        if (details.files.isEmpty) return;
        ref
            .read(importFlowProvider.notifier)
            .readFile(details.files.first.path);
      },
      child: Stack(
        children: [
          widget.child,
          if (_over)
            Positioned(
              left: 0,
              top: WindowTitleBar.height,
              right: 0,
              bottom: 0,
              child: ColoredBox(
                color: RgColors.bgWindow,
                child: Padding(
                  padding: const EdgeInsets.all(_inset),
                  child: RgDropZone(
                    child: DropZoneContent(
                      title: tr('Drop your resume here'),
                      hint: dropHint,
                      actions: const [],
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
