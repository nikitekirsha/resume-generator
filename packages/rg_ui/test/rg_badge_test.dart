import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  testWidgets('a badge is 18 high and as wide as its label plus padding', (
    tester,
  ) async {
    await pumpComponent(tester, const RgBadge(label: 'Badge'));
    final size = tester.getSize(find.byType(RgBadge));
    final label = tester.getSize(find.text('Badge'));
    expect(size.height, 18);
    expect(size.width, label.width + 12);
  });

  testWidgets('a badge shows its label', (tester) async {
    await pumpComponent(
      tester,
      const RgBadge(label: 'Ready', kind: RgBadgeKind.success),
    );
    expect(find.text('Ready'), findsOneWidget);
  });

  testWidgets('badge kinds match the design set', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 34,
          children: [
            for (final kind in RgBadgeKind.values)
              RgBadge(label: 'Badge', kind: kind),
          ],
        ),
      ),
      size: const Size(406, 58),
      name: 'badge',
    );
  });
}
