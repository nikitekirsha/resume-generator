import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('a click calls onPressed', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgLanguageChip(code: 'EN', onPressed: () => count++),
    );
    await tester.tap(find.byType(RgLanguageChip));
    expect(count, 1);
  });

  testWidgets('Return and Space activate the focused chip', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgLanguageChip(code: 'EN', onPressed: () => count++),
    );
    await focusControl(tester, find.byType(RgLanguageChip));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(count, 2);
  });

  testWidgets('a disabled chip ignores clicks', (tester) async {
    await pumpComponent(
      tester,
      const RgLanguageChip(code: 'EN', onPressed: null),
    );
    await tester.tap(find.byType(RgLanguageChip));
    expect(tester.takeException(), isNull);
  });

  testWidgets('the chip is 24 high and 46 wide for a two letter code', (
    tester,
  ) async {
    await pumpComponent(tester, RgLanguageChip(code: 'EN', onPressed: () {}));
    final size = tester.getSize(find.byType(RgLanguageChip));
    expect(size.height, 24);
    expect(size.width, closeTo(46, 1));
  });

  testWidgets('the code is the semantic label of the chip', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, RgLanguageChip(code: 'DE', onPressed: () {}));
    expect(
      tester.getSemantics(find.byType(RgLanguageChip)),
      matchesSemantics(
        label: 'DE',
        isButton: true,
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
