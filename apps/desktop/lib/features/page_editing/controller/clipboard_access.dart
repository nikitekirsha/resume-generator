import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Plain text on the system clipboard.
abstract interface class ClipboardAccess {
  /// The text on the clipboard, or `null` when there is none.
  Future<String?> readText();

  /// Puts [text] on the clipboard.
  Future<void> writeText(String text);
}

/// The system clipboard.
final class SystemClipboard implements ClipboardAccess {
  /// The clipboard of the platform.
  const SystemClipboard();

  @override
  Future<String?> readText() async =>
      (await Clipboard.getData(Clipboard.kTextPlain))?.text;

  @override
  Future<void> writeText(String text) =>
      Clipboard.setData(ClipboardData(text: text));
}

/// Where copy, cut and paste go; tests replace it with a clipboard in memory.
final clipboardProvider = Provider<ClipboardAccess>(
  (ref) => const SystemClipboard(),
);
