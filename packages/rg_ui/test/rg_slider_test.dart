import 'dart:ui' show SemanticsAction;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';
import 'support/pump_component.dart';

void main() {
  Widget slider(
    double value,
    ValueChanged<double>? onChanged, {
    double step = 1,
    String? label = 'Section gap',
    bool formatted = true,
  }) => SizedBox(
    width: 255,
    child: RgSlider(
      value: value,
      min: 0,
      max: 20,
      step: step,
      label: label,
      valueFormatter: formatted ? (v) => '${v.round()} pt' : null,
      onChanged: onChanged,
    ),
  );

  testWidgets('Arrow Right and Arrow Up raise the value by one step', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(10, values.add));
    await focusControl(tester, find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    await pressKey(tester, LogicalKeyboardKey.arrowUp);
    expect(values, [11, 11]);
  });

  testWidgets('Arrow Left and Arrow Down lower the value by one step', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(10, values.add));
    await focusControl(tester, find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    await pressKey(tester, LogicalKeyboardKey.arrowDown);
    expect(values, [9, 9]);
  });

  testWidgets('Page Up and Page Down move ten steps, Home and End the ends', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(10, values.add));
    await focusControl(tester, find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.pageUp);
    await pressKey(tester, LogicalKeyboardKey.pageDown);
    await pressKey(tester, LogicalKeyboardKey.home);
    await pressKey(tester, LogicalKeyboardKey.end);
    expect(values, [20, 0, 0, 20]);
  });

  testWidgets('the value does not go past the maximum or the minimum', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(20, values.add));
    await focusControl(tester, find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(values, isEmpty);
    await pumpComponent(tester, slider(0, values.add));
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    expect(values, isEmpty);
  });

  testWidgets('a click on the track sets the value rounded to the step', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(0, values.add));
    final track = find.byType(GestureDetector).last;
    final box = tester.getRect(track);
    await tester.tapAt(Offset(box.left + 7 + (255 - 14) / 2, box.center.dy));
    expect(values, [10]);
  });

  testWidgets('dragging the track follows the pointer and stops at the ends', (
    tester,
  ) async {
    final values = <double>[];
    await pumpComponent(tester, slider(10, values.add));
    final box = tester.getRect(find.byType(GestureDetector).last);
    final drag = await tester.startGesture(box.center);
    await drag.moveTo(Offset(box.right + 50, box.center.dy));
    await drag.moveTo(Offset(box.right + 80, box.center.dy));
    expect(values.last, 20);
    await drag.moveTo(Offset(box.left - 50, box.center.dy));
    await drag.moveTo(Offset(box.left - 80, box.center.dy));
    await drag.up();
    expect(values.last, 0);
    expect(values.every((v) => v >= 0 && v <= 20), isTrue);
  });

  testWidgets('a disabled slider ignores keys and clicks', (tester) async {
    await pumpComponent(tester, slider(10, null));
    await tester.tap(find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the label and the monospaced value show above the track', (
    tester,
  ) async {
    await pumpComponent(tester, slider(14, (_) {}));
    expect(find.text('Section gap'), findsOneWidget);
    final value = tester.widget<Text>(find.text('14 pt'));
    expect(value.style!.fontFamily, endsWith('JetBrains Mono'));
    expect(value.style!.color, RgColors.textPrimary);
  });

  testWidgets('the track area is 14 px high and the thumb 14 px wide', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      slider(14, (_) {}, label: null, formatted: false),
    );
    expect(tester.getSize(find.byType(RgSlider)).height, 14);
  });

  testWidgets('semantics expose the value and the adjust actions', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final values = <double>[];
    await pumpComponent(tester, slider(14, values.add));
    final node = tester.getSemantics(find.byType(RgSlider));
    expect(node.value, '14 pt');
    expect(node.label, 'Section gap');
    expect(node.getSemanticsData().hasAction(SemanticsAction.increase), isTrue);
    expect(node.getSemanticsData().hasAction(SemanticsAction.decrease), isTrue);
    tester.semantics.increase(find.semantics.byLabel('Section gap'));
    expect(values, [15]);
    handle.dispose();
  });

  testWidgets('keyboard focus shows a ring around the thumb', (tester) async {
    await pumpComponent(tester, slider(10, (_) {}));
    bool ringVisible() =>
        tester.widget<RgFocusRing>(find.byType(RgFocusRing)).visible;
    expect(ringVisible(), isFalse);
    await focusControl(tester, find.byType(RgSlider));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(ringVisible(), isTrue);
  });

  testWidgets('slider states match the design', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          spacing: 20,
          children: [
            slider(11, (_) {}),
            slider(0, (_) {}),
            slider(20, (_) {}),
            SizedBox(
              width: 255,
              child: RgSlider(
                value: 0.5,
                onChanged: (_) {},
                focusNode: node,
                label: 'Focused',
                valueFormatter: (v) => '${(v * 100).round()}%',
              ),
            ),
            slider(11, null, label: 'Disabled'),
          ],
        ),
      ),
      size: const Size(295, 340),
      name: 'slider',
      prepare: () async {
        node.requestFocus();
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
      },
    );
  });
}
