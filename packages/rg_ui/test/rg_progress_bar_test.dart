import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  Widget bar(double value, {RgProgressTone tone = RgProgressTone.accent}) =>
      SizedBox(
        width: 320,
        child: RgProgressBar(value: value, tone: tone),
      );

  Finder fill() => find.descendant(
    of: find.byType(RgProgressBar),
    matching: find.byType(FractionallySizedBox),
  );

  testWidgets('the bar is 4 px high and fills the given width', (tester) async {
    await pumpComponent(tester, bar(0.5));
    expect(tester.getSize(find.byType(RgProgressBar)), const Size(320, 4));
  });

  testWidgets('the filled part is the value as a fraction of the width', (
    tester,
  ) async {
    await pumpComponent(tester, bar(0.25));
    expect(tester.getSize(fill()).width, 80);
  });

  testWidgets('a value outside 0 to 1 is clamped', (tester) async {
    await pumpComponent(tester, bar(1.7));
    expect(tester.getSize(fill()).width, 320);
    await pumpComponent(tester, bar(-0.3));
    expect(tester.getSize(fill()).width, 0);
  });

  testWidgets('the tone chooses the accent or the success color', (
    tester,
  ) async {
    Color fillColor() =>
        ((tester.widget<FractionallySizedBox>(fill()).child! as DecoratedBox)
                    .decoration
                as BoxDecoration)
            .color!;
    await pumpComponent(tester, bar(0.5));
    expect(fillColor(), RgColors.accentDefault);
    await pumpComponent(tester, bar(0.5, tone: RgProgressTone.success));
    expect(fillColor(), RgColors.statusSuccess);
  });

  testWidgets('semantics expose the percentage', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      const SizedBox(
        width: 320,
        child: RgProgressBar(value: 0.59, semanticLabel: 'Keyword match'),
      ),
    );
    final node = tester.getSemantics(find.byType(RgProgressBar));
    expect(node.value, '59%');
    expect(node.label, 'Keyword match');
    handle.dispose();
  });

  testWidgets('progress bar variants match the design', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 16,
          children: [
            bar(0),
            bar(190 / 320),
            bar(190 / 320, tone: RgProgressTone.success),
            bar(1),
          ],
        ),
      ),
      size: const Size(360, 120),
      name: 'progress_bar',
    );
  });
}
