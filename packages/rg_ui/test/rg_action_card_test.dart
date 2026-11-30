import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('an action card shows its title and hint and is 89 high', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      SizedBox(
        width: 220,
        child: RgActionCard(
          icon: RgIcons.upload,
          title: 'Import a file',
          hint: 'PDF, DOCX or plain text',
          onPressed: () {},
        ),
      ),
    );
    expect(find.text('Import a file'), findsOneWidget);
    expect(find.text('PDF, DOCX or plain text'), findsOneWidget);
    expect(tester.getSize(find.byType(RgActionCard)).height, 89);
  });

  testWidgets('an action card is pressed with a click and with Return', (
    tester,
  ) async {
    var pressed = 0;
    await pumpComponent(
      tester,
      SizedBox(
        width: 220,
        child: RgActionCard(
          icon: RgIcons.plus,
          title: 'Blank resume',
          hint: 'Start from an empty page',
          onPressed: () => pressed++,
        ),
      ),
    );
    await tester.tap(find.byType(RgActionCard));
    expect(pressed, 1);
    await focusControl(tester, find.byType(RgActionCard));
    await pressKey(tester, LogicalKeyboardKey.enter);
    expect(pressed, 2);
  });
}
