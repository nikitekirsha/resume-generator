// The framework offers no other way to deliver a key that its simulator has no platform key code
// for, so this helper uses the key data entry point that is deprecated for applications.
// ignore_for_file: deprecated_member_use

import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// The Cyrillic letters the Russian layout prints on the keys that carry K, Z and "," on a US
/// keyboard.
const LogicalKeyboardKey russianEl = LogicalKeyboardKey(0x043B);
const LogicalKeyboardKey russianYa = LogicalKeyboardKey(0x044F);
const LogicalKeyboardKey russianBe = LogicalKeyboardKey(0x0431);

/// Presses and releases the key at [physicalKey] while a layout of another script reports
/// [logicalKey] for it, with ⌘ held.
///
/// The test framework can only simulate keys it knows a platform key code for, which excludes
/// Cyrillic letters, so the event goes to the key data entry point directly (marked synthesized,
/// which the framework dispatches at once instead of waiting for a raw key message).
Future<void> pressCommandOnLayout(
  WidgetTester tester,
  LogicalKeyboardKey logicalKey,
  PhysicalKeyboardKey physicalKey, {
  bool shift = false,
}) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
  if (shift) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  void send(ui.KeyEventType type) {
    ServicesBinding.instance.keyEventManager.handleKeyData(
      ui.KeyData(
        timeStamp: Duration.zero,
        type: type,
        physical: physicalKey.usbHidUsage,
        logical: logicalKey.keyId,
        character: type == ui.KeyEventType.down ? logicalKey.keyLabel : null,
        synthesized: true,
      ),
    );
  }

  send(ui.KeyEventType.down);
  send(ui.KeyEventType.up);
  if (shift) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
  await tester.pump();
}
