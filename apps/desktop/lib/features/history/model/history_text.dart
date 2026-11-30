import 'package:resume_generator/src/bridge/api/versions.dart';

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
  static const List<String> _months = [
    'January',
    'February',
    'March',
    'April',
    'May',
    'June',
    'July',
    'August',
    'September',
    'October',
    'November',
    'December',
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
    final day = DateTime(time.year, time.month, time.day);
    final today = DateTime(now.year, now.month, now.day);
    final apart = DateTime.utc(
      today.year,
      today.month,
      today.day,
    ).difference(DateTime.utc(day.year, day.month, day.day)).inDays;
    if (apart == 0) return 'Today';
    if (apart == 1) return 'Yesterday';
    final date = '${_months[time.month - 1]} ${time.day}';
    return time.year == now.year ? date : '$date, ${time.year}';
  }

  /// The name of a state: "Before an export", "Saved".
  static String title(SnapshotView state) => switch (state.reason) {
    SnapshotReasonView.beforeExport => 'Before an export',
    SnapshotReasonView.agentChanges => 'Agent changes accepted',
    SnapshotReasonView.marked => 'Saved',
    SnapshotReasonView.beforeRestore => 'Before restoring a state',
    SnapshotReasonView.changedElsewhere => 'Changed in another window',
  };

  /// The line under the name: "14:36 · PDF, Senior"; "automatic" when the state has no detail.
  static String meta(SnapshotView state) {
    final detail = state.detail;
    return '${clock(timeOf(state))} · ${detail == null || detail.isEmpty ? 'automatic' : detail}';
  }

  /// "14:36".
  static String clock(DateTime time) =>
      '${time.hour.toString().padLeft(2, '0')}:${time.minute.toString().padLeft(2, '0')}';

  /// How the restore question names a state: “Saved · today 12:10”.
  static String quoted(SnapshotView state, DateTime now) {
    final time = timeOf(state);
    final day = dayLabel(time, now);
    final when = day == 'Today' || day == 'Yesterday' ? day.toLowerCase() : day;
    return '“${title(state)} · $when ${clock(time)}”';
  }

  /// "Differs from now: 2 bullets, 1 skill"; "Same as now" when nothing differs.
  static String difference(DiffSummaryView summary) {
    final parts = <String>[
      _count(summary.bullets, 'bullet', 'bullets'),
      _count(summary.entries, 'entry', 'entries'),
      _count(summary.skills, 'skill', 'skills'),
      _count(summary.sections, 'section', 'sections'),
      _count(summary.texts, 'text', 'texts'),
      _count(summary.versions, 'version', 'versions'),
      _count(summary.languages, 'language', 'languages'),
    ].where((part) => part.isNotEmpty).toList();
    return parts.isEmpty
        ? 'Same as now'
        : 'Differs from now: ${parts.join(', ')}';
  }

  static String _count(int n, String one, String many) =>
      n == 0 ? '' : '$n ${n == 1 ? one : many}';
}
