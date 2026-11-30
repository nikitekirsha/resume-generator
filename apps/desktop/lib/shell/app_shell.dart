import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/editor/view/editor_screen.dart';
import 'package:rg_ui/rg_ui.dart';

import 'editor_shortcuts.dart';
import 'status_bar.dart';
import 'title_bar.dart';
import 'window_chrome.dart';

/// The frame of the main window: title bar, the editor, the status bar, with toasts above.
class AppShell extends StatelessWidget {
  /// Creates the shell; [chrome] says who draws the title bar.
  const AppShell({
    this.chrome = WindowChrome.system,
    this.draggableTitleBar = true,
    super.key,
  });

  /// Who draws the title bar; [WindowChrome.system] adds none.
  final WindowChrome chrome;

  /// Whether the application's title bar moves the window when dragged.
  final bool draggableTitleBar;

  @override
  Widget build(BuildContext context) {
    return RgToasterHost(
      child: EditorShortcuts(
        child: Column(
          children: [
            TitleBar(chrome: chrome, draggable: draggableTitleBar),
            const Expanded(child: EditorScreen()),
            const StatusBar(),
          ],
        ),
      ),
    );
  }
}
