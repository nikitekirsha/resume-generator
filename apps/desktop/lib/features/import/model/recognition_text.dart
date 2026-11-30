import 'package:resume_generator/src/bridge/api/import.dart';

/// "1 word" or "70 words".
String _count(int number, String one, String many) =>
    number == 1 ? '1 $one' : '$number $many';

/// The line under the paste box: "70 words · 2 sections and 2 jobs recognized so far".
String recognitionText(RecognitionView found) {
  if (found.words == 0) return 'Paste or type the text of your resume';
  final words = _count(found.words, 'word', 'words');
  if (found.sections == 0 && found.jobs == 0) {
    return '$words · nothing recognized yet';
  }
  final parts = [
    if (found.sections > 0) _count(found.sections, 'section', 'sections'),
    if (found.jobs > 0) _count(found.jobs, 'job', 'jobs'),
  ];
  return '$words · ${parts.join(' and ')} recognized so far';
}
