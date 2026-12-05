import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('a card shows its title and its rows', (tester) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 726,
        child: RgSettingsCard(
          title: 'Editing',
          children: [
            RgSettingsRow(title: 'Suggest values while typing'),
            RgSettingsRow(title: 'Check spelling'),
          ],
        ),
      ),
    );
    expect(find.text('Editing'), findsOneWidget);
    expect(find.text('Suggest values while typing'), findsOneWidget);
    expect(find.text('Check spelling'), findsOneWidget);
  });

  testWidgets('a row with a hint is 54 high and one without is 37', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 726,
        child: Column(
          children: [
            RgSettingsRow(
              title: 'Phone region',
              hint: 'Used to read numbers typed without a country code.',
            ),
            RgSettingsRow(title: 'Check spelling'),
          ],
        ),
      ),
    );
    final rows = find.byType(RgSettingsRow);
    expect(tester.getSize(rows.at(0)).height, closeTo(54, 1.5));
    expect(tester.getSize(rows.at(1)).height, closeTo(37, 1.5));
  });

  testWidgets('the control sits at the far end of its row', (tester) async {
    await pumpComponent(
      tester,
      SizedBox(
        width: 726,
        child: RgSettingsRow(
          title: 'Theme',
          trailing: RgSwitch(value: true, onChanged: (_) {}),
        ),
      ),
    );
    final row = tester.getTopRight(find.byType(RgSettingsRow)).dx;
    final control = tester.getTopRight(find.byType(RgSwitch)).dx;
    expect(control, row - RgSpacing.x4);
  });

  testWidgets('a box pads its content by 16 px', (tester) async {
    await pumpComponent(
      tester,
      const SizedBox(
        width: 300,
        child: RgSettingsBox(child: SizedBox(height: 10)),
      ),
    );
    expect(tester.getSize(find.byType(RgSettingsBox)).height, 10 + 32);
  });

  testWidgets('an action row places its buttons from the left, 8 px apart', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      SizedBox(
        width: 726,
        child: RgSettingsActionRow(
          children: [
            RgButton(label: 'Back up now', onPressed: () {}),
            RgButton(label: 'Restore from backup...', onPressed: () {}),
          ],
        ),
      ),
    );
    final first = tester.getRect(find.byType(RgButton).at(0));
    final second = tester.getRect(find.byType(RgButton).at(1));
    expect(
      first.left,
      tester.getTopLeft(find.byType(RgSettingsActionRow)).dx + 16,
    );
    expect(second.left, first.right + 8);
  });
}
