import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

/// Dates as the date popover shows and types them.
abstract final class DateText {
  /// The English names the core parses typed text with.
  static const List<String> _months = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
  ];

  /// The month names as shown, in the language of the interface.
  static List<String> get _shownMonths => [
    tr('Jan'),
    tr('Feb'),
    tr('Mar'),
    tr('Apr'),
    tr('May'),
    tr('Jun'),
    tr('Jul'),
    tr('Aug'),
    tr('Sep'),
    tr('Oct'),
    tr('Nov'),
    tr('Dec'),
  ];

  /// "Mar 2021" or "2021".
  static String of(PartialDateView date) => date.month == null
      ? '${date.year}'
      : '${_shownMonths[date.month! - 1]} ${date.year}';

  /// What the start field shows: the stored start, or what was typed while it is not a date.
  static String start(EntryDatesView dates) =>
      dates.startDraft?.text ?? (dates.start == null ? '' : of(dates.start!));

  /// What the end field shows: "Present", the stored end, or what was typed.
  static String end(EntryDatesView dates) =>
      dates.endDraft?.text ??
      switch (dates.endKind) {
        DateEndView.none => '',
        DateEndView.present => tr('Present'),
        DateEndView.date => of(dates.end!),
      };

  /// The picker's value for the start.
  static RgDateValue? startValue(EntryDatesView dates) =>
      dates.start == null ? null : _value(dates.start!);

  /// The picker's value for the end.
  static RgDateValue? endValue(EntryDatesView dates) => switch (dates.endKind) {
    DateEndView.none => null,
    DateEndView.present => const RgDateValue.ongoing(),
    DateEndView.date => _value(dates.end!),
  };

  static RgDateValue _value(PartialDateView date) =>
      RgDateValue(year: date.year, month: date.month);

  /// The text the core parses for a picker value; empty clears the date.
  static String typed(RgDateValue? value) {
    if (value == null) return '';
    if (value.ongoing) return 'now';
    return value.month == null
        ? '${value.year}'
        : '${_months[value.month! - 1]} ${value.year}';
  }
}
