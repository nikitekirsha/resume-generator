import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/key_events.dart';

void main() {
  // The Cyrillic "л", which the Russian layout prints on the key that carries K on a US keyboard.
  const cyrillicEl = LogicalKeyboardKey(0x043B);
  const cyrillicYa = LogicalKeyboardKey(0x044F);

  late int count;

  Future<void> pumpShortcut(
    WidgetTester tester,
    RgKeyActivator activator,
  ) async {
    count = 0;
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: CallbackShortcuts(
          bindings: {activator: () => count++},
          child: const Focus(autofocus: true, child: SizedBox.shrink()),
        ),
      ),
    );
    await tester.pump();
  }

  testWidgets('A shortcut matches the key by the letter printed on it', (
    tester,
  ) async {
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.keyK, meta: true),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await sendLayoutKey(
      tester,
      LogicalKeyboardKey.keyK,
      PhysicalKeyboardKey.keyK,
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    expect(count, 1);
  });

  testWidgets('A shortcut matches by position on a layout that is not Latin', (
    tester,
  ) async {
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.keyK, meta: true),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await sendLayoutKey(tester, cyrillicEl, PhysicalKeyboardKey.keyK);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    expect(count, 1);
  });

  testWidgets('Punctuation shortcuts match by position on a Cyrillic layout', (
    tester,
  ) async {
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.comma, control: true),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await sendLayoutKey(
      tester,
      const LogicalKeyboardKey(0x0431),
      PhysicalKeyboardKey.comma,
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    expect(count, 1);
  });

  testWidgets('A Latin layout keeps the letter printed, not the position', (
    tester,
  ) async {
    // On a German keyboard Z and Y trade places: the key at the US Y position prints Z.
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.keyZ, meta: true),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await sendLayoutKey(
      tester,
      LogicalKeyboardKey.keyZ,
      PhysicalKeyboardKey.keyY,
    );
    await sendLayoutKey(
      tester,
      LogicalKeyboardKey.keyY,
      PhysicalKeyboardKey.keyZ,
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    expect(count, 1);
  });

  testWidgets('Another key of a Cyrillic layout does not match', (
    tester,
  ) async {
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.keyK, meta: true),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await sendLayoutKey(tester, cyrillicYa, PhysicalKeyboardKey.keyZ);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    expect(count, 0);
  });

  testWidgets('The modifiers must match exactly', (tester) async {
    await pumpShortcut(
      tester,
      const RgKeyActivator(LogicalKeyboardKey.keyK, meta: true),
    );
    await sendLayoutKey(tester, cyrillicEl, PhysicalKeyboardKey.keyK);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await sendLayoutKey(tester, cyrillicEl, PhysicalKeyboardKey.keyK);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    expect(count, 0);
  });

  test('keyOf names the US key at the position of a non-Latin key', () {
    const event = KeyDownEvent(
      physicalKey: PhysicalKeyboardKey.keyK,
      logicalKey: cyrillicEl,
      timeStamp: Duration.zero,
    );
    expect(RgKeyActivator.keyOf(event), LogicalKeyboardKey.keyK);
  });

  test('keyOf leaves keys that are not characters alone', () {
    const event = KeyDownEvent(
      physicalKey: PhysicalKeyboardKey.enter,
      logicalKey: LogicalKeyboardKey.enter,
      timeStamp: Duration.zero,
    );
    expect(RgKeyActivator.keyOf(event), LogicalKeyboardKey.enter);
  });
}
