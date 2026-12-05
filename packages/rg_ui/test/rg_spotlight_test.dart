import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

void main() {
  const windowSize = Size(1200, 800);
  const message = 'Every section is listed here. Click one to jump to it.';
  const title = 'Your resume, part by part';

  Widget spotlight({
    Rect? target,
    List<RgSpotlightSide> sides = const [
      RgSpotlightSide.right,
      RgSpotlightSide.left,
      RgSpotlightSide.below,
      RgSpotlightSide.above,
    ],
    VoidCallback? onUnderneath,
  }) {
    return Directionality(
      textDirection: TextDirection.ltr,
      child: MediaQuery(
        data: const MediaQueryData(size: windowSize),
        child: Stack(
          fit: StackFit.expand,
          children: [
            Align(
              alignment: Alignment.topLeft,
              child: RgButton(
                label: 'Underneath',
                onPressed: onUnderneath ?? () {},
              ),
            ),
            RgSpotlight(
              target: target,
              step: '1 of 6',
              title: title,
              message: message,
              leading: RgButton(
                label: 'Skip',
                kind: RgButtonKind.ghost,
                onPressed: () {},
              ),
              actions: [
                RgButton(label: 'Back', onPressed: () {}),
                RgButton(
                  label: 'Next',
                  kind: RgButtonKind.primary,
                  onPressed: () {},
                ),
              ],
              sides: sides,
            ),
          ],
        ),
      ),
    );
  }

  Future<void> pump(WidgetTester tester, Widget child) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(child);
  }

  Rect titleRect(WidgetTester tester) => tester.getRect(find.text(title));

  testWidgets(
    'shows the step in capitals, the title, the text and the buttons',
    (tester) async {
      await pump(
        tester,
        spotlight(target: const Rect.fromLTWH(0, 100, 232, 700)),
      );
      expect(find.text('1 OF 6'), findsOneWidget);
      expect(find.text(title), findsOneWidget);
      expect(find.text(message), findsOneWidget);
      expect(find.text('Skip'), findsOneWidget);
      expect(find.text('Back'), findsOneWidget);
      expect(find.text('Next'), findsOneWidget);
    },
  );

  testWidgets('the popover sits to the right of a target at the left edge', (
    tester,
  ) async {
    const target = Rect.fromLTWH(0, 100, 232, 700);
    await pump(tester, spotlight(target: target));
    expect(titleRect(tester).left, greaterThan(target.right));
  });

  testWidgets('the popover moves to the left when the right has no room', (
    tester,
  ) async {
    const target = Rect.fromLTWH(1000, 100, 200, 700);
    await pump(tester, spotlight(target: target));
    expect(titleRect(tester).right, lessThan(target.left));
  });

  testWidgets('the popover goes under a target in the title bar', (
    tester,
  ) async {
    const target = Rect.fromLTWH(400, 8, 320, 28);
    await pump(
      tester,
      spotlight(
        target: target,
        sides: const [RgSpotlightSide.below, RgSpotlightSide.above],
      ),
    );
    expect(titleRect(tester).top, greaterThan(target.bottom));
  });

  testWidgets(
    'the popover stays inside the window beside a target at its edge',
    (tester) async {
      await pump(
        tester,
        spotlight(
          target: const Rect.fromLTWH(1080, 8, 112, 28),
          sides: const [RgSpotlightSide.below],
        ),
      );
      expect(
        tester.getRect(find.text('Next')).right,
        lessThan(windowSize.width),
      );
      expect(titleRect(tester).left, greaterThan(0));
    },
  );

  testWidgets('a target no side has room for gets the popover inside it', (
    tester,
  ) async {
    const target = Rect.fromLTWH(240, 48, 720, 750);
    await pump(
      tester,
      spotlight(target: target, sides: const [RgSpotlightSide.right]),
    );
    expect(target.contains(titleRect(tester).center), isTrue);
  });

  testWidgets('without a target the popover is in the middle of the window', (
    tester,
  ) async {
    await pump(tester, spotlight());
    final center = titleRect(tester).center;
    expect(center.dx, closeTo(windowSize.width / 2, 200));
    expect(center.dy, closeTo(windowSize.height / 2, 200));
  });

  testWidgets('a click on the dimmed window does not reach what is under it', (
    tester,
  ) async {
    var pressed = 0;
    await pump(
      tester,
      spotlight(
        target: const Rect.fromLTWH(600, 400, 100, 100),
        onUnderneath: () => pressed++,
      ),
    );
    await tester.tapAt(const Offset(30, 14));
    expect(pressed, 0);
  });

  testWidgets('the popover announces its text to assistive technology', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await pump(
      tester,
      spotlight(target: const Rect.fromLTWH(0, 100, 232, 700)),
    );
    final node = tester.getSemantics(find.text(title));
    expect(node.label, contains('1 OF 6'));
    expect(node.label, contains(title));
    expect(node.label, contains(message));
    handle.dispose();
  });

  testWidgets(
    'the spotlight matches the design: outline, dim and popover with an arrow',
    (tester) async {
      await expectGolden(
        tester,
        spotlight(target: const Rect.fromLTWH(1, 45, 232, 828)),
        size: const Size(1440, 900),
        name: 'spotlight',
      );
    },
  );
}
