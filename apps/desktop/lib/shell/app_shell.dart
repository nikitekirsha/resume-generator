import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/editor/view/editor_screen.dart';

import 'status_bar.dart';
import 'title_bar.dart';

/// The frame of the main window: title bar (macOS), the editor, the status bar.
class AppShell extends StatelessWidget {
  /// Creates the shell; [titleBar] adds the application's own title bar.
  const AppShell({
    this.titleBar = false,
    this.draggableTitleBar = true,
    super.key,
  });

  /// Whether the window has no system title bar and the application draws one.
  final bool titleBar;

  /// Whether the application's title bar moves the window when dragged.
  final bool draggableTitleBar;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        if (titleBar) TitleBar(draggable: draggableTitleBar),
        const Expanded(child: EditorScreen()),
        const StatusBar(),
      ],
    );
  }
}
