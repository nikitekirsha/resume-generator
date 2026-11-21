import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

void main() {
  const windowSize = Size(800, 600);
  const anchorKey = Key('anchor');
  const panelKey = Key('panel');

  late RgPopoverController controller;
  late int dismissed;

  setUp(() {
    controller = RgPopoverController();
    dismissed = 0;
  });
  tearDown(() => controller.dispose());

  Future<void> pumpPopover(
    WidgetTester tester, {
    Alignment alignment = Alignment.topLeft,
    FocusNode? anchorFocus,
    FocusNode? panelFocus,
    bool framed = false,
  }) async {
    tester.view
      ..physicalSize = windowSize
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      overlayApp(
        Align(
          alignment: alignment,
          child: RgPopover(
            controller: controller,
            framed: framed,
            onDismiss: () => dismissed++,
            builder: (_) => Focus(
              focusNode: panelFocus,
              child: const SizedBox(key: panelKey, width: 200, height: 100),
            ),
            child: RgPressable(
              focusNode: anchorFocus,
              onPressed: controller.toggle,
              builder: (_, _) =>
                  const SizedBox(key: anchorKey, width: 80, height: 28),
            ),
          ),
        ),
      ),
    );
  }

  Rect rectOf(WidgetTester tester, Key key) => tester.getRect(find.byKey(key));

  testWidgets('opens below the anchor, left-aligned, with the gap', (
    tester,
  ) async {
    await pumpPopover(tester);
    expect(find.byKey(panelKey), findsNothing);
    await tester.tap(find.byKey(anchorKey));
    await tester.pumpAndSettle();
    final anchor = rectOf(tester, anchorKey);
    final panel = rectOf(tester, panelKey);
    expect(panel.left, anchor.left + RgPopover.edgeMargin);
    expect(panel.top, anchor.bottom + RgPopover.defaultGap);
  });

  testWidgets('flips above the anchor when there is no room below', (
    tester,
  ) async {
    await pumpPopover(tester, alignment: Alignment.bottomCenter);
    controller.show();
    await tester.pumpAndSettle();
    final anchor = rectOf(tester, anchorKey);
    final panel = rectOf(tester, panelKey);
    expect(panel.bottom, anchor.top - RgPopover.defaultGap);
  });

  testWidgets('is clamped inside the window at the right edge', (tester) async {
    await pumpPopover(tester, alignment: Alignment.centerRight);
    controller.show();
    await tester.pumpAndSettle();
    final panel = rectOf(tester, panelKey);
    expect(panel.right, windowSize.width - RgPopover.edgeMargin);
  });

  testWidgets('draws a bordered raised panel around framed content', (
    tester,
  ) async {
    await pumpPopover(tester, framed: true);
    controller.show();
    await tester.pumpAndSettle();
    final content = rectOf(tester, panelKey);
    final surface = tester.getRect(
      find
          .ancestor(
            of: find.byKey(panelKey),
            matching: find.byType(DecoratedBox),
          )
          .first,
    );
    expect(content.width, 200);
    expect(surface.width, 200 + 2 * RgPopover.defaultPadding + 2);
  });

  testWidgets('a click outside closes it and reports the dismissal', (
    tester,
  ) async {
    await pumpPopover(tester);
    controller.show();
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(700, 500));
    await tester.pumpAndSettle();
    expect(controller.isOpen, isFalse);
    expect(find.byKey(panelKey), findsNothing);
    expect(dismissed, 1);
  });

  testWidgets('a click inside the panel keeps it open', (tester) async {
    await pumpPopover(tester);
    controller.show();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(panelKey));
    await tester.pumpAndSettle();
    expect(controller.isOpen, isTrue);
    expect(dismissed, 0);
  });

  testWidgets('Escape closes it and reports the dismissal', (tester) async {
    await pumpPopover(tester);
    controller.show();
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.byKey(panelKey), findsNothing);
    expect(dismissed, 1);
  });

  testWidgets('closing returns focus to the anchor', (tester) async {
    final anchorFocus = FocusNode();
    final inner = FocusNode();
    addTearDown(anchorFocus.dispose);
    addTearDown(inner.dispose);
    await pumpPopover(tester, anchorFocus: anchorFocus, panelFocus: inner);
    anchorFocus.requestFocus();
    await tester.pump();
    controller.show();
    await tester.pump();
    inner.requestFocus();
    await tester.pump();
    expect(anchorFocus.hasFocus, isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(anchorFocus.hasFocus, isTrue);
  });

  testWidgets('hiding it in code also returns focus to the anchor', (
    tester,
  ) async {
    final anchorFocus = FocusNode();
    addTearDown(anchorFocus.dispose);
    await pumpPopover(tester, anchorFocus: anchorFocus);
    anchorFocus.requestFocus();
    await tester.pump();
    controller.show();
    await tester.pump();
    anchorFocus.unfocus();
    await tester.pump();
    controller.hide();
    await tester.pumpAndSettle();
    expect(anchorFocus.hasFocus, isTrue);
    expect(dismissed, 0);
  });

  testWidgets('golden: popover with a title, a field and menu items', (
    tester,
  ) async {
    final label = TextEditingController(text: 'Tools');
    addTearDown(label.dispose);
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: RgPopover(
            controller: controller,
            builder: (_) => SizedBox(
              width: 300,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: RgSpacing.x3,
                children: [
                  Text(
                    'Skills settings',
                    style: RgTextStyles.bodyStrong.copyWith(
                      color: RgColors.textPrimary,
                    ),
                  ),
                  RgTextField(
                    controller: label,
                    label: 'Label before keywords',
                  ),
                  RgMenuItem(
                    icon: RgIcons.eyeOff,
                    label: 'Hide in “Senior”',
                    onPressed: () {},
                  ),
                  RgMenuItem(
                    icon: RgIcons.trash,
                    kind: RgMenuItemKind.danger,
                    label: 'Delete this section…',
                    onPressed: () {},
                  ),
                ],
              ),
            ),
            child: RgButton(
              label: 'Section settings',
              onPressed: controller.toggle,
            ),
          ),
        ),
      ),
      size: const Size(400, 300),
      name: 'popover',
      prepare: () async => controller.show(),
    );
  });
}
