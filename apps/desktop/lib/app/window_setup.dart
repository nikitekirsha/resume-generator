import 'dart:async';
import 'dart:io';
import 'dart:ui';

import 'package:flutter/services.dart';
import 'package:resume_generator/features/fill_form/view/fill_form_title_bar.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/shell/window_title_bar.dart';
import 'package:window_manager/window_manager.dart';

/// Window geometry and chrome of the main window.
abstract final class WindowSetup {
  /// The size of the window when it opens: the design frame.
  static const Size initialSize = Size(1440, 900);

  /// The smallest window. With the outline (232) and the inspector (288) open it leaves the
  /// canvas 600 px, enough for the controls of the status bar and a page that scrolls
  /// sideways; below it the panels would have to overlap the page.
  static const Size minimumSize = Size(1120, 720);

  /// The size of the Fill a form window: the design frame. It cannot be made smaller.
  static const Size fillFormSize = Size(400, 760);

  /// Who draws the title bar on this platform.
  static WindowChrome get chrome => Platform.isMacOS
      ? WindowChrome.macos
      : (Platform.isWindows || Platform.isLinux)
      ? WindowChrome.frameless
      : WindowChrome.system;

  /// The left edge of the first traffic light, a light's diameter and the distance between
  /// the centres of two lights (design: `Traffic lights` in the title bars).
  static const double trafficLightsLeft = 14;
  static const double trafficLightDiameter = 12;
  static const double trafficLightsSpacing = 20;

  /// Places the macOS traffic lights; the runner answers it (`MainFlutterWindow.swift`).
  static const MethodChannel _windowChannel = MethodChannel(
    'resume_generator/window',
  );

  /// How long [configure] waits for the window to take its initial size. A screen smaller than
  /// the design frame clamps the window, which then never reaches it.
  static const Duration sizeTimeout = Duration(seconds: 1);

  /// Sizes and shows the main window, and returns once Flutter sees the new size.
  ///
  /// On macOS the title bar is hidden with the native traffic lights kept, and the window
  /// background is transparent. On Windows and Linux the title bar is hidden altogether (the
  /// application draws the caption buttons). Resizing is asynchronous on the native side;
  /// waiting for it keeps the first frames from being laid out for the old size and then
  /// jumping, which also moves what a first click lands on.
  static Future<void> configure() => _configure(
    title: 'Resume Generator',
    titleBarHeight: WindowTitleBar.height,
    size: initialSize,
    minimum: minimumSize,
  );

  /// Sizes and shows the Fill a form window, always on top, like [configure].
  static Future<void> configureFillForm() => _configure(
    title: 'Fill a form',
    titleBarHeight: FillFormTitleBar.height,
    size: fillFormSize,
    minimum: fillFormSize,
    alwaysOnTop: true,
  );

  static Future<void> _configure({
    required String title,
    required double titleBarHeight,
    required Size size,
    required Size minimum,
    bool alwaysOnTop = false,
  }) async {
    final window = WindowManager.instance.getCurrent();
    if (window == null) return;
    switch (chrome) {
      case WindowChrome.macos:
        window
          ..titleBarStyle = TitleBarStyle.hidden
          ..isWindowControlButtonsVisible = true
          ..backgroundColor = const Color(0x00000000).toNative();
        await _windowChannel.invokeMethod<void>('placeWindowButtons', {
          'barHeight': titleBarHeight,
          'left': trafficLightsLeft,
          'diameter': trafficLightDiameter,
          'spacing': trafficLightsSpacing,
        });
      case WindowChrome.frameless:
        window
          ..titleBarStyle = TitleBarStyle.hidden
          ..isWindowControlButtonsVisible = false;
      case WindowChrome.system:
        break;
    }
    window
      ..title = title
      ..setSize(size.toNative(), false)
      ..minimumSize = minimum.toNative()
      ..center()
      ..show();
    if (alwaysOnTop) window.isAlwaysOnTop = true;
    await _waitForSize(size);
  }

  static Future<void> _waitForSize(Size size) async {
    final dispatcher = PlatformDispatcher.instance;
    bool reached() {
      final view = dispatcher.views.first;
      final logical = view.physicalSize / view.devicePixelRatio;
      return (logical.width - size.width).abs() < 1 &&
          (logical.height - size.height).abs() < 1;
    }

    if (reached()) return;
    final done = Completer<void>();
    final previous = dispatcher.onMetricsChanged;
    dispatcher.onMetricsChanged = () {
      previous?.call();
      if (reached() && !done.isCompleted) done.complete();
    };
    try {
      await done.future.timeout(sizeTimeout, onTimeout: () {});
    } finally {
      dispatcher.onMetricsChanged = previous;
    }
  }
}
