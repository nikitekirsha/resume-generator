import 'package:rg_ui/rg_ui.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/library.dart';

/// The month names of "12 Nov".
List<String> get _months => [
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

/// What a resume was read from, as the library says it: "PDF", "LinkedIn data".
String sourceName(ImportSourceKindView source) => switch (source) {
  ImportSourceKindView.pdf => 'PDF',
  ImportSourceKindView.docx => 'DOCX',
  ImportSourceKindView.linkedInZip => tr('LinkedIn data'),
  ImportSourceKindView.text => tr('text'),
  ImportSourceKindView.json => tr('a JSON backup'),
};

/// "1 version" or "3 versions".
String versionCount(int count) =>
    trn(count, '{count} version', '{count} versions');

/// When a resume was last saved, as a card says it: "Edited today", "Edited yesterday", then the
/// date alone, "12 Nov", and for another year "12 Nov 2025". [now] is the current local time.
String editedWhen(DateTime modified, DateTime now) {
  final day = DateTime(modified.year, modified.month, modified.day);
  final today = DateTime(now.year, now.month, now.day);
  final days = today.difference(day).inDays;
  if (days == 0) return tr('Edited today');
  if (days == 1) return tr('Edited yesterday');
  final month = _months[modified.month - 1];
  return modified.year == now.year
      ? tr('{day} {month}', {'day': modified.day, 'month': month})
      : tr('{day} {month} {year}', {
          'day': modified.day,
          'month': month,
          'year': modified.year,
        });
}

/// The line under a card's title: "3 versions · Edited today", "2 versions · 12 Nov", "Imported from PDF · needs
/// review" for a pending import, "Can't be opened" for a damaged file.
String resumeMeta(LibraryEntry entry, DateTime now) {
  if (entry.damaged) return tr("Can't be opened");
  if (entry.pendingImport) {
    final source = entry.source;
    return source == null
        ? tr('Needs review')
        : tr('Imported from {source} · needs review', {
            'source': sourceName(source),
          });
  }
  final modified = DateTime.fromMillisecondsSinceEpoch(entry.modifiedUnixMs);
  return '${versionCount(entry.versions.length)} · ${editedWhen(modified, now)}';
}

/// The versions of a resume as a card's tooltip lists them: "Senior, Startup".
String versionNames(LibraryEntry entry) =>
    entry.versions.map((version) => version.name).join(', ');
