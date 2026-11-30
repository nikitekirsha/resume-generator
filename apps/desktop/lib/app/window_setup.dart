import 'dart:io';
import 'dart:ui';

import 'package:resume_generator/shell/window_chrome.dart';
import 'package:window_manager/window_manager.dart';

/// Window geometry and chrome of the main window.
abstract final class WindowSetup {
  /// The size of the window when it opens: the design frame.
  static const Size initialSize = Size(1440, 900);

  /// The smallest window. With the outline (232) and the inspector (288) open it leaves the
  /// canvas 600 px, enough for the controls of the status bar and a page that scrolls
  /// sideways; below it the panels would have to overlap the page.
  static const Size minimumSize = Size(1120, 720);

  /// Who draws the title bar on this platform.
  static WindowChrome get chrome => Platform.isMacOS
      ? WindowChrome.macos
      : (Platform.isWindows || Platform.isLinux)
      ? WindowChrome.frameless
      : WindowChrome.system;

  /// Sizes and shows the window.
  ///
  /// On macOS the title bar is hidden with the native traffic lights kept, and the window
  /// background is transparent. On Windows and Linux the title bar is hidden altogether (the
  /// application draws the caption buttons).
  static Future<void> configure() async {
    final window = WindowManager.instance.getCurrent();
    if (window == null) return;
    switch (chrome) {
      case WindowChrome.macos:
        window
          ..titleBarStyle = TitleBarStyle.hidden
          ..isWindowControlButtonsVisible = true
          ..backgroundColor = const Color(0x00000000).toNative();
      case WindowChrome.frameless:
        window
          ..titleBarStyle = TitleBarStyle.hidden
          ..isWindowControlButtonsVisible = false;
      case WindowChrome.system:
        break;
    }
    window
      ..title = 'Resume Generator'
      ..setSize(initialSize.toNative(), false)
      ..minimumSize = minimumSize.toNative()
      ..center()
      ..show();
  }
}
