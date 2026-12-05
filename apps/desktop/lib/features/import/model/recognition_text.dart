import 'package:rg_ui/rg_ui.dart';
import 'package:resume_generator/src/bridge/api/import.dart';

/// The line under the paste box: "70 words · 2 sections and 2 jobs recognized so far".
String recognitionText(RecognitionView found) {
  if (found.words == 0) return tr('Paste or type the text of your resume');
  final words = trn(found.words, '{count} word', '{count} words');
  if (found.sections == 0 && found.jobs == 0) {
    return tr('{words} · nothing recognized yet', {'words': words});
  }
  final sections = trn(found.sections, '{count} section', '{count} sections');
  final jobs = trn(found.jobs, '{count} job', '{count} jobs');
  final parts = found.sections == 0
      ? jobs
      : found.jobs == 0
      ? sections
      : tr('{sections} and {jobs}', {'sections': sections, 'jobs': jobs});
  return tr('{words} · {parts} recognized so far', {
    'words': words,
    'parts': parts,
  });
}
