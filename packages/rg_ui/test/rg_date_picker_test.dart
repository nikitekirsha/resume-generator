import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  Widget picker(RgDateValue? value, ValueChanged<RgDateValue?> onChanged) =>
      RgDatePicker(value: value, onChanged: onChanged, initialYear: 2021);

  /// Hosts the picker in state, like a popover would.
  Widget stateful(List<RgDateValue?> log, {RgDateValue? initial}) {
    return _Host(initial: initial, log: log);
  }

  testWidgets('the year of the value is shown', (tester) async {
    await pumpComponent(
      tester,
      picker(const RgDateValue(year: 2019, month: 3), (_) {}),
    );
    expect(find.text('2019'), findsOneWidget);
  });

  testWidgets('the initial year is shown when there is no value', (
    tester,
  ) async {
    await pumpComponent(tester, picker(null, (_) {}));
    expect(find.text('2021'), findsOneWidget);
  });

  testWidgets('Next year and Previous year page the shown year', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, picker(null, (_) {}));
    await tester.tap(find.bySemanticsLabel('Next year'));
    await tester.pump();
    expect(find.text('2022'), findsOneWidget);
    await tester.tap(find.bySemanticsLabel('Previous year'));
    await tester.tap(find.bySemanticsLabel('Previous year'));
    await tester.pump();
    expect(find.text('2020'), findsOneWidget);
    handle.dispose();
  });

  testWidgets('paging the year alone does not report a change', (tester) async {
    final handle = tester.ensureSemantics();
    final log = <RgDateValue?>[];
    await pumpComponent(tester, picker(null, log.add));
    await tester.tap(find.bySemanticsLabel('Next year'));
    expect(log, isEmpty);
    handle.dispose();
  });

  testWidgets('a month reports the shown year and that month', (tester) async {
    final handle = tester.ensureSemantics();
    final log = <RgDateValue?>[];
    await pumpComponent(tester, picker(null, log.add));
    await tester.tap(find.bySemanticsLabel('Next year'));
    await tester.tap(find.text('Sep'));
    expect(log, [const RgDateValue(year: 2022, month: 9)]);
    handle.dispose();
  });

  testWidgets('the month of the value is selected and bold on accent', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      picker(const RgDateValue(year: 2021, month: 3), (_) {}),
    );
    final selected = tester.widget<Text>(find.text('Mar'));
    expect(selected.style!.color, RgColors.textOnAccent);
    expect(selected.style!.fontWeight, FontWeight.w600);
    final other = tester.widget<Text>(find.text('Apr'));
    expect(other.style!.color, RgColors.textSecondary);
  });

  testWidgets('no month is selected in another year than the value', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      picker(const RgDateValue(year: 2021, month: 3), (_) {}),
    );
    await tester.tap(find.bySemanticsLabel('Next year'));
    await tester.pump();
    expect(
      tester.widget<Text>(find.text('Mar')).style!.color,
      RgColors.textSecondary,
    );
    handle.dispose();
  });

  testWidgets('Year only reports the shown year without a month', (
    tester,
  ) async {
    final log = <RgDateValue?>[];
    await pumpComponent(tester, stateful(log));
    await tester.tap(find.text('Year only'));
    await tester.pump();
    expect(log, [const RgDateValue(year: 2021)]);
  });

  testWidgets(
    'with Year only ticked the months are off and paging reports the year',
    (tester) async {
      final handle = tester.ensureSemantics();
      final log = <RgDateValue?>[];
      await pumpComponent(
        tester,
        stateful(log, initial: const RgDateValue(year: 2021)),
      );
      await tester.tap(find.text('Jun'));
      expect(log, isEmpty);
      await tester.tap(find.bySemanticsLabel('Next year'));
      await tester.pump();
      expect(log, [const RgDateValue(year: 2022)]);
      handle.dispose();
    },
  );

  testWidgets('unticking Year only turns the months back on', (tester) async {
    final log = <RgDateValue?>[];
    await pumpComponent(
      tester,
      stateful(log, initial: const RgDateValue(year: 2021)),
    );
    await tester.tap(find.text('Year only'));
    await tester.pump();
    await tester.tap(find.text('Jun'));
    expect(log, [const RgDateValue(year: 2021, month: 6)]);
  });

  testWidgets(
    'Ongoing reports an ongoing date and pressing it again clears it',
    (tester) async {
      final log = <RgDateValue?>[];
      await pumpComponent(tester, stateful(log));
      await tester.tap(find.text('Ongoing'));
      await tester.pump();
      await tester.tap(find.text('Ongoing'));
      await tester.pump();
      expect(log, [const RgDateValue.ongoing(), null]);
    },
  );

  testWidgets('with an ongoing date no month is selected and months are off', (
    tester,
  ) async {
    final log = <RgDateValue?>[];
    await pumpComponent(tester, picker(const RgDateValue.ongoing(), log.add));
    await tester.tap(find.text('Mar'));
    expect(log, isEmpty);
  });

  testWidgets('arrow keys move focus over the month grid and Return picks', (
    tester,
  ) async {
    final log = <RgDateValue?>[];
    await pumpComponent(
      tester,
      picker(const RgDateValue(year: 2021, month: 3), log.add),
    );
    await focusPressableOf(tester, find.text('Mar'));
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    await pressKey(tester, LogicalKeyboardKey.arrowDown);
    await pressKey(tester, LogicalKeyboardKey.enter);
    expect(log, [const RgDateValue(year: 2021, month: 5)]);
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    await pressKey(tester, LogicalKeyboardKey.arrowUp);
    await pressKey(tester, LogicalKeyboardKey.enter);
    expect(log.last, const RgDateValue(year: 2021, month: 3));
  });

  testWidgets('arrow keys stop at the edges of the month grid', (tester) async {
    final log = <RgDateValue?>[];
    await pumpComponent(tester, picker(null, log.add));
    await focusPressableOf(tester, find.text('Jan'));
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    await pressKey(tester, LogicalKeyboardKey.arrowUp);
    await pressKey(tester, LogicalKeyboardKey.enter);
    expect(log, [const RgDateValue(year: 2021, month: 1)]);
  });

  testWidgets('semantics name each month with its year and mark the selected', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(
      tester,
      picker(const RgDateValue(year: 2021, month: 3), (_) {}),
    );
    expect(
      tester.getSemantics(find.bySemanticsLabel('March 2021')),
      matchesSemantics(
        label: 'March 2021',
        isButton: true,
        hasSelectedState: true,
        isSelected: true,
        isEnabled: true,
        hasEnabledState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('the content is 268 by 241, which is 270 by 243 in a popover', (
    tester,
  ) async {
    await pumpComponent(tester, picker(null, (_) {}));
    expect(tester.getSize(find.byType(RgDatePicker)), const Size(268, 241));
  });

  testWidgets('date picker states match the design', (tester) async {
    Widget surface(Widget child) => Container(
      decoration: BoxDecoration(
        color: RgColors.bgRaised,
        borderRadius: RgRadii.popover,
        border: Border.all(color: RgColors.borderDefault),
        boxShadow: RgShadows.popover,
      ),
      child: child,
    );
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            surface(picker(const RgDateValue(year: 2021, month: 3), (_) {})),
            surface(picker(const RgDateValue(year: 2021), (_) {})),
            surface(picker(const RgDateValue.ongoing(), (_) {})),
          ],
        ),
      ),
      size: const Size(940, 290),
      name: 'date_picker',
    );
  });
}

class _Host extends StatefulWidget {
  const _Host({required this.initial, required this.log});

  final RgDateValue? initial;
  final List<RgDateValue?> log;

  @override
  State<_Host> createState() => _HostState();
}

class _HostState extends State<_Host> {
  late RgDateValue? _value = widget.initial;

  @override
  Widget build(BuildContext context) {
    return RgDatePicker(
      value: _value,
      initialYear: 2021,
      onChanged: (value) {
        widget.log.add(value);
        setState(() => _value = value);
      },
    );
  }
}
