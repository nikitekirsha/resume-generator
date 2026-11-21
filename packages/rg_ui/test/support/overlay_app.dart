import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

/// Wraps [child] in the ancestors overlay components need: text direction,
/// media query and an [Overlay] that fills the window.
Widget overlayApp(Widget child) {
  return Directionality(
    textDirection: TextDirection.ltr,
    child: MediaQuery(
      data: const MediaQueryData(),
      child: Overlay(initialEntries: [OverlayEntry(builder: (_) => child)]),
    ),
  );
}

/// Like `expectGolden`, for components that open overlays (selects, menus,
/// tooltips). [prepare] runs after the first pump, for example to open a menu.
Future<void> expectOverlayGolden(
  WidgetTester tester,
  Widget child, {
  required Size size,
  required String name,
  Future<void> Function()? prepare,
}) async {
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final boundary = GlobalKey();
  await tester.pumpWidget(
    Directionality(
      textDirection: TextDirection.ltr,
      child: MediaQuery(
        data: MediaQueryData(size: size),
        child: RepaintBoundary(
          key: boundary,
          child: ColoredBox(
            color: RgColors.bgWindow,
            child: Overlay(
              initialEntries: [OverlayEntry(builder: (_) => child)],
            ),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  if (prepare != null) {
    await prepare();
    await tester.pumpAndSettle();
  }
  await expectLater(
    find.byKey(boundary),
    matchesGoldenFile('goldens/$name.png'),
  );
}
