import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

void main() {
  Widget banner({
    RgBannerKind kind = RgBannerKind.info,
    VoidCallback? onAction,
    VoidCallback? onClose,
  }) {
    return Align(
      alignment: Alignment.topLeft,
      child: SizedBox(
        width: 760,
        child: RgBanner(
          kind: kind,
          message: 'Could not save.',
          actionLabel: onAction == null ? null : 'Retry',
          onAction: onAction,
          onClose: onClose,
        ),
      ),
    );
  }

  Future<void> pump(WidgetTester tester, Widget child) => tester.pumpWidget(
    Directionality(textDirection: TextDirection.ltr, child: child),
  );

  testWidgets('is 40 px high and as wide as its parent', (tester) async {
    await pump(tester, banner());
    expect(tester.getSize(find.byType(RgBanner)), const Size(760, 40));
  });

  testWidgets('the action button calls onAction', (tester) async {
    var retried = 0;
    await pump(tester, banner(onAction: () => retried++));
    await tester.tap(find.text('Retry'));
    expect(retried, 1);
  });

  testWidgets('the close button calls onClose', (tester) async {
    var closed = 0;
    await pump(tester, banner(onClose: () => closed++));
    await tester.tap(find.bySemanticsLabel('Close'));
    expect(closed, 1);
  });

  testWidgets('has no close button unless onClose is set', (tester) async {
    await pump(tester, banner(onAction: () {}));
    expect(find.byType(RgIconButton), findsNothing);
  });

  testWidgets('the update banner has a primary action', (tester) async {
    await pump(tester, banner(kind: RgBannerKind.update, onAction: () {}));
    expect(
      tester.widget<RgButton>(find.byType(RgButton)).kind,
      RgButtonKind.primary,
    );
  });

  testWidgets('other banners have a secondary action', (tester) async {
    await pump(tester, banner(kind: RgBannerKind.error, onAction: () {}));
    expect(
      tester.widget<RgButton>(find.byType(RgButton)).kind,
      RgButtonKind.secondary,
    );
  });

  testWidgets('golden: info, warning, error and update', (tester) async {
    Widget row(
      RgBannerKind kind,
      String message,
      String action, {
      VoidCallback? onClose,
    }) {
      return RgBanner(
        kind: kind,
        message: message,
        actionLabel: action,
        onAction: () {},
        onClose: onClose,
      );
    }

    await expectGolden(
      tester,
      Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          spacing: 14,
          children: [
            row(
              RgBannerKind.info,
              'This section is not in the version “Startup”. It can be shown '
                  'again in What’s included.',
              'Show',
            ),
            row(
              RgBannerKind.warning,
              '3 texts are not translated to German: “Summary”, '
                  '“Northwind Logistics”, “Skills”',
              'Review',
            ),
            row(
              RgBannerKind.error,
              'Could not save. Your changes are still on the page.',
              'Retry',
            ),
            row(
              RgBannerKind.update,
              'Resume Generator 1.1 is ready. It installs when you restart.',
              'Restart',
              onClose: () {},
            ),
          ],
        ),
      ),
      size: const Size(808, 250),
      name: 'banner',
    );
  });
}
