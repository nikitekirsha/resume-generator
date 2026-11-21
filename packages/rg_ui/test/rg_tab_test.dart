import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  const labels = ['Content', 'Check', 'Agent'];

  Widget bar(int selected, ValueChanged<int> onChanged) {
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Align(
        alignment: Alignment.topLeft,
        child: RgTabBar(
          labels: labels,
          selectedIndex: selected,
          onChanged: onChanged,
        ),
      ),
    );
  }

  Future<void> focusTab(WidgetTester tester, int index) async {
    tester
        .widget<RgTab>(find.byType(RgTab).at(index))
        .focusNode!
        .requestFocus();
    await tester.pump();
  }

  Color labelColor(WidgetTester tester, String label) =>
      tester.widget<Text>(find.text(label)).style!.color!;

  testWidgets('a click on a tab reports its index', (tester) async {
    final picked = <int>[];
    await tester.pumpWidget(bar(0, picked.add));
    await tester.tap(find.text('Agent'));
    expect(picked, [2]);
  });

  testWidgets('the selected tab is primary, bold and underlined', (
    tester,
  ) async {
    await tester.pumpWidget(bar(1, (_) {}));
    final selected = tester.widget<Text>(find.text('Check'));
    expect(selected.style!.color, RgColors.textPrimary);
    expect(selected.style!.fontWeight, FontWeight.w600);
    final underlined = find.ancestor(
      of: find.text('Check'),
      matching: find.byWidgetPredicate(
        (w) =>
            w is Container &&
            w.decoration is BoxDecoration &&
            (w.decoration! as BoxDecoration).border != null,
      ),
    );
    expect(underlined, findsOneWidget);
    final border =
        (tester.widget<Container>(underlined).decoration! as BoxDecoration)
            .border!
            .dimensions;
    expect(border, const EdgeInsets.only(bottom: 2));
  });

  testWidgets('other tabs are tertiary and turn secondary on hover', (
    tester,
  ) async {
    await tester.pumpWidget(bar(0, (_) {}));
    expect(labelColor(tester, 'Check'), RgColors.textTertiary);
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.text('Check')));
    await tester.pump();
    expect(labelColor(tester, 'Check'), RgColors.textSecondary);
  });

  testWidgets('tabs are 32 px high', (tester) async {
    await tester.pumpWidget(bar(0, (_) {}));
    expect(tester.getSize(find.byType(RgTab).first).height, 32);
  });

  testWidgets('Arrow Right selects the next tab and moves focus to it', (
    tester,
  ) async {
    final picked = <int>[];
    var selected = 0;
    await tester.pumpWidget(
      StatefulBuilder(
        builder: (context, setState) {
          return bar(selected, (i) {
            picked.add(i);
            setState(() => selected = i);
          });
        },
      ),
    );
    await focusTab(tester, 0);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    expect(picked, [1]);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    expect(picked, [1, 2]);
  });

  testWidgets('Arrow Left on the first tab wraps to the last', (tester) async {
    final picked = <int>[];
    await tester.pumpWidget(bar(0, picked.add));
    await focusTab(tester, 0);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
    expect(picked, [2]);
  });

  testWidgets('only the selected tab takes part in Tab traversal', (
    tester,
  ) async {
    await tester.pumpWidget(bar(1, (_) {}));
    final skipped = [
      for (final tab in tester.widgetList<RgTab>(find.byType(RgTab)))
        tab.focusNode!.skipTraversal,
    ];
    expect(skipped, [true, false, true]);
  });

  testWidgets('Return on a focused tab selects it', (tester) async {
    final picked = <int>[];
    await tester.pumpWidget(bar(0, picked.add));
    await focusTab(tester, 0);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(picked, [0]);
  });

  testWidgets('tabs expose selection to assistive technology', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(bar(1, (_) {}));
    expect(
      tester.getSemantics(find.text('Check')),
      matchesSemantics(
        label: 'Check',
        isButton: true,
        isSelected: true,
        isEnabled: true,
        hasEnabledState: true,
        hasSelectedState: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('golden: default, active and hover tabs', (tester) async {
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 40,
            children: [
              RgTab(label: 'Tab', selected: false, onPressed: () {}),
              RgTab(label: 'Tab', selected: true, onPressed: () {}),
              RgTab(label: 'Tab', selected: false, onPressed: () {}),
            ],
          ),
        ),
      ),
      size: const Size(300, 72),
      name: 'tab',
      prepare: () async {
        await mouse.moveTo(tester.getCenter(find.byType(RgTab).last));
      },
    );
  });
}
