import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

/// "Experience", "Education": what a section's row in the review is called.
String sectionLabel(SectionKindView kind) => switch (kind) {
  SectionKindView.summary => 'Summary',
  SectionKindView.experience => 'Experience',
  SectionKindView.education => 'Education',
  SectionKindView.skills => 'Skills',
  SectionKindView.languages => 'Languages',
  SectionKindView.projects => 'Projects',
  SectionKindView.certifications => 'Certifications',
  SectionKindView.publications => 'Publications',
  SectionKindView.volunteering => 'Volunteering',
  SectionKindView.awards => 'Awards',
  SectionKindView.itemList => 'List',
  SectionKindView.textBlock => 'Text',
};

/// What a row of the review is called: "Name", "Headline", "Contacts" or the section.
String rowLabel(ReviewRowView row) => switch (row.kind) {
  ReviewRowKindView.name => 'Name',
  ReviewRowKindView.headline => 'Headline',
  ReviewRowKindView.contacts => 'Contacts',
  ReviewRowKindView.notes => 'Notes',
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
String notesText(int lines) => lines == 1
    ? '1 unmatched line will be kept as a note.'
    : '$lines unmatched lines will be kept as notes.';

/// What is said above the original text: "Page 1 of 1 · text layer found".
String sourceHint(PendingImportView pending) => switch (pending.source) {
  ImportSourceKindView.pdf =>
    pending.pages == null
        ? 'PDF · text layer found'
        : (pending.pages == 1
              ? 'Page 1 of 1 · text layer found'
              : '${pending.pages} pages · text layer found'),
  ImportSourceKindView.docx => 'Word document',
  ImportSourceKindView.text => 'Text',
  ImportSourceKindView.linkedInZip => 'LinkedIn data',
  ImportSourceKindView.json => 'JSON backup',
};
