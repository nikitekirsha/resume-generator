import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  const windowSize = Size(800, 600);
  const firstKey = Key('first');
  const secondKey = Key('second');

  late List<String> chosen;

  setUp(() => chosen = []);

  Widget region(Key key, String name, {VoidCallback? onOpen}) {
    return RgContextMenuRegion(
      onOpen: onOpen,
      menuBuilder: (context, close) => RgMenu(
        autofocus: false,
        onClose: close,
        children: [
          RgMenuItem(
            icon: RgIcons.copy,
            label: 'Duplicate $name',
            onPressed: () {
              close();
              chosen.add(name);
            },
          ),
        ],
      ),
      child: SizedBox(key: key, width: 200, height: 100),
    );
  }

  Future<void> pumpRegions(WidgetTester tester) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [region(firstKey, 'first'), region(secondKey, 'second')],
          ),
        ),
      ),
    );
  }

  Future<void> rightClick(WidgetTester tester, Offset at) async {
    final mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
      buttons: kSecondaryButton,
    );
    await mouse.down(at);
    await mouse.up();
    await tester.pump();
  }

  Rect menuRect(WidgetTester tester) => tester.getRect(find.byType(RgMenu));

  testWidgets('A right click opens the menu at the pointer', (tester) async {
    await pumpRegions(tester);
    await rightClick(tester, const Offset(60, 40));
    expect(find.byType(RgMenu), findsOneWidget);
    expect(menuRect(tester).topLeft, const Offset(60, 40));
  });

  Future<void> pumpFullWindowRegion(WidgetTester tester, Size size) async {
    tester.view
      ..physicalSize = size
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        RgContextMenuRegion(
          menuBuilder: (context, close) => RgMenu(
            autofocus: false,
            onClose: close,
            children: [
              RgMenuItem(
                icon: RgIcons.copy,
                label: 'Duplicate',
                onPressed: close,
              ),
            ],
          ),
          child: const SizedBox.expand(),
        ),
      ),
    );
  }

  testWidgets('A menu near the right and bottom edges flips to the other '
      'side of the pointer', (tester) async {
    await pumpFullWindowRegion(tester, const Size(260, 230));
    await rightClick(tester, const Offset(190, 190));
    final rect = menuRect(tester);
    expect(rect.right, 190);
    expect(rect.bottom, 190);
  });

  testWidgets('A menu that fits neither side is clamped inside the window', (
    tester,
  ) async {
    await pumpFullWindowRegion(tester, const Size(200, 120));
    await rightClick(tester, const Offset(100, 60));
    final rect = menuRect(tester);
    expect(rect.left, greaterThanOrEqualTo(RgSpacing.x2));
    expect(rect.top, greaterThanOrEqualTo(RgSpacing.x2));
    expect(rect.right, lessThanOrEqualTo(200 - RgSpacing.x2));
    expect(rect.bottom, lessThanOrEqualTo(120 - RgSpacing.x2));
  });

  testWidgets('Opening a second menu closes the first', (tester) async {
    await pumpRegions(tester);
    await rightClick(tester, const Offset(60, 40));
    await rightClick(tester, const Offset(60, 160));
    expect(find.byType(RgMenu), findsOneWidget);
    expect(find.text('Duplicate second'), findsOneWidget);
    expect(find.text('Duplicate first'), findsNothing);
  });

  testWidgets('Escape closes the menu', (tester) async {
    await pumpRegions(tester);
    await rightClick(tester, const Offset(60, 40));
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(find.byType(RgMenu), findsNothing);
  });

  testWidgets('A click outside closes the menu', (tester) async {
    await pumpRegions(tester);
    await rightClick(tester, const Offset(60, 40));
    await tester.tapAt(const Offset(600, 400));
    await tester.pump();
    expect(find.byType(RgMenu), findsNothing);
  });

  testWidgets('Choosing an item runs it and closes the menu', (tester) async {
    await pumpRegions(tester);
    await rightClick(tester, const Offset(60, 40));
    await tester.tap(find.text('Duplicate first'));
    await tester.pump();
    expect(chosen, ['first']);
    expect(find.byType(RgMenu), findsNothing);
  });

  testWidgets('Arrow keys move through the items of the menu', (tester) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        RgContextMenuRegion(
          menuBuilder: (context, close) => RgMenu(
            onClose: close,
            children: [
              RgMenuItem(
                icon: RgIcons.copy,
                label: 'One',
                onPressed: () => chosen.add('one'),
              ),
              RgMenuItem(
                icon: RgIcons.copy,
                label: 'Two',
                onPressed: () => chosen.add('two'),
              ),
            ],
          ),
          child: const SizedBox.expand(),
        ),
      ),
    );
    await rightClick(tester, const Offset(60, 40));
    await tester.pump();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(chosen, ['two']);
  });

  testWidgets('onOpen runs before the menu is shown', (tester) async {
    var opened = 0;
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: Alignment.topLeft,
          child: region(firstKey, 'first', onOpen: () => opened++),
        ),
      ),
    );
    await rightClick(tester, const Offset(60, 40));
    expect(opened, 1);
    expect(find.byType(RgMenu), findsOneWidget);
  });

  testWidgets('Removing the region closes its menu', (tester) async {
    final present = ValueNotifier(true);
    addTearDown(present.dispose);
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        ValueListenableBuilder(
          valueListenable: present,
          builder: (_, shown, _) => shown
              ? Align(
                  alignment: Alignment.topLeft,
                  child: region(firstKey, 'first'),
                )
              : const SizedBox.shrink(),
        ),
      ),
    );
    await rightClick(tester, const Offset(60, 40));
    expect(find.byType(RgMenu), findsOneWidget);
    present.value = false;
    await tester.pump();
    await tester.pump();
    expect(find.byType(RgMenu), findsNothing);
  });
}
