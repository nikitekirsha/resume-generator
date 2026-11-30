import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;

/// Shows a file in the system's file manager.
typedef FileRevealer = Future<void> Function(String path);

/// Reveals a file in Finder, Explorer or the folder's default application. Tests override it.
final fileRevealerProvider = Provider<FileRevealer>(
  (ref) => (path) async {
    if (Platform.isMacOS) {
      await Process.run('open', ['-R', path]);
    } else if (Platform.isWindows) {
      await Process.run('explorer', ['/select,', path]);
    } else {
      await Process.run('xdg-open', [p.dirname(path)]);
    }
  },
);

/// What "show the file in the file manager" says on this platform: "Show in Finder", "Show in
/// Explorer" or "Show in folder".
String get revealLabel {
  if (Platform.isMacOS) return 'Show in Finder';
  if (Platform.isWindows) return 'Show in Explorer';
  return 'Show in folder';
}
