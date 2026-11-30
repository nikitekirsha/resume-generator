import 'package:flutter/painting.dart';
import 'package:rg_ui/rg_ui.dart';

/// How a screening score reads, for the score of the Check tab and the pill of the status bar.
///
/// The design shows a good score (92, success) and a poor one (54, danger) and gives no limits.
/// The core's score caps at 60 minus 3 per error and loses at most 35 points for hints, so a
/// version without errors never scores below 65 and one with errors never reaches 60. That
/// makes 60 the line between "export blocked" (danger) and "export possible"; 80 is the
/// design's good score from which only a few hints remain (success), the 60 to 79 between
/// them is a warning.
abstract final class ScreeningScore {
  /// Scores from this one up are good.
  static const int good = 80;

  /// Scores from this one up are fair.
  static const int fair = 60;

  /// The status color of [score].
  static Color color(int score) => score >= good
      ? RgColors.statusSuccess
      : score >= fair
      ? RgColors.statusWarning
      : RgColors.statusDanger;

  /// The badge kind of [score].
  static RgBadgeKind badge(int score) => score >= good
      ? RgBadgeKind.success
      : score >= fair
      ? RgBadgeKind.warning
      : RgBadgeKind.danger;
}
