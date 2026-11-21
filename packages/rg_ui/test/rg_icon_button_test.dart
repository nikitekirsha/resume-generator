import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

Color? _fill(WidgetTester tester) {
  final box = tester.widget<Container>(
    find
        .descendant(
          of: find.byType(RgIconButton),
          matching: find.byType(Container),
        )
        .first,
  );
  return (box.decoration as BoxDecoration?)?.color;
}

void main() {
  Widget button({VoidCallback? onPressed, bool selected = false}) =>
      RgIconButton(
        icon: RgIcons.plus,
        label: 'Add section',
        onPressed: onPressed,
        selected: selected,
      );

  testWidgets('a click calls onPressed', (tester) async {
    var count = 0;
    await pumpComponent(tester, button(onPressed: () => count++));
    await tester.tap(find.byType(RgIconButton));
    expect(count, 1);
  });

  testWidgets('Return and Space activate the focused button', (tester) async {
    var count = 0;
    await pumpComponent(tester, button(onPressed: () => count++));
    await focusControl(tester, find.byType(RgIconButton));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(count, 2);
  });

  testWidgets('a disabled button does not react to hover', (tester) async {
    await pumpComponent(tester, button());
    await hover(tester, find.byType(RgIconButton));
    expect(_fill(tester), isNull);
  });

  testWidgets('hovering fills the button and a selected button is filled', (
    tester,
  ) async {
    await pumpComponent(tester, button(onPressed: () {}));
    expect(_fill(tester), isNull);
    await hover(tester, find.byType(RgIconButton));
    expect(_fill(tester), RgColors.bgHover);
    await pumpComponent(tester, button(onPressed: () {}, selected: true));
    expect(_fill(tester), RgColors.bgSelected);
  });

  testWidgets('the button is a 28 px square', (tester) async {
    await pumpComponent(tester, button(onPressed: () {}));
    expect(tester.getSize(find.byType(RgIconButton)), const Size(28, 28));
  });

  testWidgets('semantics carry the label and the selected state', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, button(onPressed: () {}, selected: true));
    expect(
      tester.getSemantics(find.byType(RgIconButton)),
      matchesSemantics(
        label: 'Add section',
        isButton: true,
        isEnabled: true,
        hasEnabledState: true,
        isSelected: true,
        hasSelectedState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('icon button states match the design set', (tester) async {
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 22,
          children: [
            button(onPressed: () {}),
            button(onPressed: () {}, selected: true),
            button(),
          ],
        ),
      ),
      size: const Size(180, 68),
      name: 'icon_button',
    );
  });
}
