import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('a click reports the opposite value', (tester) async {
    final values = <bool>[];
    await pumpComponent(
      tester,
      RgCheckbox(value: false, onChanged: values.add),
    );
    await tester.tap(find.byType(RgCheckbox));
    await pumpComponent(tester, RgCheckbox(value: true, onChanged: values.add));
    await tester.tap(find.byType(RgCheckbox));
    expect(values, [true, false]);
  });

  testWidgets('Return and Space toggle the focused checkbox', (tester) async {
    final values = <bool>[];
    await pumpComponent(
      tester,
      RgCheckbox(value: false, onChanged: values.add),
    );
    await focusControl(tester, find.byType(RgCheckbox));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(values, [true, true]);
  });

  testWidgets('a disabled checkbox ignores clicks', (tester) async {
    await pumpComponent(
      tester,
      const RgCheckbox(value: false, onChanged: null),
    );
    await tester.tap(find.byType(RgCheckbox));
    expect(tester.takeException(), isNull);
    expect(find.byType(RgIcon), findsNothing);
  });

  testWidgets('a checked checkbox shows the check mark', (tester) async {
    await pumpComponent(tester, RgCheckbox(value: true, onChanged: (_) {}));
    expect(find.byType(RgIcon), findsOneWidget);
    expect(tester.getSize(find.byType(RgCheckbox)), const Size(16, 16));
  });

  testWidgets('semantics expose the checked state', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, RgCheckbox(value: true, onChanged: (_) {}));
    expect(
      tester.getSemantics(find.byType(RgCheckbox)),
      matchesSemantics(
        hasCheckedState: true,
        isChecked: true,
        isEnabled: true,
        hasEnabledState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });
}
