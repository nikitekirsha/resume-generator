import 'dart:io';
import 'dart:ui';

import 'package:window_manager/window_manager.dart';

/// Window geometry and chrome of the main window.
abstract final class WindowSetup {
  /// The size of the window when it opens: the design frame.
  static const Size initialSize = Size(1440, 900);

  /// The smallest window. With the outline (232) and the inspector (288) open it leaves the
  /// canvas 600 px, enough for the controls of the status bar and a page that scrolls
  /// sideways; below it the panels would have to overlap the page.
  static const Size minimumSize = Size(1120, 720);

  /// Whether the application draws its own title bar (macOS only for now).
  static bool get customTitleBar => Platform.isMacOS;

  /// Sizes and shows the window.
  ///
  /// On macOS the title bar is hidden with the native traffic lights kept, and the window
  /// background is transparent. Windows and Linux keep the system title bar.
  static Future<void> configure() async {
    final window = WindowManager.instance.getCurrent();
    if (window == null) return;
    if (customTitleBar) {
      window
        ..titleBarStyle = TitleBarStyle.hidden
        ..isWindowControlButtonsVisible = true
        ..backgroundColor = const Color(0x00000000).toNative();
    }
    window
      ..title = 'Resume Generator'
      ..setSize(initialSize.toNative(), false)
      ..minimumSize = minimumSize.toNative()
      ..center()
      ..show();
  }
}
