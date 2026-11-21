import 'dart:io';

import 'package:rg_page/rg_page.dart';

/// Themes of the generated fixtures (`scene-fixtures` writes one scene per built-in theme).
final List<String> fixtureThemes = [
  for (final file in Directory('test/fixtures').listSync())
    if (file.path.endsWith('.scene.json'))
      file.uri.pathSegments.last.replaceFirst('.scene.json', ''),
]..sort();

/// The scene of a fixture theme.
SceneDocument loadScene(String theme) => SceneDocument.parse(
  File('test/fixtures/$theme.scene.json').readAsStringSync(),
);

/// The glyph outlines of all fixture scenes.
JsonGlyphOutlines loadOutlines() => JsonGlyphOutlines.parse(
  File('test/fixtures/glyphs.json').readAsStringSync(),
);
