import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

Color? _fill(WidgetTester tester) {
  final box = tester.widget<Container>(
    find
        .descendant(of: find.byType(RgButton), matching: find.byType(Container))
        .first,
  );
  return (box.decoration as BoxDecoration?)?.color;
}

void main() {
  testWidgets('a click calls onPressed', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgButton(label: 'Save', onPressed: () => count++),
    );
    await tester.tap(find.byType(RgButton));
    expect(count, 1);
  });

  testWidgets('Return and Space activate the focused button', (tester) async {
    var count = 0;
    await pumpComponent(
      tester,
      RgButton(label: 'Save', onPressed: () => count++),
    );
    await focusControl(tester, find.byType(RgButton));
    await pressKey(tester, LogicalKeyboardKey.enter);
    await pressKey(tester, LogicalKeyboardKey.space);
    expect(count, 2);
  });

  testWidgets('a disabled button ignores clicks and keys', (tester) async {
    await pumpComponent(tester, const RgButton(label: 'Save', onPressed: null));
    await tester.tap(find.byType(RgButton));
    await focusControl(tester, find.byType(RgButton));
    await pressKey(tester, LogicalKeyboardKey.enter);
    expect(find.byType(RgFocusRing), findsOneWidget);
    expect(
      tester.widget<RgFocusRing>(find.byType(RgFocusRing)).visible,
      isFalse,
    );
  });

  testWidgets('hovering a primary button uses the hover accent', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      RgButton(label: 'Save', kind: RgButtonKind.primary, onPressed: () {}),
    );
    expect(_fill(tester), RgColors.accentDefault);
    await hover(tester, find.byType(RgButton));
    expect(_fill(tester), RgColors.accentHover);
  });

  testWidgets('pressing a primary button uses the pressed accent', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      RgButton(label: 'Save', kind: RgButtonKind.primary, onPressed: () {}),
    );
    final gesture = await tester.startGesture(
      tester.getCenter(find.byType(RgButton)),
    );
    await tester.pump();
    expect(_fill(tester), RgColors.accentPressed);
    await gesture.up();
  });

  testWidgets('a disabled primary button is drawn with the disabled fill', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      const RgButton(
        label: 'Save',
        kind: RgButtonKind.primary,
        onPressed: null,
      ),
    );
    expect(_fill(tester), RgColors.bgHover);
  });

  testWidgets('the button is 28 high and shows the icon before the label', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      RgButton(label: 'Add', icon: RgIcons.plus, onPressed: () {}),
    );
    expect(tester.getSize(find.byType(RgButton)).height, RgSpacing.control);
    expect(
      tester.getCenter(find.byType(RgIcon)).dx,
      lessThan(tester.getCenter(find.text('Add')).dx),
    );
  });

  testWidgets('the label is the semantic label and the button is a button', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, RgButton(label: 'Save', onPressed: () {}));
    expect(
      tester.getSemantics(find.byType(RgButton)),
      matchesSemantics(
        label: 'Save',
        isButton: true,
        isEnabled: true,
        isFocusable: true,
        hasEnabledState: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('a disabled button reports itself as disabled to semantics', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, const RgButton(label: 'Save', onPressed: null));
    expect(
      tester.getSemantics(find.byType(RgButton)),
      matchesSemantics(label: 'Save', isButton: true, hasEnabledState: true),
    );
    handle.dispose();
  });

  testWidgets('an expanding button fills the width it is given', (
    tester,
  ) async {
    Size surface() => tester.getSize(
      find
          .descendant(
            of: find.byType(RgButton),
            matching: find.byType(Container),
          )
          .first,
    );

    await pumpComponent(
      tester,
      SizedBox(
        width: 255,
        child: RgButton(label: 'Save', expand: true, onPressed: () {}),
      ),
    );
    expect(surface().width, 255);

    await pumpComponent(
      tester,
      SizedBox(
        width: 255,
        child: RgButton(label: 'Save', onPressed: () {}),
      ),
    );
    expect(surface().width, lessThan(100));
  });
}
