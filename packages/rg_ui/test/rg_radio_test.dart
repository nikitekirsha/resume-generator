import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  Widget group(
    String? value,
    ValueChanged<String>? onChanged, {
    bool cards = false,
  }) {
    Widget item(String v, String title, {bool enabled = true}) => cards
        ? RgRadioCard<String>(
            value: v,
            title: title,
            hint: 'About $title',
            enabled: enabled,
          )
        : RgRadio<String>(
            value: v,
            title: title,
            hint: 'About $title',
            enabled: enabled,
          );
    return SizedBox(
      width: 300,
      child: RgRadioGroup<String>(
        value: value,
        onChanged: onChanged,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 8,
          children: [
            item('senior', 'Senior'),
            item('all', 'Everything'),
            item('skip', 'Skipped', enabled: false),
            item('blank', 'Blank'),
          ],
        ),
      ),
    );
  }

  for (final cards in [false, true]) {
    final kind = cards ? 'radio card' : 'radio';

    testWidgets('a click on a $kind reports its value', (tester) async {
      final picked = <String>[];
      await pumpComponent(tester, group('senior', picked.add, cards: cards));
      await tester.tap(find.text('Everything'));
      expect(picked, ['all']);
    });

    testWidgets('a disabled $kind ignores clicks', (tester) async {
      final picked = <String>[];
      await pumpComponent(tester, group('senior', picked.add, cards: cards));
      await tester.tap(find.text('Skipped'));
      expect(picked, isEmpty);
    });

    testWidgets('Arrow Down selects the next enabled $kind', (tester) async {
      final picked = <String>[];
      await pumpComponent(tester, group('all', picked.add, cards: cards));
      await focusPressableOf(tester, find.text('Everything'));
      await pressKey(tester, LogicalKeyboardKey.arrowDown);
      expect(picked, ['blank']);
    });

    testWidgets('Arrow Up wraps from the first $kind to the last', (
      tester,
    ) async {
      final picked = <String>[];
      await pumpComponent(tester, group('senior', picked.add, cards: cards));
      await focusPressableOf(tester, find.text('Senior'));
      await pressKey(tester, LogicalKeyboardKey.arrowUp);
      expect(picked, ['blank']);
    });

    testWidgets('semantics expose the checked $kind', (tester) async {
      final handle = tester.ensureSemantics();
      await pumpComponent(tester, group('all', (_) {}, cards: cards));
      expect(
        tester.getSemantics(find.text('Everything')),
        matchesSemantics(
          label: 'Everything\nAbout Everything',
          hasCheckedState: true,
          isChecked: true,
          isEnabled: true,
          hasEnabledState: true,
          isFocusable: true,
          hasTapAction: true,
          hasFocusAction: true,
        ),
      );
      expect(
        tester.getSemantics(find.text('Senior')),
        matchesSemantics(
          label: 'Senior\nAbout Senior',
          hasCheckedState: true,
          isChecked: false,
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

  testWidgets('a group without onChanged disables every radio', (tester) async {
    await pumpComponent(tester, group('senior', null));
    await tester.tap(find.text('Everything'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('a radio card is 54 px high, 55 px when selected', (
    tester,
  ) async {
    await pumpComponent(tester, group('senior', (_) {}, cards: true));
    final cards = find.byType(RgRadioCard<String>);
    expect(tester.getSize(cards.at(0)).height, 55);
    expect(tester.getSize(cards.at(1)).height, 54);
  });

  testWidgets('radio variants match the design', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            group('all', (_) {}),
            group('senior', (_) {}, cards: true),
            group('senior', null),
          ],
        ),
      ),
      size: const Size(1000, 300),
      name: 'radio',
    );
  });
}
