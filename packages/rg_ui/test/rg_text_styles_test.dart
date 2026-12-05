import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

void main() {
  group('RgTextStyles', () {
    test('the group label is 10.5 SemiBold with 0.9 letter spacing', () {
      expect(RgTextStyles.groupLabel.fontSize, 10.5);
      expect(RgTextStyles.groupLabel.fontWeight, FontWeight.w600);
      expect(RgTextStyles.groupLabel.letterSpacing, 0.9);
    });

    test('an automatic line height keeps the natural font height', () {
      expect(RgTextStyles.body.height, isNull);
    });

    test('a percent line height maps to a height multiplier', () {
      expect(RgTextStyles.bodyParagraph.height, 1.45);
    });

    test('interface styles use Inter and code styles use JetBrains Mono', () {
      expect(RgTextStyles.body.fontFamily, 'packages/rg_ui/Inter');
      expect(RgTextStyles.code.fontFamily, 'packages/rg_ui/JetBrains Mono');
    });
  });
}
