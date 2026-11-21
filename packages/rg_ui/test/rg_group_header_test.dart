import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  testWidgets('the label is set in uppercase, tertiary, 10.5 px semibold', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const SizedBox(width: 215, child: RgGroupHeader(label: 'Outline')),
    );
    final text = tester.widget<Text>(find.text('OUTLINE'));
    expect(text.style!.color, RgColors.textTertiary);
    expect(text.style!.fontSize, 10.5);
    expect(text.style!.fontWeight, FontWeight.w600);
    expect(text.style!.letterSpacing, 0.9);
  });

  testWidgets('the trailing text sits at the far end', (tester) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 255,
        child: RgGroupHeader(
          label: 'Included in “Senior”',
          trailing: '26 of 29',
          padding: RgGroupHeader.inspectorPadding,
        ),
      ),
    );
    expect(find.text('INCLUDED IN “SENIOR”'), findsOneWidget);
    final right = tester.getTopRight(find.text('26 of 29')).dx;
    expect(right, tester.getTopRight(find.byType(RgGroupHeader)).dx);
  });

  testWidgets('the panel padding is 8 px at the sides and 4 px below', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const SizedBox(width: 215, child: RgGroupHeader(label: 'Outline')),
    );
    expect(tester.getSize(find.byType(RgGroupHeader)).height, 13 + 4);
    expect(
      tester.getTopLeft(find.text('OUTLINE')).dx -
          tester.getTopLeft(find.byType(RgGroupHeader)).dx,
      8,
    );
  });

  testWidgets('the header is announced as a header', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      const SizedBox(width: 215, child: RgGroupHeader(label: 'Outline')),
    );
    expect(
      tester.getSemantics(find.byType(RgGroupHeader)),
      matchesSemantics(label: 'OUTLINE', isHeader: true),
    );
    handle.dispose();
  });

  testWidgets('group header variants match the design', (tester) async {
    await expectGolden(
      tester,
      const Padding(
        padding: EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            SizedBox(width: 215, child: RgGroupHeader(label: 'Outline')),
            SizedBox(
              width: 255,
              child: RgGroupHeader(
                label: 'Included in “Senior”',
                trailing: '26 of 29',
                padding: RgGroupHeader.inspectorPadding,
              ),
            ),
          ],
        ),
      ),
      size: const Size(295, 96),
      name: 'group_header',
    );
  });
}
