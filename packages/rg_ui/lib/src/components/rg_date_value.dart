import 'package:flutter/foundation.dart';

/// A date of a resume entry: a year with an optional month, or "ongoing".
///
/// A value with a [year] and no [month] is a year-only date. An ongoing value
/// has neither: the entry has no end yet.
@immutable
class RgDateValue {
  /// A date in [year], in [month] (1 to 12) when given.
  const RgDateValue({required int this.year, this.month})
    : assert(month == null || (month >= 1 && month <= 12)),
      ongoing = false;

  /// An entry that has no end date yet.
  const RgDateValue.ongoing() : year = null, month = null, ongoing = true;

  /// The year, or null when [ongoing].
  final int? year;

  /// The month from 1 (January) to 12, or null for a year-only or ongoing
  /// date.
  final int? month;

  /// Whether the entry is still going on.
  final bool ongoing;

  /// Whether the date has a year but no month.
  bool get yearOnly => !ongoing && month == null;

  @override
  bool operator ==(Object other) =>
      other is RgDateValue &&
      other.year == year &&
      other.month == month &&
      other.ongoing == ongoing;

  @override
  int get hashCode => Object.hash(year, month, ongoing);

  @override
  String toString() => ongoing
      ? 'RgDateValue.ongoing()'
      : 'RgDateValue(year: $year, month: $month)';
}
