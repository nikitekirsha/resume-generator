import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/golden.dart';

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

  group('goldens', () {
    testWidgets('the foundations sheet of text styles', (tester) async {
      final styles = <String, TextStyle>{
        'screenTitle': RgTextStyles.screenTitle,
        'heading': RgTextStyles.heading,
        'dialogTitle': RgTextStyles.dialogTitle,
        'emptyStateTitle': RgTextStyles.emptyStateTitle,
        'cardTitle': RgTextStyles.cardTitle,
        'bannerTitle': RgTextStyles.bannerTitle,
        'scoreValue': RgTextStyles.scoreValue,
        'body': RgTextStyles.body,
        'bodyStrong': RgTextStyles.bodyStrong,
        'bodyLarge': RgTextStyles.bodyLarge,
        'commandInput': RgTextStyles.commandInput,
        'small': RgTextStyles.small,
        'smallStrong': RgTextStyles.smallStrong,
        'hint': RgTextStyles.hint,
        'meta': RgTextStyles.meta,
        'caption': RgTextStyles.caption,
        'captionStrong': RgTextStyles.captionStrong,
        'tag': RgTextStyles.tag,
        'groupLabel': RgTextStyles.groupLabel,
        'sectionLabel': RgTextStyles.sectionLabel,
        'code': RgTextStyles.code,
        'codeMeta': RgTextStyles.codeMeta,
        'codeSmall': RgTextStyles.codeSmall,
        'codeStrong': RgTextStyles.codeStrong,
        'codeMicro': RgTextStyles.codeMicro,
      };
      await expectGolden(
        tester,
        Padding(
          padding: const EdgeInsets.all(RgSpacing.x6),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final MapEntry(key: name, value: style) in styles.entries)
                Padding(
                  padding: const EdgeInsets.only(bottom: RgSpacing.x2),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.baseline,
                    textBaseline: TextBaseline.alphabetic,
                    children: [
                      SizedBox(
                        width: 160,
                        child: Text(
                          name,
                          style: RgTextStyles.codeMicro.copyWith(
                            color: RgColors.textTertiary,
                          ),
                        ),
                      ),
                      Text(
                        name.startsWith('group') || name.startsWith('section')
                            ? 'RESUME VERSIONS'
                            : 'Senior Data Engineer 0123',
                        style: style.copyWith(color: RgColors.textPrimary),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        ),
        size: const Size(720, 700),
        name: 'foundations_text_styles',
      );
    });
  });
}
