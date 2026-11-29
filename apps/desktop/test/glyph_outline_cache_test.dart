import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/src/bridge/api/glyphs.dart';
import 'package:rg_page/rg_page.dart';

import 'support/fake_resume_core.dart';

void main() {
  final scene = SceneDocument.parse(sampleSceneJson());

  GlyphOutline outlineOf(GlyphRequest request, {List<int>? verbs}) =>
      GlyphOutline(
        fontId: request.fontId,
        glyphId: request.glyphId,
        unitsPerEm: 2048,
        verbs: Uint8List.fromList(verbs ?? [0, 1, 2, 3, 4]),
        points: Float32List.fromList([
          ...[0, 0],
          ...[10, 0],
          ...[10, 10, 5, 12],
          ...[1, 2, 3, 4, 5, 6],
        ]),
      );

  test('prepare asks the core once for each glyph of the scene', () async {
    final batches = <List<GlyphRequest>>[];
    final cache = GlyphOutlineCache((requests) async {
      batches.add(requests);
      return requests.map(outlineOf).toList();
    });

    await cache.prepare(scene);
    await cache.prepare(scene);

    expect(batches, hasLength(1));
    expect(
      batches.single.map((request) => (request.fontId, request.glyphId)),
      unorderedEquals([(6, 1), (6, 2), (6, 3)]),
    );
  });

  test('units per em and paths are served after prepare', () async {
    final cache = GlyphOutlineCache(
      (requests) async => requests.map(outlineOf).toList(),
    );
    await cache.prepare(scene);

    expect(cache.unitsPerEm(6), 2048);
    expect(cache.outline(6, 1), isNotNull);
    expect(cache.outline(6, 1)!.getBounds().isEmpty, isFalse);
  });

  test('an unknown font has no units and no outline', () async {
    final cache = GlyphOutlineCache((requests) async => const []);
    await cache.prepare(scene);

    expect(cache.unitsPerEm(6), 0);
    expect(cache.outline(6, 1), isNull);
  });

  test('a glyph without contours has no outline', () async {
    final cache = GlyphOutlineCache(
      (requests) async => requests
          .map(
            (request) => GlyphOutline(
              fontId: request.fontId,
              glyphId: request.glyphId,
              unitsPerEm: 1000,
              verbs: Uint8List(0),
              points: Float32List(0),
            ),
          )
          .toList(),
    );
    await cache.prepare(scene);

    expect(cache.unitsPerEm(6), 1000);
    expect(cache.outline(6, 2), isNull);
  });

  test('a large scene is fetched in batches of at most 512 glyphs', () async {
    final sizes = <int>[];
    final cache = GlyphOutlineCache((requests) async {
      sizes.add(requests.length);
      return requests.map(outlineOf).toList();
    });
    final big = SceneDocument.parse(sampleSceneJson(glyphCount: 1200));

    await cache.prepare(big);

    expect(sizes, [512, 512, 176]);
  });
}
