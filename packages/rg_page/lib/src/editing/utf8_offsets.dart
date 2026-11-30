import 'dart:convert';

/// Conversions between the two kinds of text offsets a page editor meets.
///
/// The core and the scene count UTF-8 bytes; Flutter's text input counts UTF-16 code units.
/// An offset must lie on a character boundary; an offset inside a character rounds down to the
/// start of the character.
abstract final class Utf8Offsets {
  /// The UTF-8 byte offset of UTF-16 index [unit] in [text].
  static int fromUnit(String text, int unit) {
    final end = unit.clamp(0, text.length);
    var bytes = 0;
    var index = 0;
    while (index < end) {
      final code = text.codeUnitAt(index);
      final pair =
          _isHighSurrogate(code) &&
          index + 1 < text.length &&
          _isLowSurrogate(text.codeUnitAt(index + 1));
      if (pair) {
        if (index + 2 > end) break;
        bytes += 4;
        index += 2;
      } else {
        bytes += _width(code);
        index += 1;
      }
    }
    return bytes;
  }

  /// The UTF-16 index of UTF-8 byte offset [byte] in [text].
  static int toUnit(String text, int byte) {
    var bytes = 0;
    var index = 0;
    while (index < text.length) {
      final code = text.codeUnitAt(index);
      final pair =
          _isHighSurrogate(code) &&
          index + 1 < text.length &&
          _isLowSurrogate(text.codeUnitAt(index + 1));
      final width = pair ? 4 : _width(code);
      if (bytes + width > byte) break;
      bytes += width;
      index += pair ? 2 : 1;
    }
    return index;
  }

  /// How many UTF-8 bytes [text] takes.
  static int length(String text) => utf8.encode(text).length;

  static int _width(int code) {
    if (code < 0x80) return 1;
    if (code < 0x800) return 2;
    return 3;
  }

  static bool _isHighSurrogate(int code) => code >= 0xD800 && code <= 0xDBFF;

  static bool _isLowSurrogate(int code) => code >= 0xDC00 && code <= 0xDFFF;
}
