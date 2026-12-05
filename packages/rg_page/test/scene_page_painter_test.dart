import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';

import 'fixtures.dart';
import 'render.dart';

class _NoGlyphs implements GlyphOutlineSource {
  int asked = 0;

  @override
  int unitsPerEm(int fontId) => 1000;

  @override
  Path? outline(int fontId, int glyphId) {
    asked++;
    return Path()..addRect(const Rect.fromLTWH(0, 0, 500, 700));
  }
}

ScenePage _page(List<SceneItem> items) =>
    ScenePage(size: const Size(100, 40), items: items);

int _red(Pixels p, int x, int y) => p.rgba[(y * p.width + x) * 4];

bool _isInk(Pixels p, int x, int y) => _red(p, x, y) < 128;

void main() {
  final outlines = loadOutlines();

  testWidgets('A dashed line paints dashes with gaps between them', (
    tester,
  ) async {
    final pixels = await paintPage(
      tester,
      _page([
        const SceneLine(
          from: Offset(0, 10),
          to: Offset(100, 10),
          stroke: SceneStroke(
            width: 2,
            color: Color(0xFF000000),
            dashOn: 10,
            dashOff: 10,
          ),
        ),
      ]),
      outlines,
      scale: 1,
    );
    // Dashes cover 0-10, 20-30, ...; sample the middle of each.
    for (var x = 5; x < 100; x += 20) {
      expect(_isInk(pixels, x, 10), isTrue, reason: 'dash at $x');
    }
    for (var x = 15; x < 100; x += 20) {
      expect(_isInk(pixels, x, 10), isFalse, reason: 'gap at $x');
    }
  });

  testWidgets('A solid line paints without gaps', (tester) async {
    final pixels = await paintPage(
      tester,
      _page([
        const SceneLine(
          from: Offset(0, 10),
          to: Offset(100, 10),
          stroke: SceneStroke(width: 2, color: Color(0xFF000000)),
        ),
      ]),
      outlines,
      scale: 1,
    );
    for (var x = 0; x < 100; x += 5) {
      expect(_isInk(pixels, x, 10), isTrue, reason: 'ink at $x');
    }
  });

  testWidgets('A stroked rectangle draws its outline inside its bounds', (
    tester,
  ) async {
    final pixels = await paintPage(
      tester,
      _page([
        const SceneRectItem(
          rect: Rect.fromLTWH(10, 10, 40, 20),
          radius: 0,
          stroke: SceneStroke(width: 4, color: Color(0xFF000000)),
        ),
      ]),
      outlines,
      scale: 1,
    );
    expect(_isInk(pixels, 10, 20), isTrue);
    expect(_isInk(pixels, 13, 20), isTrue);
    expect(_isInk(pixels, 9, 20), isFalse);
    expect(_isInk(pixels, 20, 20), isFalse);
  });

  testWidgets('A link paints nothing', (tester) async {
    final pixels = await paintPage(
      tester,
      _page([
        const SceneLink(rect: Rect.fromLTWH(0, 0, 100, 40), url: 'https://x.y'),
      ]),
      outlines,
      scale: 1,
    );
    expect(pixels.rgba.every((byte) => byte == 255), isTrue);
  });

  testWidgets('A glyph is placed at its x and the baseline, y up', (
    tester,
  ) async {
    final source = _NoGlyphs();
    final pixels = await paintPage(
      tester,
      _page([
        SceneText(
          font: 0,
          size: 10,
          color: const Color(0xFF000000),
          origin: const Offset(5, 30),
          ascent: 8,
          descent: 2,
          text: 'a',
          glyphs: const [
            SceneGlyph(
              id: 7,
              x: 20,
              dy: 0,
              advance: 5,
              cluster: SceneByteRange(0, 1),
            ),
          ],
        ),
      ]),
      source,
      scale: 1,
    );
    // The box is 500 by 700 units at 10 pt per 1000 units: 5 by 7 pt above the baseline.
    expect(_isInk(pixels, 22, 26), isTrue);
    expect(_isInk(pixels, 22, 22), isFalse);
    expect(_isInk(pixels, 22, 31), isFalse);
    expect(_isInk(pixels, 18, 26), isFalse);
    expect(_isInk(pixels, 27, 26), isFalse);
  });

  test('A painter asks the source once per glyph however often it paints', () {
    final source = _NoGlyphs();
    SceneGlyph glyph(double x) => SceneGlyph(
      id: 7,
      x: x,
      dy: 0,
      advance: 5,
      cluster: const SceneByteRange(0, 1),
    );
    final run = SceneText(
      font: 0,
      size: 10,
      color: const Color(0xFF000000),
      origin: const Offset(0, 20),
      ascent: 8,
      descent: 2,
      text: 'aaa',
      glyphs: [glyph(0), glyph(5), glyph(10)],
    );
    final painter = ScenePagePainter(page: _page([run]), outlines: source);
    for (var i = 0; i < 3; i++) {
      final recorder = PictureRecorder();
      painter.paint(Canvas(recorder), const Size(100, 40));
      recorder.endRecording().dispose();
    }
    painter.dispose();
    expect(source.asked, 1);
  });

  test('A painter repaints for another page but not for the same one', () {
    final source = _NoGlyphs();
    final page = _page(const []);
    final painter = ScenePagePainter(page: page, outlines: source);
    expect(
      painter.shouldRepaint(ScenePagePainter(page: page, outlines: source)),
      isFalse,
    );
    expect(painter.shouldRepaint(painter.withPage(_page(const []))), isTrue);
    painter.dispose();
  });

  testWidgets(
    'The hint of an empty field is painted in the tertiary text color',
    (tester) async {
      SceneText run({required bool placeholder}) => SceneText(
        font: 0,
        size: 10,
        color: const Color(0xFF000000),
        origin: const Offset(5, 30),
        ascent: 8,
        descent: 2,
        text: 'a',
        glyphs: const [
          SceneGlyph(
            id: 7,
            x: 20,
            dy: 0,
            advance: 5,
            cluster: SceneByteRange(0, 1),
          ),
        ],
        source: SceneTextSource(
          target: const SceneFieldTarget('header.name'),
          range: const SceneByteRange(0, 0),
          generated: false,
          placeholder: placeholder,
        ),
      );
      Future<Pixels> paint(SceneText run) =>
          paintPage(tester, _page([run]), _NoGlyphs(), scale: 1);
      final text = await paint(run(placeholder: false));
      final hint = await paint(run(placeholder: true));
      // A glyph is a 5 by 7 rectangle above the baseline at x 20.
      expect(_red(text, 21, 25), 0);
      expect(_red(hint, 21, 25), greaterThan(60));
    },
  );
}
