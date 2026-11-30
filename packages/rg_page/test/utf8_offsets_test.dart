import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';

void main() {
  group('Utf8Offsets', () {
    const text = 'aé€😀b';

    test('count one, two, three and four bytes for the characters', () {
      expect(Utf8Offsets.fromUnit(text, 0), 0);
      expect(Utf8Offsets.fromUnit(text, 1), 1);
      expect(Utf8Offsets.fromUnit(text, 2), 3);
      expect(Utf8Offsets.fromUnit(text, 3), 6);
      expect(Utf8Offsets.fromUnit(text, 5), 10);
      expect(Utf8Offsets.fromUnit(text, 6), 11);
      expect(Utf8Offsets.length(text), 11);
    });

    test('map back to the same indices on character boundaries', () {
      for (final unit in [0, 1, 2, 3, 5, 6]) {
        expect(
          Utf8Offsets.toUnit(text, Utf8Offsets.fromUnit(text, unit)),
          unit,
        );
      }
    });

    test('round an offset inside a character down to its start', () {
      expect(Utf8Offsets.toUnit(text, 2), 1, reason: 'inside é');
      expect(Utf8Offsets.toUnit(text, 8), 3, reason: 'inside the emoji');
      expect(Utf8Offsets.fromUnit(text, 4), 6, reason: 'between surrogates');
    });

    test('clamp offsets outside the text', () {
      expect(Utf8Offsets.fromUnit(text, 99), 11);
      expect(Utf8Offsets.fromUnit(text, -4), 0);
      expect(Utf8Offsets.toUnit(text, 99), text.length);
    });
  });
}
