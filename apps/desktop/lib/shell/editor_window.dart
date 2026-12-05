import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/editor/view/editor_screen.dart';
import 'package:resume_generator/features/tour/view/interface_tour_layer.dart';

import 'editor_shortcuts.dart';
import 'status_bar.dart';
import 'title_bar.dart';
import 'window_chrome.dart';

/// The editor window: title bar, the editor and the status bar under the editor's shortcuts, and
/// the interface tour over them while it runs.
class EditorWindow extends StatelessWidget {
  /// The editor window for [chrome].
  const EditorWindow({
    this.chrome = WindowChrome.system,
    this.draggable = true,
    super.key,
  });

  /// Who draws the title bar.
  final WindowChrome chrome;

  /// Whether the application's title bar moves the window when dragged.
  final bool draggable;

  @override
  Widget build(BuildContext context) {
    return EditorShortcuts(
      child: Stack(
        children: [
          Positioned.fill(
            child: Column(
              children: [
                TitleBar(chrome: chrome, draggable: draggable),
                const Expanded(child: EditorScreen()),
                const StatusBar(),
              ],
            ),
          ),
          const InterfaceTourLayer(),
        ],
      ),
    );
  }
}
