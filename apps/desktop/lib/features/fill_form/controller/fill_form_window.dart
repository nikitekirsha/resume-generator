import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:window_manager/window_manager.dart';

/// What the Fill a form screen asks of its native window.
abstract interface class FillFormWindow {
  /// Keeps the window above the other applications' windows, or stops doing so.
  Future<void> setAlwaysOnTop(bool value);

  /// Shows the window above the others and gives it the keyboard.
  Future<void> bringToFront();
}

/// The window of this process, through `window_manager`.
final class SystemFillFormWindow implements FillFormWindow {
  /// The current window.
  const SystemFillFormWindow();

  @override
  Future<void> setAlwaysOnTop(bool value) async {
    WindowManager.instance.getCurrent()?.isAlwaysOnTop = value;
  }

  @override
  Future<void> bringToFront() async {
    WindowManager.instance.getCurrent()
      ?..show()
      ..focus();
  }
}

/// The native window of the Fill a form process; tests replace it.
final fillFormWindowProvider = Provider<FillFormWindow>(
  (ref) => const SystemFillFormWindow(),
);
