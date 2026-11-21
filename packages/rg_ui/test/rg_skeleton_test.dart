import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  testWidgets('a bar has the given size and the surface color', (tester) async {
    await pumpComponent(tester, const RgSkeleton(width: 130, height: 14));
    final container = tester.widget<Container>(find.byType(Container));
    expect(tester.getSize(find.byType(RgSkeleton)), const Size(130, 14));
    expect((container.decoration! as BoxDecoration).color, RgColors.bgSurface);
  });

  testWidgets('a raised bar uses the raised color', (tester) async {
    await pumpComponent(
      tester,
      const RgSkeleton(width: 90, height: 10, tone: RgSkeletonTone.raised),
    );
    final container = tester.widget<Container>(find.byType(Container));
    expect((container.decoration! as BoxDecoration).color, RgColors.bgRaised);
  });

  testWidgets('the outline placeholder is a heading bar and four row bars', (
    tester,
  ) async {
    await pumpComponent(tester, const RgSkeleton.outline());
    final bars = find.descendant(
      of: find.byType(RgSkeleton),
      matching: find.byType(Container),
    );
    expect(bars, findsNWidgets(5));
    expect(tester.getSize(bars.at(0)), const Size(90, 10));
    expect(tester.getSize(bars.at(1)), const Size(130, 14));
    expect(tester.getSize(bars.at(4)), const Size(100, 14));
    expect(
      tester.getSize(find.byType(RgSkeleton)).height,
      10 + 4 * 14 + 4 * 10,
    );
  });

  testWidgets('the page placeholder shows the message under an icon', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 528,
        height: 402,
        child: RgSkeleton.page(message: 'Opening “Data engineer”…'),
      ),
    );
    expect(find.text('Opening “Data engineer”…'), findsOneWidget);
    expect(find.byType(RgIcon), findsOneWidget);
    expect(tester.getSize(find.byType(RgSkeleton)), const Size(528, 402));
  });

  testWidgets('semantics announce only the page message', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      const SizedBox(
        width: 200,
        height: 100,
        child: RgSkeleton.page(message: 'Opening'),
      ),
    );
    expect(find.bySemanticsLabel('Opening'), findsOneWidget);
    handle.dispose();
  });

  testWidgets('skeleton variants match the design', (tester) async {
    await expectGolden(
      tester,
      const Padding(
        padding: EdgeInsets.all(28),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            RgSkeleton.outline(),
            SizedBox(
              width: 360,
              height: 200,
              child: RgSkeleton.page(message: 'Opening “Data engineer”…'),
            ),
          ],
        ),
      ),
      size: const Size(600, 256),
      name: 'skeleton',
    );
  });
}
