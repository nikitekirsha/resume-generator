import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

Widget _overlay({
  Rect? block,
  List<Rect> selection = const [],
  List<Rect> composing = const [],
  Rect? caret,
  bool blink = false,
  double scale = 2,
}) => Directionality(
  textDirection: TextDirection.ltr,
  child: Center(
    child: SizedBox(
      width: 400,
      height: 300,
      child: RgTextOverlay(
        scale: scale,
        block: block,
        selection: selection,
        composing: composing,
        caret: caret,
        blink: blink,
      ),
    ),
  ),
);

RenderObject _painted(WidgetTester tester) => tester.renderObject(
  find.descendant(
    of: find.byType(RgTextOverlay),
    matching: find.byType(CustomPaint),
  ),
);

void main() {
  testWidgets('the caret is a 1.5 px accent bar centered on its x', (
    tester,
  ) async {
    await tester.pumpWidget(_overlay(caret: const Rect.fromLTWH(10, 20, 0, 8)));
    expect(
      _painted(tester),
      paints..rect(
        rect: const Rect.fromLTWH(20 - 0.75, 40, 1.5, 16),
        color: RgColors.borderFocus,
      ),
    );
  });

  testWidgets('a selection is the accent color at 35 % over each line', (
    tester,
  ) async {
    await tester.pumpWidget(
      _overlay(
        selection: const [
          Rect.fromLTWH(10, 20, 30, 8),
          Rect.fromLTWH(10, 30, 15, 8),
        ],
      ),
    );
    final color = RgColors.borderFocus.withValues(
      alpha: RgTextOverlay.selectionOpacity,
    );
    expect(
      _painted(tester),
      paints
        ..rect(rect: const Rect.fromLTWH(20, 40, 60, 16), color: color)
        ..rect(rect: const Rect.fromLTWH(20, 60, 30, 16), color: color),
    );
  });

  testWidgets('composing text is underlined along the bottom of its line', (
    tester,
  ) async {
    await tester.pumpWidget(
      _overlay(composing: const [Rect.fromLTWH(10, 20, 30, 8)]),
    );
    expect(
      _painted(tester),
      paints..rect(
        rect: const Rect.fromLTWH(
          20,
          56 - RgTextOverlay.composingThickness,
          60,
          RgTextOverlay.composingThickness,
        ),
        color: RgColors.borderFocus,
      ),
    );
  });

  testWidgets('the active block has a tinted fill and an accent outline', (
    tester,
  ) async {
    await tester.pumpWidget(
      _overlay(block: const Rect.fromLTWH(5, 5, 100, 10)),
    );
    expect(
      _painted(tester),
      paints
        ..rrect(
          color: RgColors.borderFocus.withValues(
            alpha: RgTextOverlay.blockFillOpacity,
          ),
        )
        ..rrect(color: RgColors.borderFocus),
    );
  });

  testWidgets('nothing is drawn without rectangles', (tester) async {
    await tester.pumpWidget(_overlay());
    expect(_painted(tester), isNot(paints..rect()));
    expect(_painted(tester), isNot(paints..rrect()));
  });

  testWidgets('the caret blinks and is solid again after it moves', (
    tester,
  ) async {
    const first = Rect.fromLTWH(10, 20, 0, 8);
    await tester.pumpWidget(_overlay(caret: first, blink: true));
    expect(_painted(tester), paints..rect());

    await tester.pump(RgTextOverlay.blinkHalfPeriod);
    expect(_painted(tester), isNot(paints..rect()));

    await tester.pump(RgTextOverlay.blinkHalfPeriod);
    expect(_painted(tester), paints..rect());

    await tester.pump(RgTextOverlay.blinkHalfPeriod);
    expect(_painted(tester), isNot(paints..rect()));
    await tester.pumpWidget(
      _overlay(caret: const Rect.fromLTWH(30, 20, 0, 8), blink: true),
    );
    expect(_painted(tester), paints..rect());

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('the overlay passes pointer events through', (tester) async {
    var taps = 0;
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => taps++,
            child: const Stack(
              children: [
                SizedBox(width: 100, height: 100),
                Positioned.fill(
                  child: RgTextOverlay(
                    scale: 1,
                    caret: Rect.fromLTWH(1, 1, 0, 5),
                    blink: false,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await tester.tapAt(tester.getCenter(find.byType(RgTextOverlay)));
    expect(taps, 1);
  });
}
