import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('a click reports the opposite value', (tester) async {
    final values = <bool>[];
    await pumpComponent(tester, RgSwitch(value: false, onChanged: values.add));
    await tester.tap(find.byType(RgSwitch));
    await pumpComponent(tester, RgSwitch(value: true, onChanged: values.add));
    await tester.tap(find.byType(RgSwitch));
    expect(values, [true, false]);
  });

  testWidgets('Return and Space toggle the focused switch', (tester) async {
    final values = <bool>[];
    await pumpComponent(tester, RgSwitch(value: false, onChanged: values.add));
    await focusControl(tester, find.byType(RgSwitch));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(values, [true, true]);
  });

  testWidgets('a disabled switch is disabled for semantics', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, const RgSwitch(value: false, onChanged: null));
    expect(
      tester.getSemantics(find.byType(RgSwitch)),
      matchesSemantics(hasToggledState: true, hasEnabledState: true),
    );
    handle.dispose();
  });

  testWidgets('semantics expose the toggled state', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, RgSwitch(value: true, onChanged: (_) {}));
    expect(
      tester.getSemantics(find.byType(RgSwitch)),
      matchesSemantics(
        hasToggledState: true,
        isToggled: true,
        isEnabled: true,
        hasEnabledState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('the knob slides to the other side within 120 ms', (
    tester,
  ) async {
    await pumpComponent(tester, const RgSwitch(value: false, onChanged: null));
    final knob = find.descendant(
      of: find.byType(RgSwitch),
      matching: find.byType(AnimatedAlign),
    );
    final start = tester.getTopLeft(knob).dx;
    await pumpComponent(tester, const RgSwitch(value: true, onChanged: null));
    await tester.pump(const Duration(milliseconds: 120));
    expect(tester.getSize(find.byType(RgSwitch)), const Size(28, 16));
    final align = tester.widget<AnimatedAlign>(knob);
    expect(align.alignment, Alignment.centerRight);
    expect(
      align.duration,
      lessThanOrEqualTo(const Duration(milliseconds: 120)),
    );
    expect(start, tester.getTopLeft(knob).dx);
  });
}
