import 'package:resume_generator/src/bridge/api/views.dart';

import 'fake_resume_core.dart';
import 'fixture_core.dart';

/// The sample resume as the design's editor frames show it: the recorded page of the sample, the
/// design's outline rows, versions and scores.
FakeResumeCore designEditorCore() {
  final core = fixtureCore();
  core.session
    ..status = const StatusBarView(
      save: SaveStatusView(state: SaveState.saved),
      pages: 1,
      words: 412,
      screeningScore: 92,
    )
    ..sections = [
      SectionRowView(
        id: PageFixture.nodeOfRun('Summary'),
        kind: SectionKindView.summary,
        label: 'Summary',
        hidden: false,
      ),
      SectionRowView(
        id: PageFixture.nodeOfRun('Experience'),
        kind: SectionKindView.experience,
        label: 'Experience',
        count: 3,
        hidden: false,
      ),
      SectionRowView(
        id: PageFixture.nodeOfRun('Skills'),
        kind: SectionKindView.skills,
        label: 'Skills',
        count: 14,
        hidden: false,
      ),
      SectionRowView(
        id: PageFixture.nodeOfRun('Education'),
        kind: SectionKindView.education,
        label: 'Education',
        count: 1,
        hidden: false,
      ),
      SectionRowView(
        id: PageFixture.nodeOfRun('Languages'),
        kind: SectionKindView.languages,
        label: 'Languages',
        count: 3,
        hidden: false,
      ),
      const SectionRowView(
        id: 'projects0001',
        kind: SectionKindView.projects,
        label: 'Projects',
        count: 2,
        hidden: true,
      ),
    ]
    ..versions = const [
      VersionRowView(id: 'version00001', name: 'Senior', score: 92, open: true),
      VersionRowView(
        id: 'version00002',
        name: 'Platform · Stripe',
        score: 88,
        open: false,
      ),
      VersionRowView(
        id: 'version00003',
        name: 'Startup',
        score: 81,
        open: false,
      ),
    ];
  core.session.hiddenNodes
    ..clear()
    ..add('projects0001');
  return core;
}
