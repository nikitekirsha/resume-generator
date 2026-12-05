import 'package:rg_ui/rg_ui.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';

/// "3 resumes · 7 versions · 41 MB · 126 history snapshots": the numbers line of the Storage
/// pane.
String storageNumbersText(StorageStatsView stats) => [
  trn(stats.resumes, '{count} resume', '{count} resumes'),
  trn(stats.versions, '{count} version', '{count} versions'),
  byteSizeText(stats.bytes),
  trn(stats.snapshots, '{count} history snapshot', '{count} history snapshots'),
].join(' · ');

/// [bytes] as the file manager writes sizes: powers of 1000, whole numbers from 10 up.
String byteSizeText(int bytes) {
  final units = [tr('B'), tr('KB'), tr('MB'), tr('GB'), tr('TB')];
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  if (unit == 0) return '$bytes ${units[0]}';
  final text = value >= 10
      ? value.round().toString()
      : value.toStringAsFixed(1);
  return '$text ${units[unit]}';
}

/// "today, 09:12", "yesterday, 09:12" or "Nov 12, 09:12": when the last backup was made.
String lastBackupText(DateTime now, DateTime taken) {
  final time = clockText(taken);
  return switch (daysBefore(now, taken)) {
    0 => tr('today, {time}', {'time': time}),
    1 => tr('yesterday, {time}', {'time': time}),
    _ => tr('{date}, {time}', {'date': monthDayText(taken), 'time': time}),
  };
}

/// "09:12".
String clockText(DateTime time) =>
    '${time.hour.toString().padLeft(2, '0')}:${time.minute.toString().padLeft(2, '0')}';

/// How many calendar days [then] is before [now]: 0 today, 1 yesterday.
int daysBefore(DateTime now, DateTime then) => DateTime(
  now.year,
  now.month,
  now.day,
).difference(DateTime(then.year, then.month, then.day)).inDays;

/// "Nov 12".
String monthDayText(DateTime date) {
  final months = [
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
  return tr('{month} {day}', {
    'month': months[date.month - 1],
    'day': date.day,
  });
}

/// What a restore did, for a toast: "Restored 2 resumes and replaced 1".
String restoreSummaryText(RestoreView report) {
  final added = report.added.length;
  final replaced = report.replaced.length;
  final parts = [
    if (added > 0) trn(added, '{count} resume added', '{count} resumes added'),
    if (replaced > 0)
      trn(
        replaced,
        '{count} resume replaced (their earlier state is in the history)',
        '{count} resumes replaced (their earlier state is in the history)',
      ),
  ];
  final unreadable = report.unreadable.length;
  final skipped = unreadable == 0
      ? ''
      : ' ${trn(unreadable, '{count} file could not be read.', '{count} files could not be read.')}';
  if (parts.isEmpty) return '${tr('The backup holds nothing new.')}$skipped';
  return '${tr('Restored: {parts}.', {'parts': parts.join(', ')})}$skipped';
}
