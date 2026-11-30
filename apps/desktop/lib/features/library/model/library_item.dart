import 'package:resume_generator/src/bridge/api/library.dart';

/// What opening a card does.
enum LibraryItemKind {
  /// A resume that can be opened in the editor.
  resume,

  /// An import that waits for its review.
  pendingImport,

  /// A file that cannot be opened; it can be shown in the file manager and, when its id is
  /// known, moved to the trash.
  damaged,

  /// A pending import whose files are damaged; it can only be discarded.
  damagedImport,
}

/// The kind of [entry].
LibraryItemKind kindOf(LibraryEntry entry) {
  if (entry.pendingImport) {
    return entry.damaged
        ? LibraryItemKind.damagedImport
        : LibraryItemKind.pendingImport;
  }
  return entry.damaged ? LibraryItemKind.damaged : LibraryItemKind.resume;
}

/// A key that tells one card from another: the id, or the file name of a damaged file whose id
/// is unknown.
String keyOf(LibraryEntry entry) => entry.id ?? entry.file;
