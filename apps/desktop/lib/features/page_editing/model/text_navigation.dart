import 'package:characters/characters.dart';
import 'package:flutter/painting.dart';

/// Where the caret goes for the keys that move it by a character or a word, and what a double
/// click selects. Offsets are UTF-16 indices, as in `TextEditingValue`.
abstract final class TextNavigation {
  /// The start of the character before [offset] (a user-perceived character, so an emoji or a
  /// letter with a combining mark moves as one); 0 at the start.
  static int previousCharacter(String text, int offset) {
    var previous = 0;
    for (final boundary in _boundaries(text)) {
      if (boundary >= offset) break;
      previous = boundary;
    }
    return previous;
  }

  /// The end of the character at [offset]; the length of [text] at the end.
  static int nextCharacter(String text, int offset) {
    for (final boundary in _boundaries(text)) {
      if (boundary > offset) return boundary;
    }
    return text.length;
  }

  /// The start of the word before [offset]: spaces are skipped, then the run of letters and
  /// digits (or one punctuation character) before them.
  static int previousWordStart(String text, int offset) {
    var index = offset.clamp(0, text.length);
    while (index > 0 && _isSpace(text, index - 1)) {
      index = previousCharacter(text, index);
    }
    if (index == 0) return 0;
    final word = _isWordCharacter(text, index - 1);
    while (index > 0 &&
        !_isSpace(text, index - 1) &&
        _isWordCharacter(text, index - 1) == word) {
      index = previousCharacter(text, index);
      if (!word) break;
    }
    return index;
  }

  /// The end of the word after [offset]: spaces are skipped, then the run of letters and digits
  /// (or one punctuation character) after them.
  static int nextWordEnd(String text, int offset) {
    var index = offset.clamp(0, text.length);
    while (index < text.length && _isSpace(text, index)) {
      index = nextCharacter(text, index);
    }
    if (index >= text.length) return text.length;
    final word = _isWordCharacter(text, index);
    while (index < text.length &&
        !_isSpace(text, index) &&
        _isWordCharacter(text, index) == word) {
      index = nextCharacter(text, index);
      if (!word) break;
    }
    return index;
  }

  /// The word a double click at [offset] selects: the run of letters and digits around it, or
  /// the run of spaces or the punctuation character it lands on. A click just after a word
  /// selects that word.
  static TextRange wordAt(String text, int offset) {
    if (text.isEmpty) return const TextRange.collapsed(0);
    var index = offset.clamp(0, text.length);
    if (index == text.length) {
      index = previousCharacter(text, index);
    } else if (index > 0 &&
        !_isWordCharacter(text, index) &&
        _isWordCharacter(text, previousCharacter(text, index))) {
      index = previousCharacter(text, index);
    }
    bool same(int at) => _isWordCharacter(text, index)
        ? _isWordCharacter(text, at)
        : _isSpace(text, index) && _isSpace(text, at);
    var start = index;
    while (start > 0 && same(previousCharacter(text, start))) {
      start = previousCharacter(text, start);
    }
    var end = nextCharacter(text, index);
    while (end < text.length && same(end)) {
      end = nextCharacter(text, end);
    }
    return TextRange(start: start, end: end);
  }

  static Iterable<int> _boundaries(String text) sync* {
    var index = 0;
    for (final character in text.characters) {
      index += character.length;
      yield index;
    }
  }

  static final RegExp _word = RegExp(r'[\p{L}\p{N}\p{M}_]', unicode: true);

  /// The character at [index]: one UTF-16 unit, or two for a surrogate pair.
  static String _unitAt(String text, int index) {
    final code = text.codeUnitAt(index);
    final pair = code >= 0xD800 && code <= 0xDBFF && index + 1 < text.length;
    return text.substring(index, pair ? index + 2 : index + 1);
  }

  static bool _isWordCharacter(String text, int index) =>
      _word.hasMatch(_unitAt(text, index));

  static bool _isSpace(String text, int index) =>
      const {' ', '\t', '\u00A0', '\n'}.contains(_unitAt(text, index));
}
