import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'fixtures.dart';

Widget _canvas(Widget page) => Directionality(
  textDirection: TextDirection.ltr,
  child: ColoredBox(
    color: RgColors.bgCanvas,
    child: Center(child: page),
  ),
);

void main() {
  final outlines = loadOutlines();

  for (final theme in ['standard', 'graphite']) {
    testWidgets('The $theme page at zoom 1.0 looks as recorded', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(900, 1230);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final page = loadScene(theme).pages.first;
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: RepaintBoundary(
            key: const ValueKey('canvas'),
            child: _canvas(
              RgPageView(
                page: page,
                outlines: outlines,
                semanticLabel: 'Page 1, $theme',
              ),
            ),
          ),
        ),
      );
      await expectLater(
        find.byKey(const ValueKey('canvas')),
        matchesGoldenFile('goldens/rg_page_view_$theme.png'),
      );
    });
  }

  testWidgets('The page is as large as the paper at the zoom', (tester) async {
    tester.view.physicalSize = const Size(1200, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final page = loadScene('standard').pages.first;
    Future<Size> sizeAt(double zoom) async {
      await tester.pumpWidget(
        _canvas(
          RgPageView(
            page: page,
            outlines: outlines,
            semanticLabel: 'Page',
            zoom: zoom,
          ),
        ),
      );
      return tester.getSize(find.byType(RgPageView));
    }

    final full = await sizeAt(1);
    expect(full.width, closeTo(595.276 * 4 / 3, 1e-6));
    expect(full.height, closeTo(841.89 * 4 / 3, 1e-6));
    final half = await sizeAt(0.5);
    expect(half.width, closeTo(full.width / 2, 1e-6));
  });

  testWidgets('The page is an image labelled by the caller', (tester) async {
    final handle = tester.ensureSemantics();
    final page = loadScene('standard').pages.first;
    await tester.pumpWidget(
      _canvas(
        RgPageView(
          page: page,
          outlines: outlines,
          semanticLabel: 'Page 1 of 1, Standard',
        ),
      ),
    );
    expect(
      tester.getSemantics(find.byType(RgPageView)),
      matchesSemantics(label: 'Page 1 of 1, Standard', isImage: true),
    );
    handle.dispose();
  });

  testWidgets('A new page object is painted in place of the old one', (
    tester,
  ) async {
    final first = loadScene('standard').pages.first;
    final second = loadScene('graphite').pages.first;
    Widget view(ScenePage page) => _canvas(
      RgPageView(page: page, outlines: outlines, semanticLabel: 'Page'),
    );
    await tester.pumpWidget(view(first));
    await tester.pumpWidget(view(second));
    expect(tester.takeException(), isNull);
    expect(find.byType(RgPageView), findsOneWidget);
  });
}
