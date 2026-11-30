import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/page_editing/model/text_navigation.dart';

void main() {
  group('characters', () {
    test('move by a user-perceived character, not by code unit', () {
      const text = 'a😀éb';
      expect(TextNavigation.nextCharacter(text, 0), 1);
      expect(TextNavigation.nextCharacter(text, 1), 3, reason: 'the emoji');
      expect(
        TextNavigation.nextCharacter(text, 3),
        5,
        reason: 'e and its accent',
      );
      expect(TextNavigation.previousCharacter(text, 5), 3);
      expect(TextNavigation.previousCharacter(text, 3), 1);
      expect(TextNavigation.previousCharacter(text, 0), 0);
      expect(TextNavigation.nextCharacter(text, text.length), text.length);
    });
  });

  group('words', () {
    const text = 'Cut costs, by-half  now';

    test('the end of the word after the caret', () {
      expect(TextNavigation.nextWordEnd(text, 0), 3);
      expect(TextNavigation.nextWordEnd(text, 3), 9, reason: 'skips the space');
      expect(
        TextNavigation.nextWordEnd(text, 9),
        10,
        reason: 'one punctuation mark',
      );
      expect(TextNavigation.nextWordEnd(text, 10), 13);
      expect(TextNavigation.nextWordEnd(text, text.length), text.length);
    });

    test('the start of the word before the caret', () {
      expect(TextNavigation.previousWordStart(text, text.length), 20);
      expect(
        TextNavigation.previousWordStart(text, 20),
        14,
        reason: 'skips the spaces',
      );
      expect(TextNavigation.previousWordStart(text, 12), 11);
      expect(TextNavigation.previousWordStart(text, 4), 0);
      expect(TextNavigation.previousWordStart(text, 0), 0);
    });

    test(
      'a double click selects the word, the spaces or the mark under it',
      () {
        expect(
          TextNavigation.wordAt(text, 6),
          const TextRange(start: 4, end: 9),
        );
        expect(
          TextNavigation.wordAt(text, 9),
          const TextRange(start: 4, end: 9),
          reason: 'just after a word',
        );
        expect(
          TextNavigation.wordAt(text, 10),
          const TextRange(start: 10, end: 11),
          reason: 'the space',
        );
        expect(
          TextNavigation.wordAt(text, 19),
          const TextRange(start: 18, end: 20),
          reason: 'the run of spaces',
        );
        expect(
          TextNavigation.wordAt(text, text.length),
          const TextRange(start: 20, end: 23),
        );
        expect(TextNavigation.wordAt('', 0), const TextRange.collapsed(0));
      },
    );

    test('letters of other scripts and digits are word characters', () {
      expect(
        TextNavigation.wordAt('Привет мир 42', 2),
        const TextRange(start: 0, end: 6),
      );
      expect(
        TextNavigation.wordAt('Привет мир 42', 12),
        const TextRange(start: 11, end: 13),
      );
    });
  });
}
