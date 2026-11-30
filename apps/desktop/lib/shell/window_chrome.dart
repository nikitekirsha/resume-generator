/// Who draws the window's title bar.
enum WindowChrome {
  /// The system does, and the application has none of its own (tests, platforms not set up).
  system,

  /// macOS: the title bar is hidden, the native traffic lights stay and the application's bar
  /// starts to their right.
  macos,

  /// Windows and Linux: the window has no frame; the application draws the bar and the caption
  /// buttons.
  frameless,
}
