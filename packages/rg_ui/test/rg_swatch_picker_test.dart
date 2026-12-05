import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';
import 'support/pump_component.dart';

void main() {
  const options = [
    RgSwatchOption(value: 'ink', name: 'Ink', color: Color(0xFF14141A)),
    RgSwatchOption(value: 'violet', name: 'Violet', color: Color(0xFF5B4BD1)),
    RgSwatchOption(value: 'blue', name: 'Blue', color: Color(0xFF2F6BDB)),
    RgSwatchOption(value: 'teal', name: 'Teal', color: Color(0xFF1F8A7A)),
    RgSwatchOption(value: 'rust', name: 'Rust', color: Color(0xFFC2581C)),
  ];

  Widget picker(
    String value,
    ValueChanged<String>? onChanged, {
    VoidCallback? onCustom,
  }) => Align(
    alignment: Alignment.topLeft,
    child: RgSwatchPicker<String>(
      options: options,
      value: value,
      onChanged: onChanged,
      onCustom: onCustom,
      customLabel: 'Custom…',
    ),
  );

  Finder swatch(String name) => find.bySemanticsLabel(name);

  testWidgets('a click on a swatch reports its value', (tester) async {
    final handle = tester.ensureSemantics();
    final picked = <String>[];
    await tester.pumpWidget(overlayApp(picker('ink', picked.add)));
    await tester.tap(swatch('Teal'));
    expect(picked, ['teal']);
    handle.dispose();
  });

  testWidgets('the picker is 26 px high with 20 px swatches 8 px apart', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(picker('ink', (_) {}, onCustom: () {})));
    expect(
      tester.getSize(find.byType(RgSwatchPicker<String>)),
      const Size(166, 26),
    );
  });

  testWidgets('Arrow Right selects the next color', (tester) async {
    final picked = <String>[];
    await tester.pumpWidget(overlayApp(picker('ink', picked.add)));
    await focusControl(tester, find.byType(RgPressable).first);
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(picked, ['violet']);
  });

  testWidgets('Arrow Left wraps from the first color to the last', (
    tester,
  ) async {
    final picked = <String>[];
    await tester.pumpWidget(overlayApp(picker('ink', picked.add)));
    await focusControl(tester, find.byType(RgPressable).first);
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    expect(picked, ['rust']);
  });

  testWidgets('the custom swatch calls onCustom and is hidden without it', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    var custom = 0;
    await tester.pumpWidget(
      overlayApp(picker('ink', (_) {}, onCustom: () => custom++)),
    );
    await tester.tap(swatch('Custom…'));
    expect(custom, 1);
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(overlayApp(picker('ink', (_) {})));
    expect(swatch('Custom…'), findsNothing);
    handle.dispose();
  });

  testWidgets('a custom choice rings the dashed swatch without filling it', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: RgSwatchPicker<String>(
            options: options,
            value: null,
            onChanged: (_) {},
            onCustom: () {},
            customLabel: 'Custom…',
            customSelected: true,
          ),
        ),
      ),
    );
    final boxes = tester
        .widgetList<DecoratedBox>(find.byType(DecoratedBox))
        .map((box) => box.decoration)
        .whereType<BoxDecoration>();
    final rings = boxes.where((box) => box.border != null);
    expect(rings, hasLength(1));
    final custom = find.bySemanticsLabel('Custom…');
    expect(
      tester.getCenter(find.byType(CustomPaint).last).dx,
      closeTo(tester.getCenter(custom).dx, 1),
    );
  });

  testWidgets('semantics expose the selected swatch by name', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(picker('blue', (_) {})));
    expect(
      tester.getSemantics(swatch('Blue')),
      matchesSemantics(
        label: 'Blue',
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

  testWidgets('a disabled picker ignores clicks', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(picker('ink', null)));
    await tester.tap(swatch('Teal'));
    expect(tester.takeException(), isNull);
    handle.dispose();
  });

  testWidgets('swatch variants match the design', (tester) async {
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            picker('ink', (_) {}, onCustom: () {}),
            picker('blue', (_) {}, onCustom: () {}),
            picker('rust', null),
          ],
        ),
      ),
      size: const Size(230, 150),
      name: 'swatch_picker',
    );
  });
}
