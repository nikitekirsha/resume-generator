import 'package:flutter/painting.dart';

const String _package = 'rg_ui';
const String _inter = 'Inter';
const String _mono = 'JetBrains Mono';

/// Base text styles of the design system.
///
/// Inter is the interface font and JetBrains Mono is for keys, paths and code.
/// Styles carry no color; components apply one from `RgColors`. A line height
/// of `auto` in the design is the font's natural height (`height: null`); a
/// percent line height maps to `height: percent / 100`.
abstract final class RgTextStyles {
  RgTextStyles._();

  // Titles

  /// Screen title: Inter 22 Bold, letter spacing -0.3.
  static const TextStyle screenTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 22,
    fontWeight: FontWeight.w700,
    letterSpacing: -0.3,
  );

  /// Wizard and review heading: Inter 20 Bold, letter spacing -0.2.
  static const TextStyle heading = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 20,
    fontWeight: FontWeight.w700,
    letterSpacing: -0.2,
  );

  /// Dialog title: Inter 16 SemiBold.
  static const TextStyle dialogTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 16,
    fontWeight: FontWeight.w600,
  );

  /// Title of an empty state or drop zone: Inter 17 SemiBold.
  static const TextStyle emptyStateTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 17,
    fontWeight: FontWeight.w600,
  );

  /// Title of a notice that fills a region (no resumes, no results): Inter 18 SemiBold.
  static const TextStyle noticeTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 18,
    fontWeight: FontWeight.w600,
  );

  /// Card or headline title: Inter 14 SemiBold.
  static const TextStyle cardTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 14,
    fontWeight: FontWeight.w600,
  );

  /// Title of a banner or notice: Inter 13.5 SemiBold.
  static const TextStyle bannerTitle = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13.5,
    fontWeight: FontWeight.w600,
  );

  /// Large score number: Inter 36 Bold, letter spacing -1.
  static const TextStyle scoreValue = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 36,
    fontWeight: FontWeight.w700,
    letterSpacing: -1.0,
  );

  // Body

  /// Body: Inter 13 Regular, the base size of every control. Labels of menu items and tabs.
  static const TextStyle body = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13,
    fontWeight: FontWeight.w400,
  );

  /// Strong body: Inter 13 SemiBold. Active tabs and outline rows.
  static const TextStyle bodyStrong = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13,
    fontWeight: FontWeight.w600,
  );

  /// Large body: Inter 13.5 Regular. Descriptions in cards.
  static const TextStyle bodyLarge = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13.5,
    fontWeight: FontWeight.w400,
  );

  /// Multi-line body: Inter 13 Regular, line height 145%.
  static const TextStyle bodyParagraph = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13,
    fontWeight: FontWeight.w400,
    height: 1.45,
  );

  /// Multi-line large body: Inter 13.5 Regular, line height 145%.
  static const TextStyle bodyLargeParagraph = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 13.5,
    fontWeight: FontWeight.w400,
    height: 1.45,
  );

  /// Command palette query: Inter 15 Regular.
  static const TextStyle commandInput = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 15,
    fontWeight: FontWeight.w400,
  );

  // Secondary text

  /// Small: Inter 12 Regular. Tooltips and hints; tertiary or secondary color.
  static const TextStyle small = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 12,
    fontWeight: FontWeight.w400,
  );

  /// Small strong: Inter 12 SemiBold. Entry titles in lists.
  static const TextStyle smallStrong = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 12,
    fontWeight: FontWeight.w600,
  );

  /// Multi-line small: Inter 12 Regular, line height 140%.
  static const TextStyle smallParagraph = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 12,
    fontWeight: FontWeight.w400,
    height: 1.4,
  );

  /// Hint: Inter 12.5 Regular. Descriptions under settings.
  static const TextStyle hint = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 12.5,
    fontWeight: FontWeight.w400,
  );

  /// Meta: Inter 11.5 Regular. Status and page information.
  static const TextStyle meta = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 11.5,
    fontWeight: FontWeight.w400,
  );

  /// Multi-line meta: Inter 11.5 Regular, line height 145%.
  static const TextStyle metaParagraph = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 11.5,
    fontWeight: FontWeight.w400,
    height: 1.45,
  );

  /// Caption: Inter 11 Regular. Shortcut labels.
  static const TextStyle caption = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 11,
    fontWeight: FontWeight.w400,
  );

  /// Caption strong: Inter 11 SemiBold. Badge labels.
  static const TextStyle captionStrong = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 11,
    fontWeight: FontWeight.w600,
  );

  /// Tag: Inter 10.5 Regular. Tag and chip labels.
  static const TextStyle tag = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 10.5,
    fontWeight: FontWeight.w400,
  );

  /// Group label: Inter 10.5 SemiBold, letter spacing +0.9. Set in uppercase by the caller.
  static const TextStyle groupLabel = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 10.5,
    fontWeight: FontWeight.w600,
    letterSpacing: 0.9,
  );

  /// Section label: Inter 11 SemiBold, letter spacing +0.8. Set in uppercase by the caller.
  static const TextStyle sectionLabel = TextStyle(
    package: _package,
    fontFamily: _inter,
    fontSize: 11,
    fontWeight: FontWeight.w600,
    letterSpacing: 0.8,
  );

  // Code

  /// Code: JetBrains Mono 12 Regular. Paths and shortcuts in dialogs.
  static const TextStyle code = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 12,
    fontWeight: FontWeight.w400,
  );

  /// Multi-line code: JetBrains Mono 12 Regular, line height 155%.
  static const TextStyle codeParagraph = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 12,
    fontWeight: FontWeight.w400,
    height: 1.55,
  );

  /// Code meta: JetBrains Mono 11.5 Regular. Notes next to code.
  static const TextStyle codeMeta = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 11.5,
    fontWeight: FontWeight.w400,
  );

  /// Small code: JetBrains Mono 11 Regular. Shortcuts, keys.
  static const TextStyle codeSmall = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 11,
    fontWeight: FontWeight.w400,
  );

  /// Strong code: JetBrains Mono 11 Bold. Language chips.
  static const TextStyle codeStrong = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 11,
    fontWeight: FontWeight.w700,
  );

  /// Micro code: JetBrains Mono 10 Regular. Token names.
  static const TextStyle codeMicro = TextStyle(
    package: _package,
    fontFamily: _mono,
    fontSize: 10,
    fontWeight: FontWeight.w400,
  );
}
