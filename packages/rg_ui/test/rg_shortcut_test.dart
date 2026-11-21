import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

const _redo = RgKeyCombo('Z', command: true, shift: true);

List<String> _described(RgKeyCombo combo, TargetPlatform platform) => [
  for (final face in combo.faces(platform)) face.description,
];

void main() {
  group('RgKeyCombo', () {
    test(
      'macOS shows modifier icons in the order control, option, shift, command',
      () {
        const combo = RgKeyCombo(
          'K',
          command: true,
          shift: true,
          option: true,
          control: true,
        );
        expect(combo.faces(TargetPlatform.macOS), const [
          RgKeyFace.icon(RgIcons.keyControl),
          RgKeyFace.icon(RgIcons.keyOption),
          RgKeyFace.icon(RgIcons.keyShift),
          RgKeyFace.icon(RgIcons.keyCommand),
          RgKeyFace.text('K'),
        ]);
      },
    );

    test('Windows and Linux map command to Ctrl and option to Alt as text', () {
      const combo = RgKeyCombo('F', command: true, option: true);
      for (final platform in [TargetPlatform.windows, TargetPlatform.linux]) {
        expect(combo.faces(platform), const [
          RgKeyFace.text('Ctrl'),
          RgKeyFace.text('Alt'),
          RgKeyFace.text('F'),
        ]);
      }
    });

    test('Windows shows redo as Ctrl, Shift, Z', () {
      expect(_described(_redo, TargetPlatform.windows), ['Ctrl', 'Shift', 'Z']);
    });

    test('control maps to a single Ctrl chip even together with command', () {
      const combo = RgKeyCombo('L', command: true, control: true);
      expect(_described(combo, TargetPlatform.linux), ['Ctrl', 'L']);
    });

    test('Return and Backspace are icons on macOS and text elsewhere', () {
      const enter = RgKeyCombo.special(RgSpecialKey.enter);
      const backspace = RgKeyCombo.special(RgSpecialKey.backspace);
      expect(enter.faces(TargetPlatform.macOS), const [
        RgKeyFace.icon(RgIcons.keyReturn),
      ]);
      expect(backspace.faces(TargetPlatform.macOS), const [
        RgKeyFace.icon(RgIcons.keyBackspace),
      ]);
      expect(enter.faces(TargetPlatform.windows), const [
        RgKeyFace.text('Enter'),
      ]);
      expect(backspace.faces(TargetPlatform.windows), const [
        RgKeyFace.text('Backspace'),
      ]);
    });

    test('arrows are icons on every platform', () {
      const up = RgKeyCombo.special(RgSpecialKey.arrowUp, option: true);
      expect(up.faces(TargetPlatform.windows), const [
        RgKeyFace.text('Alt'),
        RgKeyFace.icon(RgIcons.keyArrowUp),
      ]);
      expect(up.faces(TargetPlatform.macOS), const [
        RgKeyFace.icon(RgIcons.keyOption),
        RgKeyFace.icon(RgIcons.keyArrowUp),
      ]);
    });

    test('the logo key is Command on macOS and the Windows icon elsewhere', () {
      const logo = RgKeyCombo.special(RgSpecialKey.logo);
      expect(logo.faces(TargetPlatform.macOS), const [
        RgKeyFace.icon(RgIcons.keyCommand),
      ]);
      expect(logo.faces(TargetPlatform.windows), const [
        RgKeyFace.icon(RgIcons.keyWin),
      ]);
    });
  });

  group('RgShortcut', () {
    Widget host(Widget child) => Directionality(
      textDirection: TextDirection.ltr,
      child: Center(child: child),
    );

    testWidgets('shows one chip per key', (tester) async {
      await tester.pumpWidget(
        host(const RgShortcut(_redo, platform: TargetPlatform.windows)),
      );
      expect(find.byType(RgKbd), findsNWidgets(3));
      expect(find.text('Ctrl'), findsOneWidget);
      expect(find.text('Shift'), findsOneWidget);
      expect(find.text('Z'), findsOneWidget);
    });

    testWidgets('shows icon chips for modifiers on macOS', (tester) async {
      await tester.pumpWidget(
        host(const RgShortcut(_redo, platform: TargetPlatform.macOS)),
      );
      expect(find.byType(RgKbd), findsNWidgets(3));
      expect(find.text('Ctrl'), findsNothing);
      expect(find.byType(RgIcon), findsNWidgets(2));
    });

    testWidgets('uses the running platform when none is given', (tester) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.windows;
      addTearDown(() => debugDefaultTargetPlatformOverride = null);
      await tester.pumpWidget(host(const RgShortcut(_redo)));
      expect(find.text('Ctrl'), findsOneWidget);
    });

    testWidgets('is described to assistive technology as one phrase', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      await tester.pumpWidget(
        host(const RgShortcut(_redo, platform: TargetPlatform.windows)),
      );
      expect(find.bySemanticsLabel('Ctrl+Shift+Z'), findsOneWidget);
      handle.dispose();
    });
  });

  group('RgKbd', () {
    testWidgets('a single character chip is a square 18 px high', (
      tester,
    ) async {
      await tester.pumpWidget(
        const Directionality(
          textDirection: TextDirection.ltr,
          child: Center(child: RgKbd.text('K')),
        ),
      );
      expect(tester.getSize(find.byType(RgKbd)), const Size(18, 18));
    });

    testWidgets('a long label widens the chip', (tester) async {
      await tester.pumpWidget(
        const Directionality(
          textDirection: TextDirection.ltr,
          child: Center(child: RgKbd.text('Backspace')),
        ),
      );
      expect(tester.getSize(find.byType(RgKbd)).width, greaterThan(40));
    });
  });

  testWidgets('golden: key chips on macOS and Windows', (tester) async {
    Widget row(TargetPlatform platform) => Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 24,
      children: [
        RgShortcut(_redo, platform: platform),
        RgShortcut(const RgKeyCombo('K', command: true), platform: platform),
        RgShortcut(
          const RgKeyCombo.special(RgSpecialKey.enter),
          platform: platform,
        ),
        RgShortcut(
          const RgKeyCombo.special(RgSpecialKey.backspace, command: true),
          platform: platform,
        ),
        RgShortcut(
          const RgKeyCombo.special(RgSpecialKey.arrowUp, option: true),
          platform: platform,
        ),
        RgShortcut(
          const RgKeyCombo.special(RgSpecialKey.logo),
          platform: platform,
        ),
        RgShortcut(
          const RgKeyCombo.special(RgSpecialKey.escape),
          platform: platform,
        ),
      ],
    );
    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 16,
          children: [row(TargetPlatform.macOS), row(TargetPlatform.windows)],
        ),
      ),
      size: const Size(620, 100),
      name: 'kbd',
    );
  });

  group('RgKeyCombo.text', () {
    test('macOS writes modifier glyphs without separators', () {
      const combo = RgKeyCombo('z', command: true, shift: true);
      expect(combo.text(TargetPlatform.macOS), '⇧⌘Z');
    });

    test('Windows and Linux join key names with plus signs', () {
      const combo = RgKeyCombo('z', command: true, shift: true);
      expect(combo.text(TargetPlatform.windows), 'Ctrl+Shift+Z');
      expect(combo.text(TargetPlatform.linux), 'Ctrl+Shift+Z');
    });

    test('special keys use their platform names', () {
      const combo = RgKeyCombo.special(RgSpecialKey.backspace, command: true);
      expect(combo.text(TargetPlatform.macOS), '⌘⌫');
      expect(combo.text(TargetPlatform.windows), 'Ctrl+Backspace');
    });
  });
}
