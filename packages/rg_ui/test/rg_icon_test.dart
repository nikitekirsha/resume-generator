import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

Widget _host(Widget child) => Directionality(
  textDirection: TextDirection.ltr,
  child: Center(child: child),
);

/// The filter an icon of [tone] must apply to its SVG.
ColorFilter _tint(RgIconTone tone) =>
    ColorFilter.mode(tone.color, BlendMode.srcIn);

ColorFilter? _appliedFilter(WidgetTester tester) =>
    tester.widget<SvgPicture>(find.byType(SvgPicture)).colorFilter;

void main() {
  group('RgIcons', () {
    test('every icon points to an existing asset', () {
      for (final icon in RgIcons.values) {
        expect(File(icon.assetPath).existsSync(), isTrue, reason: '$icon');
      }
    });

    test('every asset file has an icon', () {
      final files = Directory('assets/icons').listSync().length;
      expect(RgIcons.values, hasLength(files));
    });

    test('key and mini icons are 12 px, the others 16 px', () {
      expect(RgIcons.keyCommand.designSize, 12);
      expect(RgIcons.miniChevronDown.designSize, 12);
      expect(RgIcons.check.designSize, 16);
    });

    testWidgets('every icon renders at its design size', (tester) async {
      for (final icon in RgIcons.values) {
        await tester.pumpWidget(_host(RgIcon(icon)));
        await tester.pump();
        expect(tester.takeException(), isNull, reason: '$icon');
        expect(
          tester.getSize(find.byType(RgIcon)),
          Size.square(icon.designSize),
        );
      }
    });
  });

  group('RgIcon', () {
    testWidgets('is secondary without a theme', (tester) async {
      await tester.pumpWidget(_host(const RgIcon(RgIcons.check)));
      expect(_appliedFilter(tester), _tint(RgIconTone.secondary));
    });

    testWidgets('takes its color from the nearest RgIconTheme', (tester) async {
      await tester.pumpWidget(
        _host(
          const RgIconTheme(
            tone: RgIconTone.accent,
            child: RgIconTheme(
              tone: RgIconTone.danger,
              child: RgIcon(RgIcons.check),
            ),
          ),
        ),
      );
      expect(_appliedFilter(tester), _tint(RgIconTone.danger));
    });

    testWidgets('an explicit tone overrides the theme', (tester) async {
      await tester.pumpWidget(
        _host(
          const RgIconTheme(
            tone: RgIconTone.accent,
            child: RgIcon(RgIcons.check, tone: RgIconTone.success),
          ),
        ),
      );
      expect(_appliedFilter(tester), _tint(RgIconTone.success));
    });

    testWidgets('follows a change of the theme tone', (tester) async {
      Widget build(RgIconTone tone) =>
          _host(RgIconTheme(tone: tone, child: const RgIcon(RgIcons.check)));
      await tester.pumpWidget(build(RgIconTone.primary));
      await tester.pumpWidget(build(RgIconTone.tertiary));
      expect(_appliedFilter(tester), _tint(RgIconTone.tertiary));
    });

    testWidgets('is hidden from semantics without a label', (tester) async {
      final handle = tester.ensureSemantics();
      await tester.pumpWidget(_host(const RgIcon(RgIcons.check)));
      expect(find.bySemanticsLabel('Done'), findsNothing);
      await tester.pumpWidget(
        _host(const RgIcon(RgIcons.check, semanticLabel: 'Done')),
      );
      expect(find.bySemanticsLabel('Done'), findsOneWidget);
      handle.dispose();
    });

    testWidgets('size overrides the design size', (tester) async {
      await tester.pumpWidget(_host(const RgIcon(RgIcons.check, size: 24)));
      expect(tester.getSize(find.byType(RgIcon)), const Size.square(24));
    });
  });

  group('goldens', () {
    testWidgets('the full icon set in the secondary tone', (tester) async {
      await expectGolden(
        tester,
        Padding(
          padding: const EdgeInsets.all(RgSpacing.x4),
          child: Wrap(
            spacing: RgSpacing.x4,
            runSpacing: RgSpacing.x4,
            children: [
              for (final icon in RgIcons.values)
                SizedBox(
                  width: 96,
                  child: Column(
                    children: [
                      RgIcon(icon, size: 24),
                      const SizedBox(height: RgSpacing.x1),
                      Text(
                        icon.name,
                        textAlign: TextAlign.center,
                        style: RgTextStyles.codeMicro.copyWith(
                          color: RgColors.textTertiary,
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        ),
        size: const Size(800, 640),
        name: 'icons_secondary',
      );
    });
  });
}
