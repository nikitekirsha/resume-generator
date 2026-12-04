import 'package:resume_generator/src/bridge/api/agents.dart';

import 'design_core.dart';
import 'fake_agents.dart';
import 'fake_resume_core.dart';
import 'fixture_core.dart';

/// Where the design puts the added block of its review: the title of the Northwind entry.
ProposalRectView get addedRect => fakeRect(36, 190.5, 523.5, 15);

/// Where the design puts the removed block: the first bullet below it.
ProposalRectView get removedRect => fakeRect(36, 219, 523.5, 15);

/// The proposal of the design's review frame: six changes by Claude Code to "Senior", the first
/// an edit marked at the Northwind entry, the second a removal, the rest without a block on the
/// page.
ProposalPageView designProposal({
  List<ProposalDecisionView>? decisions,
  String? staleFirst,
}) {
  ProposalDecisionView decision(int i) =>
      decisions == null ? ProposalDecisionView.pending : decisions[i];
  final changes = [
    fakeChange(
      0,
      title: 'Lead with the result',
      decision: decision(0),
      stale: staleFirst,
    ),
    fakeChange(
      1,
      kind: ProposalChangeKindView.remove,
      title: 'Drop the long first bullet',
      reason: 'It repeats the summary.',
      decision: decision(1),
    ),
    fakeChange(
      2,
      kind: ProposalChangeKindView.hideInVersion,
      title: 'Hide Projects in Senior',
      reason: 'Senior roles read experience first.',
      decision: decision(2),
    ),
    fakeChange(
      3,
      kind: ProposalChangeKindView.setTheme,
      title: 'Try the Classic theme',
      reason: 'It fits more on one page.',
      decision: decision(3),
    ),
    fakeChange(
      4,
      kind: ProposalChangeKindView.createVersion,
      title: 'Add a version for Stripe',
      reason: 'You mentioned the Platform role.',
      decision: decision(4),
    ),
    fakeChange(
      5,
      kind: ProposalChangeKindView.showInVersion,
      title: 'Show Languages',
      reason: 'The job asks for German.',
      decision: decision(5),
    ),
  ];
  return fakeProposalPage(
    sceneJson: PageFixture.scene(),
    changes: changes,
    marks: [
      ProposalMarkedChangeView(
        index: 0,
        mark: ProposalMarkView.changed,
        rects: [addedRect],
      ),
      ProposalMarkedChangeView(
        index: 1,
        mark: ProposalMarkView.removed,
        rects: [removedRect],
      ),
      for (var i = 2; i < 6; i++)
        ProposalMarkedChangeView(
          index: i,
          mark: ProposalMarkView.other,
          rects: const [],
        ),
    ],
  );
}

/// The design's editor on the fake core with the design's proposal pending for its resume.
FakeResumeCore proposalCore({ProposalPageView? proposal}) {
  final core = designEditorCore();
  core.library.proposals['resume000001'] = proposal ?? designProposal();
  return core;
}
