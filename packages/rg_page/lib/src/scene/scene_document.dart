import 'dart:convert';
import 'dart:ui';

import 'scene_format_exception.dart';
import 'scene_item.dart';
import 'scene_json.dart';

/// One page: its size in points and its items in paint order. The origin is the top-left corner
/// and y grows downwards.
final class ScenePage {
  /// A page of [size] points.
  ScenePage({required this.size, required List<SceneItem> items})
    : items = List.unmodifiable(items);

  /// Reads `{size, items}`.
  factory ScenePage.read(SceneJson json) => ScenePage(
    size: json.field('size').size(),
    items: json.field('items').list().map(SceneItem.read).toList(),
  );

  /// Page size in PDF points.
  final Size size;

  /// What is painted, first to last.
  final List<SceneItem> items;
}

/// The laid-out pages of a resume, as `rg_scene::Document` serializes.
///
/// The structure tree (`structure`) is not read yet: painting does not need it. Members this
/// class does not model are ignored.
final class SceneDocument {
  /// A document of [pages].
  SceneDocument({
    required List<ScenePage> pages,
    required this.lang,
    required this.title,
    required this.author,
  }) : pages = List.unmodifiable(pages);

  /// Reads a document from decoded JSON; throws [SceneFormatException] naming the offending
  /// value when the shape is wrong.
  factory SceneDocument.fromJson(Object? json) {
    final root = SceneJson.root(json);
    return SceneDocument(
      pages: root.field('pages').list().map(ScenePage.read).toList(),
      lang: root.field('lang').string(),
      title: root.field('title').string(),
      author: root.field('author').string(),
    );
  }

  /// Reads a document from JSON text; throws [SceneFormatException] also when the text is not
  /// JSON.
  factory SceneDocument.parse(String source) {
    final Object? decoded;
    try {
      decoded = jsonDecode(source);
    } on FormatException catch (error) {
      throw SceneFormatException(r'$', 'not JSON: ${error.message}');
    }
    return SceneDocument.fromJson(decoded);
  }

  /// The pages in order.
  final List<ScenePage> pages;

  /// Language tag of the content (`en`).
  final String lang;

  /// Document title.
  final String title;

  /// Document author.
  final String author;
}
