import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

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
}
