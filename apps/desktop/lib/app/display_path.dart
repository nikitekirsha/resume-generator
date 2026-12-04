import 'dart:io';

import 'package:path/path.dart' as p;

/// [path] as the interface shows it: the user's home folder written as `~`.
String displayPath(String path, {String? home}) {
  final root =
      home ??
      Platform.environment['HOME'] ??
      Platform.environment['USERPROFILE'];
  if (root == null || root.isEmpty) return path;
  if (path == root) return '~';
  return p.isWithin(root, path) ? '~/${p.relative(path, from: root)}' : path;
}
