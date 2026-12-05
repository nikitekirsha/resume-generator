import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';

import 'fixtures.dart';

Map<String, Object?> _page(List<Object?> items) => {
  'size': {'width': 100.0, 'height': 50.0},
  'items': items,
};

Map<String, Object?> _document(List<Object?> pages) => {
  'pages': pages,
  'lang': 'en',
  'title': 'T',
  'author': 'A',
};

void main() {
  test('Fixtures cover every built-in theme', () {
    expect(fixtureThemes, hasLength(greaterThanOrEqualTo(10)));
    expect(fixtureThemes, containsAll(['standard', 'graphite']));
  });

  for (final theme in fixtureThemes) {
    test('The $theme scene parses with one A4 page and painted items', () {
      final document = loadScene(theme);
      expect(document.pages, isNotEmpty);
      expect(document.pages.first.size.width, closeTo(595.276, 1e-3));
      expect(document.pages.first.size.height, closeTo(841.89, 1e-3));
      final items = document.pages.first.items;
      expect(items.whereType<SceneText>(), isNotEmpty);
      expect(items.whereType<SceneLink>(), isNotEmpty);
    });
  }

  test('A text run keeps its glyphs, color and source as data', () {
    final document = loadScene('standard');
    final name = document.pages.first.items.whereType<SceneText>().firstWhere(
      (run) => run.text == 'Alex Morgan',
    );
    expect(name.glyphs, hasLength(11));
    expect(name.glyphs.first.cluster, const SceneByteRange(0, 1));
    expect(name.color.a, 1);
    final target = name.source!.target;
    expect(target, isA<SceneFieldTarget>());
    expect((target as SceneFieldTarget).field, 'header.name');
    expect(name.source!.generated, isFalse);
  });

  test('A run is a placeholder only when its source says so', () {
    final document = loadScene('standard');
    final runs = document.pages.first.items.whereType<SceneText>();
    expect(runs.any((run) => run.source?.placeholder ?? false), isFalse);
  });

  test('Colors read as #RRGGBB and #RRGGBBAA', () {
    SceneRectItem rect(String fill) =>
        SceneDocument.fromJson(
              _document([
                _page([
                  {
                    'type': 'rect',
                    'rect': {'x': 0, 'y': 0, 'width': 1, 'height': 1},
                    'radius': 0,
                    'fill': fill,
                    'stroke': null,
                  },
                ]),
              ]),
            ).pages.single.items.single
            as SceneRectItem;

    expect(rect('#176B73').fill!.toARGB32(), 0xFF176B73);
    expect(rect('#176B7380').fill!.toARGB32(), 0x80176B73);
  });

  test('A stroke reads its dash pattern', () {
    final document = SceneDocument.fromJson(
      _document([
        _page([
          {
            'type': 'line',
            'from': {'x': 0, 'y': 1},
            'to': {'x': 10, 'y': 1},
            'stroke': {
              'width': 1.0,
              'color': '#000000',
              'dash': [2.0, 3.0],
            },
          },
        ]),
      ]),
    );
    final line = document.pages.single.items.single as SceneLine;
    expect(line.stroke.dashOn, 2);
    expect(line.stroke.dashOff, 3);
    expect(line.stroke.isDashed, isTrue);
  });

  group('Malformed scenes are refused with the path of the problem', () {
    void expectError(Object? json, Matcher message) {
      expect(
        () => SceneDocument.fromJson(json),
        throwsA(
          isA<SceneFormatException>().having(
            (error) => error.toString(),
            'message',
            message,
          ),
        ),
      );
    }

    test('text that is not JSON', () {
      expect(
        () => SceneDocument.parse('{"pages": '),
        throwsA(
          isA<SceneFormatException>().having(
            (error) => error.message,
            'message',
            startsWith('not JSON'),
          ),
        ),
      );
    });

    test('a document that is not an object', () {
      expectError(
        [],
        contains(r'Invalid scene at $: expected an object, found an array'),
      );
    });

    test('a missing member', () {
      expectError({'pages': <Object?>[]}, contains(r'$: missing "lang"'));
    });

    test('a page size that is not positive', () {
      expectError(
        _document([
          {
            'size': {'width': 0, 'height': 50},
            'items': <Object?>[],
          },
        ]),
        contains(r'$.pages[0].size.width: expected a positive number'),
      );
    });

    test('an unknown item type', () {
      expectError(
        _document([
          _page([
            {'type': 'circle'},
          ]),
        ]),
        contains(r'$.pages[0].items[0].type: unknown item type "circle"'),
      );
    });

    test('a color that is not hex', () {
      expectError(
        _document([
          _page([
            {
              'type': 'rect',
              'rect': {'x': 0, 'y': 0, 'width': 1, 'height': 1},
              'radius': 0,
              'fill': 'red',
              'stroke': null,
            },
          ]),
        ]),
        contains(
          r'$.pages[0].items[0].fill: expected a #RRGGBB or #RRGGBBAA color, found "red"',
        ),
      );
    });

    test('a glyph id outside the font range', () {
      final text = jsonDecode(
        jsonEncode({
          'type': 'text',
          'font': 0,
          'size': 10,
          'color': '#000000',
          'origin': {'x': 0, 'y': 10},
          'ascent': 8,
          'descent': 2,
          'text': 'a',
          'glyphs': [
            {
              'id': 70000,
              'x': 0,
              'dy': 0,
              'advance': 5,
              'cluster': {'start': 0, 'end': 1},
            },
          ],
          'source': null,
        }),
      );
      expectError(
        _document([
          _page([text]),
        ]),
        contains(
          r'$.pages[0].items[0].glyphs[0].id: expected an integer from 0 to 65535, found 70000',
        ),
      );
    });

    test('a dash that is not a pair', () {
      expectError(
        _document([
          _page([
            {
              'type': 'line',
              'from': {'x': 0, 'y': 0},
              'to': {'x': 1, 'y': 0},
              'stroke': {
                'width': 1,
                'color': '#000000',
                'dash': [1],
              },
            },
          ]),
        ]),
        contains(r'.stroke.dash: expected [on, off], found 1 values'),
      );
    });

    test('glyph outlines with an unknown operation', () {
      expect(
        () => JsonGlyphOutlines.fromJson({
          'fonts': {
            '0': {
              'units_per_em': 1000,
              'glyphs': {
                '3': [
                  ['X', 1, 2],
                ],
              },
            },
          },
        }),
        throwsA(
          isA<SceneFormatException>().having(
            (error) => error.toString(),
            'message',
            contains(r'$.fonts.0.glyphs.3[0][0]: unknown operation "X"'),
          ),
        ),
      );
    });
  });
}
