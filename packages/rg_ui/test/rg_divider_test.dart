import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  testWidgets('the divider is a 1 px line as wide as its parent', (
    tester,
  ) async {
    await pumpComponent(tester, const SizedBox(width: 220, child: RgDivider()));
    expect(tester.getSize(find.byType(RgDivider)), const Size(220, 1));
  });

  testWidgets('the divider is drawn in border/subtle', (tester) async {
    await pumpComponent(tester, const SizedBox(width: 220, child: RgDivider()));
    final box = tester.widget<ColoredBox>(
      find.descendant(
        of: find.byType(RgDivider),
        matching: find.byType(ColoredBox),
      ),
    );
    expect(box.color, RgColors.borderSubtle);
  });

  testWidgets('the divider is not exposed to assistive technology', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, const SizedBox(width: 220, child: RgDivider()));
    expect(tester.getSemantics(find.byType(RgDivider)).label, isEmpty);
    handle.dispose();
  });

  testWidgets('divider matches the design', (tester) async {
    await expectGolden(
      tester,
      const Padding(
        padding: EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: SizedBox(width: 220, child: RgDivider()),
        ),
      ),
      size: const Size(260, 42),
      name: 'divider',
    );
  });
}
