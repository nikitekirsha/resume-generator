import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';
import 'support/pump_component.dart';

void main() {
  const width = 232.0;
  const royal = Color(0xFF2F6BDB);

  Widget picker(Color color, ValueChanged<Color> onChanged) => SizedBox(
    width: width,
    child: RgColorPicker(color: color, onChanged: onChanged),
  );

  Finder part(String label) => find.bySemanticsLabel(label);

  HSVColor hsv(Color color) => HSVColor.fromColor(color);

  testWidgets('a click in the area picks saturation across and brightness up', (
    tester,
  ) async {
    final picked = <Color>[];
    await pumpComponent(tester, picker(royal, picked.add));

    await tester.tapAt(
      tester.getTopRight(part('Saturation and brightness')) -
          const Offset(1, -1),
    );
    await tester.pump();

    expect(hsv(picked.last).saturation, closeTo(1, 0.01));
    expect(hsv(picked.last).value, closeTo(1, 0.01));
    expect(hsv(picked.last).hue, closeTo(hsv(royal).hue, 1));
  });

  testWidgets('a click on the strip picks the hue under it', (tester) async {
    final picked = <Color>[];
    await pumpComponent(tester, picker(royal, picked.add));

    await tester.tapAt(tester.getCenter(part('Hue')));
    await tester.pump();

    expect(hsv(picked.last).hue, closeTo(180, 2));
    expect(hsv(picked.last).saturation, closeTo(hsv(royal).saturation, 0.01));
  });

  testWidgets('dragging in the area reports every color on the way', (
    tester,
  ) async {
    final picked = <Color>[];
    await pumpComponent(tester, picker(royal, picked.add));

    final area = part('Saturation and brightness');
    final gesture = await tester.startGesture(tester.getCenter(area));
    await gesture.moveBy(const Offset(20, 0));
    await gesture.moveBy(const Offset(20, 0));
    await gesture.up();

    expect(picked.length, greaterThanOrEqualTo(3));
  });

  testWidgets(
    'arrows step saturation and brightness by 1 %, with Shift by 10 %',
    (tester) async {
      final picked = <Color>[];
      await pumpComponent(tester, picker(royal, picked.add));
      await focusControl(tester, part('Saturation and brightness'));
      final start = hsv(royal);

      await pressKey(tester, LogicalKeyboardKey.arrowLeft);
      expect(
        hsv(picked.last).saturation,
        closeTo(start.saturation - 0.01, 0.005),
      );

      await tester.sendKeyDownEvent(LogicalKeyboardKey.shift);
      await pressKey(tester, LogicalKeyboardKey.arrowDown);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shift);
      expect(hsv(picked.last).value, closeTo(start.value - 0.1, 0.005));
    },
  );

  testWidgets('arrows on the strip step the hue by one degree', (tester) async {
    final picked = <Color>[];
    await pumpComponent(tester, picker(royal, picked.add));
    await focusControl(tester, part('Hue'));

    await pressKey(tester, LogicalKeyboardKey.arrowRight);

    expect(hsv(picked.last).hue, closeTo(hsv(royal).hue + 1, 0.5));
  });

  testWidgets('a pick of black keeps the hue for the next pick', (
    tester,
  ) async {
    var color = royal;
    await pumpComponent(
      tester,
      StatefulBuilder(
        builder: (context, setState) =>
            picker(color, (next) => setState(() => color = next)),
      ),
    );
    final area = part('Saturation and brightness');

    await tester.tapAt(tester.getBottomLeft(area) + const Offset(1, -1));
    await tester.pump();
    expect(hsv(color).value, closeTo(0, 0.02));

    await tester.tapAt(tester.getTopRight(area) - const Offset(1, -1));
    await tester.pump();
    expect(hsv(color).hue, closeTo(hsv(royal).hue, 1));
  });

  testWidgets('matches the design', (tester) async {
    await expectGolden(
      tester,
      Center(child: picker(royal, (_) {})),
      size: const Size(260, 190),
      name: 'color_picker',
    );
  });
}
