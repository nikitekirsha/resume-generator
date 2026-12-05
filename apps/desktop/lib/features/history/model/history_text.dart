import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_ui/rg_ui.dart';

/// A day of the history list with the states kept on it, newest first.
final class HistoryDay {
  /// The states of one day under [label] ("Today", "Yesterday" or a date).
  const HistoryDay({required this.label, required this.states});

  /// The group heading.
  final String label;

  /// The states of the day, newest first.
  final List<SnapshotView> states;
}

/// Words of the version history: groups by day, titles, times and the difference from now.
abstract final class HistoryText {
  static List<String> get _months => [
    tr('January'),
    tr('February'),
    tr('March'),
    tr('April'),
    tr('May'),
    tr('June'),
    tr('July'),
    tr('August'),
    tr('September'),
    tr('October'),
    tr('November'),
    tr('December'),
  ];

  /// When [state] was kept, on this computer's clock.
  static DateTime timeOf(SnapshotView state) =>
      DateTime.fromMillisecondsSinceEpoch(
        state.createdMs,
        isUtc: true,
      ).toLocal();

  /// Groups [states] (newest first) under "Today", "Yesterday" and the date, as of [now].
  static List<HistoryDay> group(List<SnapshotView> states, DateTime now) {
    final days = <HistoryDay>[];
    for (final state in states) {
      final label = dayLabel(timeOf(state), now);
      if (days.isNotEmpty && days.last.label == label) {
        days.last.states.add(state);
      } else {
        days.add(HistoryDay(label: label, states: [state]));
      }
    }
    return days;
  }

  /// "Today", "Yesterday", "November 21" or, in another year, "November 21, 2025".
  static String dayLabel(DateTime time, DateTime now) {
    final apart = _daysApart(time, now);
    if (apart == 0) return tr('Today');
    if (apart == 1) return tr('Yesterday');
    return _date(time, now);
  }

  static int _daysApart(DateTime time, DateTime now) {
    final day = DateTime(time.year, time.month, time.day);
    final today = DateTime(now.year, now.month, now.day);
    return DateTime.utc(
      today.year,
      today.month,
      today.day,
    ).difference(DateTime.utc(day.year, day.month, day.day)).inDays;
  }

  static String _date(DateTime time, DateTime now) {
    final date = tr('{month} {day}', {
      'month': _months[time.month - 1],
      'day': time.day,
    });
    return time.year == now.year
        ? date
        : tr('{date}, {year}', {'date': date, 'year': time.year});
  }

  /// The name of a state: "Before an export", "Saved".
  static String title(SnapshotView state) => switch (state.reason) {
    SnapshotReasonView.beforeExport => tr('Before an export'),
    SnapshotReasonView.agentChanges => tr('Agent changes accepted'),
    SnapshotReasonView.marked => tr('Saved'),
    SnapshotReasonView.beforeRestore => tr('Before restoring a state'),
    SnapshotReasonView.changedElsewhere => tr('Changed in another window'),
  };

  /// The line under the name: "14:36 · PDF, Senior"; "automatic" when the state has no detail.
  static String meta(SnapshotView state) {
    final detail = state.detail;
    return '${clock(timeOf(state))} · ${detail == null || detail.isEmpty ? tr('automatic') : detail}';
  }

  /// "14:36".
  static String clock(DateTime time) =>
      '${time.hour.toString().padLeft(2, '0')}:${time.minute.toString().padLeft(2, '0')}';

  /// How the restore question names a state: "Saved · today 12:10".
  static String quoted(SnapshotView state, DateTime now) {
    final time = timeOf(state);
    final apart = _daysApart(time, now);
    final when = switch (apart) {
      0 => tr('today'),
      1 => tr('yesterday'),
      _ => _date(time, now),
    };
    return tr('"{state} · {when} {time}"', {
      'state': title(state),
      'when': when,
      'time': clock(time),
    });
  }

  /// "Differs from now: 2 bullets, 1 skill"; "Same as now" when nothing differs.
  static String difference(DiffSummaryView summary) {
    final parts = <String>[
      if (summary.bullets > 0)
        trn(summary.bullets, '{count} bullet', '{count} bullets'),
      if (summary.entries > 0)
        trn(summary.entries, '{count} entry', '{count} entries'),
      if (summary.skills > 0)
        trn(summary.skills, '{count} skill', '{count} skills'),
      if (summary.sections > 0)
        trn(summary.sections, '{count} section', '{count} sections'),
      if (summary.texts > 0)
        trn(summary.texts, '{count} text', '{count} texts'),
      if (summary.versions > 0)
        trn(summary.versions, '{count} version', '{count} versions'),
      if (summary.languages > 0)
        trn(summary.languages, '{count} language', '{count} languages'),
    ];
    return parts.isEmpty
        ? tr('Same as now')
        : tr('Differs from now: {parts}', {'parts': parts.join(', ')});
  }
}
