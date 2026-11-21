import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';

const _undo = RgKeyCombo('Z', command: true);

void main() {
  Widget host({
    Alignment alignment = Alignment.center,
    String message = 'Undo',
    RgKeyCombo? shortcut,
    FocusNode? focusNode,
  }) {
    return Align(
      alignment: alignment,
      child: RgTooltip(
        message: message,
        shortcut: shortcut,
        platform: TargetPlatform.windows,
        child: RgPressable(
          focusNode: focusNode,
          onPressed: () {},
          builder: (_, _) =>
              const SizedBox(key: Key('target'), width: 28, height: 28),
        ),
      ),
    );
  }

  Future<TestGesture> mouseOver(WidgetTester tester, Finder finder) async {
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: const Offset(1, 1));
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(finder));
    await tester.pump();
    return mouse;
  }

  final target = find.byKey(const Key('target'));

  testWidgets('appears only after 500 ms of hover', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay - const Duration(milliseconds: 1));
    expect(find.text('Undo'), findsNothing);
    await tester.pump(const Duration(milliseconds: 1));
    expect(find.text('Undo'), findsOneWidget);
  });

  testWidgets('does not appear when the pointer leaves before the delay', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(host()));
    final mouse = await mouseOver(tester, target);
    await tester.pump(const Duration(milliseconds: 300));
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('Undo'), findsNothing);
  });

  testWidgets('hides when the pointer leaves', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    final mouse = await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    expect(find.text('Undo'), findsOneWidget);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('appears at once on keyboard focus', (tester) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    await tester.pumpWidget(overlayApp(host(focusNode: node)));
    // Pressing a key switches focus highlighting to keyboard mode.
    await tester.sendKeyEvent(LogicalKeyboardKey.shiftLeft);
    node.requestFocus();
    await tester.pump();
    await tester.pump();
    expect(find.text('Undo'), findsOneWidget);
    node.unfocus();
    await tester.pump();
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets(
    'hides on click and does not return until the pointer re-enters',
    (tester) async {
      await tester.pumpWidget(overlayApp(host()));
      final mouse = await mouseOver(tester, target);
      await tester.pump(RgTooltip.showDelay);
      expect(find.text('Undo'), findsOneWidget);
      await mouse.down(tester.getCenter(target));
      await mouse.up();
      await tester.pump();
      expect(find.text('Undo'), findsNothing);
      await tester.pump(const Duration(seconds: 2));
      expect(find.text('Undo'), findsNothing);
    },
  );

  testWidgets('hides on Escape', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    expect(find.text('Undo'), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('hides when the scroll view around it scrolls', (tester) async {
    final controller = ScrollController();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      overlayApp(
        SingleChildScrollView(
          controller: controller,
          child: Column(
            children: [
              const SizedBox(height: 100),
              RgTooltip(
                message: 'Undo',
                child: RgPressable(
                  onPressed: () {},
                  builder: (_, _) =>
                      const SizedBox(key: Key('target'), width: 28, height: 28),
                ),
              ),
              const SizedBox(height: 2000),
            ],
          ),
        ),
      ),
    );
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    expect(find.text('Undo'), findsOneWidget);
    controller.jumpTo(50);
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('hides on a mouse wheel over the child', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(target),
        scrollDelta: const Offset(0, 40),
      ),
    );
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('a tooltip right after another one appears immediately', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 40,
          children: [
            RgTooltip(
              message: 'First',
              child: RgPressable(
                onPressed: () {},
                builder: (_, _) =>
                    const SizedBox(key: Key('a'), width: 28, height: 28),
              ),
            ),
            RgTooltip(
              message: 'Second',
              child: RgPressable(
                onPressed: () {},
                builder: (_, _) =>
                    const SizedBox(key: Key('b'), width: 28, height: 28),
              ),
            ),
          ],
        ),
      ),
    );
    final mouse = await mouseOver(tester, find.byKey(const Key('a')));
    await tester.pump(RgTooltip.showDelay);
    expect(find.text('First'), findsOneWidget);
    await mouse.moveTo(tester.getCenter(find.byKey(const Key('b'))));
    await tester.pump();
    expect(find.text('First'), findsNothing);
    expect(find.text('Second'), findsOneWidget);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('after the chain window the delay applies again', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    final mouse = await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump(RgTooltip.chainWindow + const Duration(milliseconds: 1));
    await mouse.moveTo(tester.getCenter(target));
    await tester.pump();
    expect(find.text('Undo'), findsNothing);
    await tester.pump(RgTooltip.showDelay);
    expect(find.text('Undo'), findsOneWidget);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('opens below the child, 8 px away, centered', (tester) async {
    await tester.pumpWidget(overlayApp(host()));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    final child = tester.getRect(target);
    final bubble = tester
        .getRect(find.byType(CustomSingleChildLayout).last)
        .shift(Offset.zero);
    final text = tester.getRect(find.text('Undo'));
    expect(text.top, greaterThan(child.bottom + RgTooltip.gap));
    expect(text.center.dx, closeTo(child.center.dx, 0.5));
    expect(bubble, isNotNull);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('flips above the child near the bottom of the window', (
    tester,
  ) async {
    await tester.pumpWidget(
      overlayApp(host(alignment: Alignment.bottomCenter)),
    );
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    final child = tester.getRect(target);
    expect(
      tester.getRect(find.text('Undo')).bottom,
      lessThan(child.top - RgTooltip.gap + 1),
    );
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('is clamped inside the window horizontally', (tester) async {
    await tester.pumpWidget(
      overlayApp(
        host(
          alignment: Alignment.topLeft,
          message: 'A fairly long tooltip text that wraps',
        ),
      ),
    );
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    final text = tester.getRect(find.textContaining('A fairly'));
    expect(text.left, greaterThanOrEqualTo(RgTooltip.edgeMargin));
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('is at most 240 px wide and two lines', (tester) async {
    await tester.pumpWidget(overlayApp(host(message: 'word ' * 60)));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    final text = find.textContaining('word');
    expect(tester.getSize(text).width, lessThanOrEqualTo(240));
    expect(tester.getSize(text).height, lessThan(2 * 16 + 1));
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('shows a shortcut as key chips for the platform', (tester) async {
    await tester.pumpWidget(overlayApp(host(shortcut: _undo)));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    expect(find.byType(RgShortcut), findsOneWidget);
    expect(find.text('Ctrl'), findsOneWidget);
    expect(find.text('Z'), findsOneWidget);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('the rich form shows a title and a description', (tester) async {
    await tester.pumpWidget(
      overlayApp(
        Align(
          child: RgTooltip.rich(
            title: 'Screening score: 92 of 100',
            description:
                'How resume-reading software is likely to treat this version. Hints, not rules.',
            child: RgPressable(
              onPressed: () {},
              builder: (_, _) =>
                  const SizedBox(key: Key('target'), width: 80, height: 18),
            ),
          ),
        ),
      ),
    );
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    final title = tester.widget<Text>(find.text('Screening score: 92 of 100'));
    expect(title.style!.fontWeight, FontWeight.w600);
    expect(find.textContaining('How resume-reading'), findsOneWidget);
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('the tooltip text is exposed to assistive technology', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(overlayApp(host()));
    expect(tester.getSemantics(find.byType(RgTooltip)).tooltip, 'Undo');
    handle.dispose();
  });

  testWidgets('does not block pointer events on what is under it', (
    tester,
  ) async {
    await tester.pumpWidget(overlayApp(host()));
    await mouseOver(tester, target);
    await tester.pump(RgTooltip.showDelay);
    expect(
      find.ancestor(
        of: find.text('Undo'),
        matching: find.byType(IgnorePointer),
      ),
      findsWidgets,
    );
    await tester.pump(RgTooltip.chainWindow);
  });

  testWidgets('golden: label, label with shortcut and rich forms', (
    tester,
  ) async {
    Widget form(Widget target, Widget bubble) => SizedBox(
      width: 240,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [target, bubble],
      ),
    );
    Widget iconTarget(RgIcons icon) => Container(
      width: 28,
      height: 28,
      decoration: const BoxDecoration(
        color: RgColors.bgHover,
        borderRadius: RgRadii.control,
      ),
      child: Center(child: RgIcon(icon)),
    );
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(48),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 24,
          children: [
            form(
              iconTarget(RgIcons.fit),
              const RgTooltipBubble.plain(
                message: 'Fit the page to the window',
              ),
            ),
            form(
              iconTarget(RgIcons.undo),
              const RgTooltipBubble.plain(
                message: 'Undo',
                shortcut: _undo,
                platform: TargetPlatform.macOS,
              ),
            ),
            form(
              iconTarget(RgIcons.check),
              const RgTooltipBubble.rich(
                title: 'Screening score: 92 of 100',
                description:
                    'How resume-reading software is likely to treat this version. Hints, not rules.',
              ),
            ),
          ],
        ),
      ),
      size: const Size(920, 220),
      name: 'tooltip',
    );
  });

  group('inside a dialog', () {
    Widget dialogWithField(
      TextEditingController text,
      FocusNode field,
      FocusNode button,
    ) {
      return Align(
        alignment: Alignment.topLeft,
        child: RgDialog(
          width: 400,
          title: 'Rename',
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              RgTextField(controller: text, focusNode: field),
              RgTooltip(
                message: 'Undo',
                child: RgPressable(
                  focusNode: button,
                  onPressed: () {},
                  builder: (_, _) =>
                      const SizedBox(key: Key('target'), width: 28, height: 28),
                ),
              ),
            ],
          ),
        ),
      );
    }

    testWidgets('no tooltip appears while a text field has focus', (
      tester,
    ) async {
      final text = TextEditingController();
      final field = FocusNode();
      final button = FocusNode();
      addTearDown(text.dispose);
      addTearDown(field.dispose);
      addTearDown(button.dispose);
      await tester.pumpWidget(overlayApp(dialogWithField(text, field, button)));
      field.requestFocus();
      await tester.pump();
      await mouseOver(tester, target);
      await tester.pump(RgTooltip.showDelay);
      expect(find.text('Undo'), findsNothing);
    });

    testWidgets('tooltips appear when no text field has focus', (tester) async {
      final text = TextEditingController();
      final field = FocusNode();
      final button = FocusNode();
      addTearDown(text.dispose);
      addTearDown(field.dispose);
      addTearDown(button.dispose);
      await tester.pumpWidget(overlayApp(dialogWithField(text, field, button)));
      await mouseOver(tester, target);
      await tester.pump(RgTooltip.showDelay);
      expect(find.text('Undo'), findsOneWidget);
    });
  });

  testWidgets(
    'outside a dialog a tooltip appears while a text field has focus',
    (tester) async {
      final text = TextEditingController();
      final field = FocusNode();
      addTearDown(text.dispose);
      addTearDown(field.dispose);
      await tester.pumpWidget(
        overlayApp(
          Align(
            alignment: Alignment.topLeft,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                RgTextField(controller: text, focusNode: field),
                RgTooltip(
                  message: 'Undo',
                  child: RgPressable(
                    onPressed: () {},
                    builder: (_, _) => const SizedBox(
                      key: Key('target'),
                      width: 28,
                      height: 28,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      );
      field.requestFocus();
      await tester.pump();
      await mouseOver(tester, target);
      await tester.pump(RgTooltip.showDelay);
      expect(find.text('Undo'), findsOneWidget);
    },
  );
}
