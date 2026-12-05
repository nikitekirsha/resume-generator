import 'package:rg_ui/rg_ui.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

/// "Experience", "Education": what a section's row in the review is called.
String sectionLabel(SectionKindView kind) => switch (kind) {
  SectionKindView.summary => tr('Summary'),
  SectionKindView.experience => tr('Experience'),
  SectionKindView.education => tr('Education'),
  SectionKindView.skills => tr('Skills'),
  SectionKindView.languages => tr('Languages'),
  SectionKindView.projects => tr('Projects'),
  SectionKindView.certifications => tr('Certifications'),
  SectionKindView.publications => tr('Publications'),
  SectionKindView.volunteering => tr('Volunteering'),
  SectionKindView.awards => tr('Awards'),
  SectionKindView.itemList => tr('List'),
  SectionKindView.textBlock => tr('Text'),
};

/// What a row of the review is called: "Name", "Headline", "Contacts" or the section.
String rowLabel(ReviewRowView row) => switch (row.kind) {
  ReviewRowKindView.name => tr('Name'),
  ReviewRowKindView.headline => tr('Headline'),
  ReviewRowKindView.contacts => tr('Contacts'),
  ReviewRowKindView.notes => tr('Notes'),
  ReviewRowKindView.section => sectionLabel(
    row.sectionKind ?? SectionKindView.textBlock,
  ),
};

/// The skills of a proposed group as a tag reads them: "Languages: Python, SQL, Scala, Go", cut
/// after [shown] skills with an ellipsis.
String groupTag(SkillGroupingView group, {int shown = 4}) {
  final skills = group.skills.take(shown).join(', ');
  final more = group.skills.length > shown ? ', ...' : '';
  return group.label.isEmpty ? '$skills$more' : '${group.label}: $skills$more';
}

/// "2 unmatched lines will be kept as notes."
String notesText(int lines) => trn(
  lines,
  '{count} unmatched line will be kept as a note.',
  '{count} unmatched lines will be kept as notes.',
);

/// What is said above the original text: "Page 1 of 1 · text layer found".
String sourceHint(PendingImportView pending) => switch (pending.source) {
  ImportSourceKindView.pdf =>
    pending.pages == null
        ? tr('PDF · text layer found')
        : (pending.pages == 1
              ? tr('Page 1 of 1 · text layer found')
              : tr('{pages} pages · text layer found', {
                  'pages': pending.pages,
                })),
  ImportSourceKindView.docx => tr('Word document'),
  ImportSourceKindView.text => tr('Text'),
  ImportSourceKindView.linkedInZip => tr('LinkedIn data'),
  ImportSourceKindView.json => tr('JSON backup'),
};
