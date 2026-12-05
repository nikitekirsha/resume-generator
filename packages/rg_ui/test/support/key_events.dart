// The framework offers no other way to deliver a key that its simulator has no platform key code
// for, so this helper uses the key data entry point that is deprecated for applications.
// ignore_for_file: deprecated_member_use

import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// Presses and releases the key that [physicalKey] names on a US keyboard while a layout of another
/// script reports [logicalKey] for it, as the Russian layout does for the key right of J.
///
/// The test framework can only simulate keys it knows a platform key code for, which excludes
/// Cyrillic letters, so the event goes to the key data entry point directly (marked synthesized,
/// which the framework dispatches at once instead of waiting for a raw key message).
Future<void> sendLayoutKey(
  WidgetTester tester,
  LogicalKeyboardKey logicalKey,
  PhysicalKeyboardKey physicalKey,
) async {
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
  await tester.pump();
}
