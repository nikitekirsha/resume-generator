import 'package:rg_page/rg_page.dart';

/// The text fields of a laid-out document in the order a person reads them, which is the order
/// Tab visits them.
abstract final class ReadingOrder {
  /// The field references (`<node id>.<field>`) shown on [scene], each once, in reading order.
  ///
  /// Default titles the core generates and values edited with pickers are left out; a field
  /// that is empty and not being edited has no text on the page and is not listed either.
  static List<String> fields(SceneDocument scene) {
    final seen = <String>{};
    final fields = <String>[];
    for (final page in scene.pages) {
      for (final item in page.items) {
        if (item is! SceneText) continue;
        final source = item.source;
        if (source == null || source.generated) continue;
        if (source.target case SceneFieldTarget(:final field)) {
          if (seen.add(field)) fields.add(field);
        }
      }
    }
    return fields;
  }

  /// The field after [field], or `null` when it is the last.
  static String? after(SceneDocument scene, String field) {
    final all = fields(scene);
    final index = all.indexOf(field);
    return index < 0 || index + 1 >= all.length ? null : all[index + 1];
  }

  /// The field before [field], or `null` when it is the first.
  static String? before(SceneDocument scene, String field) {
    final all = fields(scene);
    final index = all.indexOf(field);
    return index <= 0 ? null : all[index - 1];
  }
}
