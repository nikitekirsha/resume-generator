import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// The modifier of the application's shortcuts: ⌘ on macOS, Ctrl on Windows and Linux.
LogicalKeyboardKey get primaryModifier => Platform.isMacOS
    ? LogicalKeyboardKey.metaLeft
    : LogicalKeyboardKey.controlLeft;

/// The key that moves the caret to the end of the field with [primaryModifier]: ↓ on macOS,
/// End on Windows and Linux.
LogicalKeyboardKey get endOfFieldKey =>
    Platform.isMacOS ? LogicalKeyboardKey.arrowDown : LogicalKeyboardKey.end;

/// Presses [key] while [primaryModifier] is held.
Future<void> sendPrimaryShortcut(
  WidgetTester tester,
  LogicalKeyboardKey key,
) async {
  await tester.sendKeyDownEvent(primaryModifier);
  await tester.sendKeyEvent(key);
  await tester.sendKeyUpEvent(primaryModifier);
}
