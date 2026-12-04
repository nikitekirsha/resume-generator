import 'dart:io';

import 'package:path/path.dart' as p;

/// [path] as the interface shows it: on macOS and Linux the user's home folder is written as `~`;
/// Windows has no such convention, so its paths are shown whole.
String displayPath(String path, {String? home, bool? windows}) {
  if (windows ?? Platform.isWindows) return path;
  final root = home ?? Platform.environment['HOME'];
  if (root == null || root.isEmpty) return path;
  if (path == root) return '~';
  return p.isWithin(root, path) ? '~/${p.relative(path, from: root)}' : path;
}
