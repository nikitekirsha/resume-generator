import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/pump_component.dart';

void main() {
  const segments = [
    RgSegment(value: 'a4', label: 'A4'),
    RgSegment(value: 'letter', label: 'US Letter'),
    RgSegment(value: 'legal', label: 'Legal', enabled: false),
  ];

  Widget control(String value, ValueChanged<String>? onChanged) => SizedBox(
    width: 255,
    child: RgSegmentedControl<String>(
      segments: segments,
      value: value,
      onChanged: onChanged,
    ),
  );

  testWidgets('a click on a segment reports its value', (tester) async {
    final picked = <String>[];
    await pumpComponent(tester, control('a4', picked.add));
    await tester.tap(find.text('US Letter'));
    expect(picked, ['letter']);
  });

  testWidgets('the control is 30 px high and the segments are 24 px', (
    tester,
  ) async {
    await pumpComponent(tester, control('a4', (_) {}));
    expect(tester.getSize(find.byType(RgSegmentedControl<String>)).height, 30);
    final segment = find.ancestor(
      of: find.text('A4'),
      matching: find.byType(Container),
    );
    expect(tester.getSize(segment.first).height, 24);
  });

  testWidgets('segments that do not expand are as wide as their labels', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      RgSegmentedControl<String>(
        expand: false,
        segments: const [
          RgSegment(value: 'a', label: 'Claude Code'),
          RgSegment(value: 'b', label: 'Cursor'),
        ],
        value: 'a',
        onChanged: (_) {},
      ),
    );
    final control = tester.getSize(find.byType(RgSegmentedControl<String>));
    final first = tester.getSize(find.text('Claude Code'));
    final second = tester.getSize(find.text('Cursor'));
    const chrome = 2 + 2 * RgSegmentedControl.inset;
    const gaps = RgSegmentedControl.inset;
    const padding = 4 * RgSegmentedControl.hugPadding;
    expect(
      control.width,
      closeTo(first.width + second.width + padding + gaps + chrome, 0.5),
    );
  });

  testWidgets('the selected segment is bold, primary and raised', (
    tester,
  ) async {
    await pumpComponent(tester, control('letter', (_) {}));
    final selected = tester.widget<Text>(find.text('US Letter'));
    expect(selected.style!.fontWeight, FontWeight.w600);
    expect(selected.style!.color, RgColors.textPrimary);
    final other = tester.widget<Text>(find.text('A4'));
    expect(other.style!.fontWeight, FontWeight.w400);
    expect(other.style!.color, RgColors.textSecondary);
  });

  testWidgets('Arrow Right selects the next segment and skips disabled ones', (
    tester,
  ) async {
    final picked = <String>[];
    await pumpComponent(tester, control('a4', picked.add));
    await focusPressableOf(tester, find.text('A4'));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(picked, ['letter']);
    await pumpComponent(tester, control('letter', picked.add));
    await focusPressableOf(tester, find.text('US Letter'));
    await pressKey(tester, LogicalKeyboardKey.arrowRight);
    expect(picked, ['letter', 'a4']);
  });

  testWidgets('Arrow Left wraps from the first segment to the last enabled', (
    tester,
  ) async {
    final picked = <String>[];
    await pumpComponent(tester, control('a4', picked.add));
    await focusPressableOf(tester, find.text('A4'));
    await pressKey(tester, LogicalKeyboardKey.arrowLeft);
    expect(picked, ['letter']);
  });

  testWidgets('a disabled segment ignores clicks', (tester) async {
    final picked = <String>[];
    await pumpComponent(tester, control('a4', picked.add));
    await tester.tap(find.text('Legal'));
    expect(picked, isEmpty);
  });

  testWidgets('a control without onChanged ignores clicks and keys', (
    tester,
  ) async {
    await pumpComponent(tester, control('a4', null));
    await tester.tap(find.text('US Letter'));
    expect(tester.takeException(), isNull);
  });

  testWidgets('semantics expose the selected segment', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpComponent(tester, control('letter', (_) {}));
    expect(
      tester.getSemantics(find.text('US Letter')),
      matchesSemantics(
        label: 'US Letter',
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
}
