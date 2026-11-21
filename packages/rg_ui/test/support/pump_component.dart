import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

/// Pumps [child] centered in a left-to-right tree.
Future<void> pumpComponent(WidgetTester tester, Widget child) {
  return tester.pumpWidget(
    Directionality(
      textDirection: TextDirection.ltr,
      child: Center(child: child),
    ),
  );
}

/// Moves a mouse pointer over [finder] and settles.
Future<void> hover(WidgetTester tester, Finder finder) async {
  final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
  await mouse.addPointer(location: Offset.zero);
  addTearDown(mouse.removePointer);
  await mouse.moveTo(tester.getCenter(finder));
  await tester.pump();
}

/// Gives keyboard focus to the pressable control under [finder].
Future<void> focusControl(WidgetTester tester, Finder finder) async {
  final inner = find.descendant(of: finder, matching: find.byType(MouseRegion));
  Focus.of(tester.element(inner.last)).requestFocus();
  await tester.pump();
}

/// Presses and releases [key].
Future<void> pressKey(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyEvent(key);
  await tester.pump();
}

/// Gives keyboard focus to the pressable that contains [inside], for example
/// the text of a segment or a radio.
Future<void> focusPressableOf(WidgetTester tester, Finder inside) async {
  final pressable = find
      .ancestor(of: inside, matching: find.byType(RgPressable))
      .first;
  await focusControl(tester, pressable);
}
