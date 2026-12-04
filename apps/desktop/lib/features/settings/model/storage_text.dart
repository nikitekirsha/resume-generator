import 'package:resume_generator/src/bridge/api/storage.dart';

/// "3 resumes · 7 versions · 41 MB · 126 history snapshots": the numbers line of the Storage
/// pane.
String storageNumbersText(StorageStatsView stats) =>
    '${_count(stats.resumes, 'resume')} · ${_count(stats.versions, 'version')} · '
    '${byteSizeText(stats.bytes)} · ${_count(stats.snapshots, 'history snapshot')}';

String _count(int number, String noun) =>
    '$number $noun${number == 1 ? '' : 's'}';

/// [bytes] as the file manager writes sizes: powers of 1000, whole numbers from 10 up.
String byteSizeText(int bytes) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  if (unit == 0) return '$bytes B';
  final text = value >= 10
      ? value.round().toString()
      : value.toStringAsFixed(1);
  return '$text ${units[unit]}';
}

/// "today, 09:12", "yesterday, 09:12" or "Nov 12, 09:12": when the last backup was made.
String lastBackupText(DateTime now, DateTime taken) {
  final time =
      '${taken.hour.toString().padLeft(2, '0')}:${taken.minute.toString().padLeft(2, '0')}';
  final today = DateTime(now.year, now.month, now.day);
  final day = DateTime(taken.year, taken.month, taken.day);
  final days = today.difference(day).inDays;
  if (days == 0) return 'today, $time';
  if (days == 1) return 'yesterday, $time';
  const months = [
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
  return '${months[taken.month - 1]} ${taken.day}, $time';
}

/// What a restore did, for a toast: "Restored 2 resumes and replaced 1".
String restoreSummaryText(RestoreView report) {
  final added = report.added.length;
  final replaced = report.replaced.length;
  final parts = [
    if (added > 0) '$added ${added == 1 ? 'resume' : 'resumes'} added',
    if (replaced > 0)
      '$replaced ${replaced == 1 ? 'resume' : 'resumes'} replaced'
          ' (their earlier state is in the history)',
  ];
  final unreadable = report.unreadable.length;
  final skipped = unreadable == 0
      ? ''
      : ' $unreadable ${unreadable == 1 ? 'file' : 'files'} could not be read.';
  if (parts.isEmpty) {
    return 'The backup holds nothing new.$skipped';
  }
  return 'Restored: ${parts.join(', ')}.$skipped';
}
