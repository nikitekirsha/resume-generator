import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

void main() {
  late List<RgInteraction> states;

  Widget pressable({VoidCallback? onPressed, FocusNode? focusNode}) {
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Center(
        child: RgPressable(
          onPressed: onPressed,
          focusNode: focusNode,
          semanticLabel: 'Export',
          builder: (context, interaction) {
            states.add(interaction);
            return const SizedBox(width: 80, height: 28);
          },
        ),
      ),
    );
  }

  setUp(() => states = []);

  testWidgets('a click calls onPressed', (tester) async {
    var count = 0;
    await tester.pumpWidget(pressable(onPressed: () => count++));
    await tester.tap(find.byType(RgPressable));
    expect(count, 1);
  });

  testWidgets('pressing reports the pressed state until release', (
    tester,
  ) async {
    await tester.pumpWidget(pressable(onPressed: () {}));
    final gesture = await tester.startGesture(
      tester.getCenter(find.byType(RgPressable)),
    );
    await tester.pump();
    expect(states.last.pressed, isTrue);
    await gesture.up();
    await tester.pump();
    expect(states.last.pressed, isFalse);
  });

  testWidgets('hovering reports the hovered state', (tester) async {
    await tester.pumpWidget(pressable(onPressed: () {}));
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(RgPressable)));
    await tester.pump();
    expect(states.last.hovered, isTrue);
    await mouse.moveTo(Offset.zero);
    await tester.pump();
    expect(states.last.hovered, isFalse);
  });

  for (final key in [LogicalKeyboardKey.enter, LogicalKeyboardKey.space]) {
    testWidgets('${key.keyLabel} activates the focused control', (
      tester,
    ) async {
      var count = 0;
      final focusNode = FocusNode();
      addTearDown(focusNode.dispose);
      await tester.pumpWidget(
        pressable(onPressed: () => count++, focusNode: focusNode),
      );
      focusNode.requestFocus();
      await tester.pump();
      await tester.sendKeyEvent(key);
      expect(count, 1);
    });
  }

  testWidgets('keyboard focus is shown, pointer focus is not', (tester) async {
    final focusNode = FocusNode();
    addTearDown(focusNode.dispose);
    await tester.pumpWidget(pressable(onPressed: () {}, focusNode: focusNode));

    FocusManager.instance.highlightStrategy =
        FocusHighlightStrategy.alwaysTraditional;
    focusNode.requestFocus();
    await tester.pumpAndSettle();
    expect(states.last.focusVisible, isTrue);

    FocusManager.instance.highlightStrategy =
        FocusHighlightStrategy.alwaysTouch;
    await tester.pump();
    expect(states.last.focusVisible, isFalse);
    FocusManager.instance.highlightStrategy = FocusHighlightStrategy.automatic;
  });

  testWidgets('without onPressed the control is disabled and inert', (
    tester,
  ) async {
    await tester.pumpWidget(pressable());
    await tester.tap(find.byType(RgPressable), warnIfMissed: false);
    await tester.pump();
    expect(states.last.enabled, isFalse);
    expect(states.last.pressed, isFalse);
    expect(
      tester.getSemantics(find.byType(RgPressable)),
      isSemantics(
        label: 'Export',
        isButton: true,
        hasEnabledState: true,
        isEnabled: false,
      ),
    );
  });

  testWidgets('an enabled control is announced as an enabled button', (
    tester,
  ) async {
    await tester.pumpWidget(pressable(onPressed: () {}));
    expect(
      tester.getSemantics(find.byType(RgPressable)),
      isSemantics(
        label: 'Export',
        isButton: true,
        hasEnabledState: true,
        isEnabled: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
  });
}
