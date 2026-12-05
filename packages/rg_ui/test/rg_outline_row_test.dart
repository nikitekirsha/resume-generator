import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  late int selected;
  late int toggled;

  setUp(() {
    selected = 0;
    toggled = 0;
  });

  Widget row({
    bool isSelected = false,
    bool hidden = false,
    String? meta = '2',
    bool enabled = true,
    bool withEye = true,
    bool reorderable = true,
  }) {
    return Align(
      alignment: Alignment.topLeft,
      child: SizedBox(
        width: 224,
        child: RgOutlineRow(
          icon: RgIcons.doc,
          label: 'Section',
          meta: meta,
          selected: isSelected,
          hidden: hidden,
          reorderable: reorderable,
          onPressed: enabled ? () => selected++ : null,
          onToggleVisibility: withEye ? () => toggled++ : null,
        ),
      ),
    );
  }

  Finder iconOf(RgIcons icon) =>
      find.byWidgetPredicate((w) => w is RgIcon && w.icon == icon);

  Future<TestGesture> hover(WidgetTester tester) async {
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(RgOutlineRow)));
    await tester.pump();
    return mouse;
  }

  testWidgets('a click on the row selects it', (tester) async {
    await tester.pumpWidget(overlayApp(row()));
    await tester.tap(find.text('Section'));
    expect(selected, 1);
    expect(toggled, 0);
  });

  testWidgets('a click on the top or bottom edge of the row selects it', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row()));
    final rect = tester.getRect(find.byType(RgOutlineRow));
    await tester.tapAt(rect.topLeft + const Offset(100, 1));
    await tester.tapAt(rect.bottomLeft + const Offset(100, -1));
    await tester.tapAt(rect.topLeft + const Offset(1, 14));
    expect(selected, 3);
  });

  testWidgets('a click on the eye column above the icon toggles visibility', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row()));
    final rect = tester.getRect(find.byType(RgOutlineRow));
    await tester.tapAt(Offset(rect.right - 16, rect.top + 1));
    expect(toggled, 1);
    expect(selected, 0);
  });

  testWidgets('a row that cannot be reordered shows no grip', (tester) async {
    await tester.pumpWidget(overlayApp(row(reorderable: false)));
    await hover(tester);
    expect(iconOf(RgIcons.drag), findsNothing);
    await tester.pumpWidget(
      overlayApp(row(reorderable: false, isSelected: true)),
    );
    expect(iconOf(RgIcons.drag), findsNothing);
  });

  testWidgets('the resting row shows label, meta and eye but no handle', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row()));
    expect(find.text('Section'), findsOneWidget);
    expect(find.text('2'), findsOneWidget);
    expect(iconOf(RgIcons.eye), findsOneWidget);
    expect(iconOf(RgIcons.drag), findsNothing);
  });

  testWidgets('a row without a visibility callback has no eye', (tester) async {
    await tester.pumpWidget(overlayApp(row(withEye: false)));
    expect(iconOf(RgIcons.eye), findsNothing);
    expect(iconOf(RgIcons.eyeOff), findsNothing);
  });

  testWidgets('hovering shows the drag handle', (tester) async {
    await tester.pumpWidget(overlayApp(row()));
    await hover(tester);
    expect(iconOf(RgIcons.drag), findsOneWidget);
  });

  testWidgets('the eye toggles visibility without selecting the row', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row()));
    await tester.tap(iconOf(RgIcons.eye));
    expect(toggled, 1);
    expect(selected, 0);
  });

  testWidgets('a selected row shows the handle and uses accent text', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row(isSelected: true)));
    expect(iconOf(RgIcons.drag), findsOneWidget);
    final label = tester.widget<Text>(find.text('Section'));
    expect(label.style!.color, RgColors.textAccent);
    expect(label.style!.fontWeight, FontWeight.w600);
    final decorated = tester.widget<Container>(
      find
          .descendant(
            of: find.byType(RgOutlineRow),
            matching: find.byType(Container),
          )
          .first,
    );
    expect((decorated.decoration! as BoxDecoration).color, RgColors.bgSelected);
  });

  testWidgets('a hidden row is dimmed, shows the crossed eye and no meta', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(row(hidden: true)));
    expect(find.text('2'), findsNothing);
    expect(iconOf(RgIcons.eyeOff), findsOneWidget);
    expect(iconOf(RgIcons.eye), findsNothing);
    expect(
      tester.widget<Text>(find.text('Section')).style!.color,
      RgColors.textDisabled,
    );
    await tester.tap(iconOf(RgIcons.eyeOff));
    expect(toggled, 1);
  });

  testWidgets('without meta only the label shows', (tester) async {
    await tester.pumpWidget(overlayApp(row(meta: null)));
    expect(find.text('2'), findsNothing);
  });

  testWidgets('Return on the focused row selects it', (tester) async {
    await tester.pumpWidget(overlayApp(row()));
    final focusable = Focus.of(tester.element(find.text('Section')));
    focusable.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(selected, 1);
  });

  testWidgets('the row is 28 px high', (tester) async {
    await tester.pumpWidget(overlayApp(row()));
    expect(tester.getSize(find.byType(RgOutlineRow)).height, 28);
  });

  testWidgets('the row and the eye are announced as buttons', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(row(isSelected: true)));
    expect(find.bySemanticsLabel(RegExp('Section')), findsOneWidget);
    expect(
      tester.getSemantics(find.text('Section')),
      matchesSemantics(
        label: 'Section\n2',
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
    expect(find.bySemanticsLabel('Hide section'), findsOneWidget);
    handle.dispose();
  });

  testWidgets('golden: default, hover, selected and hidden rows', (
    tester,
  ) async {
    Widget cell(Widget child) => SizedBox(width: 224, child: child);
    RgOutlineRow make({bool selected = false, bool hidden = false}) =>
        RgOutlineRow(
          icon: RgIcons.doc,
          label: 'Section',
          meta: '2',
          selected: selected,
          hidden: hidden,
          reorderable: true,
          onPressed: () {},
          onToggleVisibility: () {},
        );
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
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 26,
            children: [
              cell(make()),
              cell(make()),
              cell(make(selected: true)),
              cell(make(hidden: true)),
            ],
          ),
        ),
      ),
      size: const Size(1014, 68),
      name: 'outline_row',
      prepare: () async {
        await mouse.moveTo(
          tester.getCenter(find.byType(RgOutlineRow).at(1)) -
              const Offset(0, 0),
        );
      },
    );
  });
}
