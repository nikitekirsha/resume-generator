import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

/// The icon of a kind of section in the outline.
RgIcons iconOfSection(SectionKindView kind) => switch (kind) {
  SectionKindView.experience => RgIcons.briefcase,
  SectionKindView.skills => RgIcons.tag,
  SectionKindView.languages => RgIcons.globe,
  SectionKindView.itemList => RgIcons.bullets,
  SectionKindView.summary ||
  SectionKindView.education ||
  SectionKindView.projects ||
  SectionKindView.certifications ||
  SectionKindView.publications ||
  SectionKindView.volunteering ||
  SectionKindView.awards ||
  SectionKindView.textBlock => RgIcons.doc,
};
