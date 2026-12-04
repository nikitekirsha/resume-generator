import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// A new empty data folder in the system's temporary folder, removed after the test.
///
/// The core may still be finishing a background write (a thumbnail, the library state) when
/// the test ends, so a folder that cannot be removed yet is left to the system's cleanup
/// rather than failing the test.
Directory temporaryDataFolder(String prefix) {
  final folder = Directory.systemTemp.createTempSync(prefix);
  addTearDown(() {
    try {
      folder.deleteSync(recursive: true);
    } on FileSystemException {
      // Left to the system's cleanup of temporary files.
    }
  });
  return folder;
}

/// The file of the only resume in [folder]: not the store's index, not the library state and
/// not a hidden file.
File onlyResumeFile(Directory folder) =>
    folder.listSync().whereType<File>().where((file) {
      final name = file.uri.pathSegments.last;
      return name.endsWith('.json') &&
          !name.startsWith('.') &&
          name != 'index.json' &&
          name != 'library.json';
    }).single;
