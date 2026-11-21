/// A scene JSON document that does not have the shape `rg_scene` writes.
class SceneFormatException implements Exception {
  /// An error [message] about the value at [path] (`$.pages[0].items[3].color`).
  const SceneFormatException(this.path, this.message);

  /// Where in the document the problem is; `$` is the root.
  final String path;

  /// What is wrong there.
  final String message;

  @override
  String toString() => 'Invalid scene at $path: $message';
}
