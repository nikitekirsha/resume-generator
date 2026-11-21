import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

void main() {
  group('generated semantic colors', () {
    test('match the design values', () {
      expect(RgColors.bgWindow, const Color(0xFF101014));
      expect(RgColors.accentDefault, const Color(0xFF7C66F0));
      expect(RgColors.textPrimary, const Color(0xFFF1F1F5));
      expect(RgColors.borderSubtle, const Color(0xFF2A2A32));
      expect(RgColors.statusDanger, const Color(0xFFE5645C));
    });

    test('the scrim keeps its 60% alpha', () {
      expect(RgColors.overlayScrim, const Color(0x99000000));
    });
  });

  group('icon tones', () {
    test('resolve to the semantic colors they alias', () {
      expect(RgIconTone.secondary.color, RgColors.textSecondary);
      expect(RgIconTone.onAccent.color, RgColors.textOnAccent);
      expect(RgIconTone.danger.color, RgColors.statusDanger);
      expect(RgIconTone.disabled.color, RgColors.textDisabled);
    });

    test('cover the nine modes of the design', () {
      expect(RgIconTone.values, hasLength(9));
    });
  });
}
