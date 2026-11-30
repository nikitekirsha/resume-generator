import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/import/view/import_drop_target.dart';
import 'package:resume_generator/features/import/view/import_window.dart';
import 'package:resume_generator/features/library/view/library_window.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_route.dart';
import 'editor_window.dart';
import 'window_chrome.dart';

/// The frame of the main window: the screen of the current route (the library, the editor or the
/// import) with toasts above it. A file dropped on the library or the import starts an import.
class AppShell extends ConsumerWidget {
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
  Widget build(BuildContext context, WidgetRef ref) {
    final route = ref.watch(appRouteProvider);
    return RgToasterHost(
      child: switch (route) {
        LibraryRoute() => ImportDropTarget(
          child: LibraryWindow(chrome: chrome, draggable: draggableTitleBar),
        ),
        EditorRoute() => EditorWindow(
          chrome: chrome,
          draggable: draggableTitleBar,
        ),
        ImportRoute() => ImportDropTarget(
          child: ImportWindow(chrome: chrome, draggable: draggableTitleBar),
        ),
      },
    );
  }
}
