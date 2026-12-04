import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/overlay_app.dart';
import 'support/pump_component.dart';

void main() {
  late List<String> activated;
  late int closed;

  setUp(() {
    activated = [];
    closed = 0;
  });

  Widget menu({
    TargetPlatform platform = TargetPlatform.macOS,
    bool disableSecond = false,
  }) {
    return Align(
      alignment: Alignment.topLeft,
      child: RgMenu(
        onClose: () => closed++,
        children: [
          RgMenuItem(
            icon: RgIcons.pencil,
            label: 'Open',
            onPressed: () => activated.add('Open'),
          ),
          RgMenuItem(
            icon: RgIcons.copy,
            label: 'Duplicate',
            shortcut: const RgKeyCombo('d', command: true),
            platform: platform,
            onPressed: disableSecond ? null : () => activated.add('Duplicate'),
          ),
          const RgMenuSeparator(),
          RgMenuItem(
            icon: RgIcons.trash,
            label: 'Move to Trash',
            kind: RgMenuItemKind.danger,
            onPressed: () => activated.add('Trash'),
          ),
        ],
      ),
    );
  }

  group('RgMenuItem', () {
    testWidgets('a click activates the item', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      await tester.tap(find.text('Open'));
      expect(activated, ['Open']);
    });

    testWidgets('a disabled item ignores clicks', (tester) async {
      await tester.pumpWidget(overlayApp(menu(disableSecond: true)));
      await tester.tap(find.text('Duplicate'));
      expect(activated, isEmpty);
    });

    testWidgets('the shortcut is shown only when given', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      expect(find.text('⌘D'), findsOneWidget);
      expect(find.text('⌘K'), findsNothing);
    });

    testWidgets('the shortcut uses Windows and Linux key names there', (
      tester,
    ) async {
      await tester.pumpWidget(
        overlayApp(menu(platform: TargetPlatform.windows)),
      );
      expect(find.text('Ctrl+D'), findsOneWidget);
    });

    testWidgets('is a button with its label for assistive technology', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      await tester.pumpWidget(overlayApp(menu()));
      expect(
        tester.getSemantics(find.text('Open')),
        matchesSemantics(
          label: 'Open',
          isButton: true,
          isEnabled: true,
          hasEnabledState: true,
          isFocusable: true,
          hasTapAction: true,
          hasFocusAction: true,
        ),
      );
      handle.dispose();
    });

    testWidgets('has a 28 px high row', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      expect(tester.getSize(find.byType(RgMenuItem).first).height, 28);
    });
  });

  group('RgMenu', () {
    testWidgets('Arrow Down moves the highlight and Return activates', (
      tester,
    ) async {
      await tester.pumpWidget(overlayApp(menu()));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(activated, ['Duplicate']);
    });

    testWidgets('opens with the first item highlighted', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(activated, ['Open']);
    });

    testWidgets('Arrow Up moves the highlight back', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(activated, ['Duplicate']);
    });

    testWidgets('keyboard navigation skips disabled items', (tester) async {
      await tester.pumpWidget(overlayApp(menu(disableSecond: true)));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(activated, ['Trash']);
    });

    testWidgets('Escape calls onClose', (tester) async {
      await tester.pumpWidget(overlayApp(menu()));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      expect(closed, 1);
    });

    testWidgets('the panel has the popover border radius and padding', (
      tester,
    ) async {
      await tester.pumpWidget(overlayApp(menu()));
      final panel = tester.widget<DecoratedBox>(
        find
            .descendant(
              of: find.byType(RgMenu),
              matching: find.byType(DecoratedBox),
            )
            .first,
      );
      final decoration = panel.decoration as BoxDecoration;
      expect(decoration.borderRadius, RgRadii.popover);
      expect(decoration.color, RgColors.bgRaised);
      expect(decoration.boxShadow, RgShadows.popover);
    });
  });

  testWidgets('golden: menu panel with items, shortcuts, danger and disabled', (
    tester,
  ) async {
    await expectOverlayGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Align(
          alignment: Alignment.topLeft,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 24,
            children: [
              SizedBox(
                width: 230,
                child: RgMenu(
                  autofocus: false,
                  children: [
                    RgMenuItem(
                      icon: RgIcons.pencil,
                      label: 'Open',
                      shortcut: const RgKeyCombo.special(RgSpecialKey.enter),
                      platform: TargetPlatform.macOS,
                      onPressed: () {},
                    ),
                    RgMenuItem(
                      icon: RgIcons.copy,
                      label: 'Duplicate',
                      shortcut: const RgKeyCombo('d', command: true),
                      platform: TargetPlatform.macOS,
                      onPressed: () {},
                    ),
                    const RgMenuItem(
                      icon: RgIcons.download,
                      label: 'Export PDF…',
                      onPressed: null,
                    ),
                    const RgMenuSeparator(),
                    RgMenuItem(
                      icon: RgIcons.trash,
                      label: 'Move to Trash',
                      shortcut: const RgKeyCombo.special(
                        RgSpecialKey.backspace,
                        command: true,
                      ),
                      platform: TargetPlatform.macOS,
                      kind: RgMenuItemKind.danger,
                      onPressed: () {},
                    ),
                  ],
                ),
              ),
              SizedBox(
                width: 140,
                child: RgMenu(
                  autofocus: false,
                  children: [
                    RgMenuItem(label: 'Hovered row', onPressed: () {}),
                    RgMenuItem(label: 'Plain row', onPressed: () {}),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
      size: const Size(560, 200),
      name: 'menu',
      prepare: () async {
        final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
        addTearDown(mouse.removePointer);
        await mouse.addPointer(location: Offset.zero);
        await mouse.moveTo(tester.getCenter(find.text('Hovered row')));
      },
    );
  });

  testWidgets('a menu taller than its room scrolls instead of overflowing', (
    tester,
  ) async {
    await pumpComponent(
      tester,
      SizedBox(
        height: 120,
        child: RgMenu(
          autofocus: false,
          width: 200,
          children: [
            for (var i = 0; i < 20; i++)
              RgMenuItem(label: 'Item $i', onPressed: () {}),
          ],
        ),
      ),
    );
    expect(tester.takeException(), isNull);
    expect(find.text('Item 19').hitTestable(), findsNothing);
    await tester.drag(find.byType(RgMenu), const Offset(0, -2000));
    await tester.pump();
    expect(find.text('Item 19').hitTestable(), findsOneWidget);
  });
}
