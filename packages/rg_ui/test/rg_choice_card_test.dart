import 'dart:ui' show Tristate;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  testWidgets('a choice shows its title, hint and key', (tester) async {
    await pumpComponent(
      tester,
      SizedBox(
        width: 437,
        child: RgChoiceCard(
          icon: RgIcons.upload,
          title: 'Import a resume',
          hint: 'PDF, DOCX, plain text, or LinkedIn data ZIP',
          keyLabel: '1',
          onPressed: () {},
        ),
      ),
    );
    expect(find.text('Import a resume'), findsOneWidget);
    expect(
      find.text('PDF, DOCX, plain text, or LinkedIn data ZIP'),
      findsOneWidget,
    );
    expect(find.text('1'), findsOneWidget);
  });

  testWidgets('pressing a choice calls back', (tester) async {
    var pressed = 0;
    await pumpComponent(
      tester,
      SizedBox(
        width: 437,
        child: RgChoiceCard(
          icon: RgIcons.plus,
          title: 'Start with a blank page',
          hint: 'Type your name and build from there',
          onPressed: () => pressed++,
        ),
      ),
    );
    await tester.tap(find.text('Start with a blank page'));
    expect(pressed, 1);
  });

  testWidgets('the chosen card is marked selected for assistive tools', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      SizedBox(
        width: 437,
        child: RgChoiceCard(
          icon: RgIcons.upload,
          title: 'Import a resume',
          hint: 'Hint',
          selected: true,
          onPressed: () {},
        ),
      ),
    );
    final semantics = tester.getSemantics(find.byType(RgChoiceCard));
    expect(semantics.flagsCollection.isSelected, Tristate.isTrue);
  });
}
