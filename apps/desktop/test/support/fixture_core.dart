import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:resume_generator/src/bridge/api/glyphs.dart';

import 'fake_resume_core.dart';

/// The repository's recorded scene and glyphs (`packages/rg_page/test/fixtures`) for tests that
/// need a real-looking page.
abstract final class PageFixture {
  static const String _folder = '../../packages/rg_page/test/fixtures';

  /// The scene JSON the Rust layout wrote for the sample resume in [theme].
  static String scene([String theme = 'standard']) =>
      File('$_folder/$theme.scene.json').readAsStringSync();

  /// The id of the node that owns the first run whose text is [text] in [theme]'s scene.
  static String nodeOfRun(String text, [String theme = 'standard']) {
    final parsed = jsonDecode(scene(theme)) as Map<String, Object?>;
    for (final page in parsed['pages']! as List) {
      for (final item in (page as Map)['items'] as List) {
        final run = item as Map;
        if (run['type'] == 'text' && run['text'] == text) {
          final target = (run['source'] as Map)['target'] as Map;
          return (target['field'] as String).split('.').first;
        }
      }
    }
    throw StateError('no run "$text" in the $theme fixture');
  }

  /// Serves the outlines of the recorded glyphs the way the core does.
  static Future<List<GlyphOutline>> outlines(
    List<GlyphRequest> requests,
  ) async {
    final fonts =
        (jsonDecode(File('$_folder/glyphs.json').readAsStringSync())
                as Map<String, Object?>)['fonts']!
            as Map<String, Object?>;
    return [for (final request in requests) _outline(fonts, request)];
  }

  static GlyphOutline _outline(
    Map<String, Object?> fonts,
    GlyphRequest request,
  ) {
    final font = fonts['${request.fontId}'] as Map<String, Object?>?;
    final operations =
        ((font?['glyphs'] as Map<String, Object?>?)?['${request.glyphId}']
            as List?) ??
        const [];
    final verbs = <int>[];
    final points = <double>[];
    for (final operation in operations) {
      final op = operation as List;
      switch (op.first as String) {
        case 'M':
          verbs.add(0);
        case 'L':
          verbs.add(1);
        case 'Q':
          verbs.add(2);
        case 'C':
          verbs.add(3);
        case 'Z':
          verbs.add(4);
      }
      points.addAll(op.skip(1).map((value) => (value as num).toDouble()));
    }
    return GlyphOutline(
      fontId: request.fontId,
      glyphId: request.glyphId,
      unitsPerEm: (font?['units_per_em'] as num?)?.toInt() ?? 1000,
      verbs: Uint8List.fromList(verbs),
      points: Float32List.fromList(points),
    );
  }
}

/// A fake core that shows the recorded page of the sample resume.
FakeResumeCore fixtureCore({FakeCoreSession? session}) => FakeResumeCore(
  session: session ?? FakeCoreSession(sceneJson: PageFixture.scene()),
  outlineSource: PageFixture.outlines,
);
