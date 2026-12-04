import 'dart:async';

import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';

/// One change of a fake proposal.
ProposalChangeView fakeChange(
  int index, {
  ProposalChangeKindView kind = ProposalChangeKindView.setField,
  String? title,
  String reason = 'Added the −85% figure from your Northwind notes.',
  ProposalDecisionView decision = ProposalDecisionView.pending,
  String? stale,
}) => ProposalChangeView(
  index: index,
  kind: kind,
  title: title ?? 'Change ${index + 1}',
  reason: reason,
  decision: decision,
  stale: stale,
);

/// A rectangle on page 0, in points.
ProposalRectView fakeRect(double x, double y, double width, double height) =>
    ProposalRectView(page: 0, x: x, y: y, width: width, height: height);

/// The page of a proposal by Claude Code to the version "Senior" of the resume "Data engineer".
///
/// [changes] and [marks] go together by index; [sceneJson] is the page with the proposal applied.
ProposalPageView fakeProposalPage({
  required String sceneJson,
  required List<ProposalChangeView> changes,
  required List<ProposalMarkedChangeView> marks,
  String agent = 'Claude Code',
  String resumeId = 'resume000001',
}) => ProposalPageView(
  proposal: ProposalView(
    id: 'proposal1',
    agent: agent,
    resumeId: resumeId,
    resumeName: 'Data engineer',
    versionId: 'version00001',
    versionName: 'Senior',
    language: 'en',
    createdUnixMs: 1,
    changes: changes,
  ),
  sceneJson: sceneJson,
  pages: 1,
  marks: marks,
);

/// What an event says; fields not given stay empty.
AgentEventView fakeEvent(
  AgentEventKindView kind, {
  int? port,
  String? agent,
  String? resumeId,
  int? changes,
  int? accepted,
  int? rejected,
  int? revision,
  String? importId,
}) => AgentEventView(
  kind: kind,
  port: port,
  agent: agent,
  resumeId: resumeId,
  changes: changes,
  accepted: accepted,
  rejected: rejected,
  revision: revision,
  importId: importId,
);

/// The agent server and the proposals of a fake library: what the real core keeps for the
/// interface to read, set by the tests.
base mixin FakeAgentLibrary implements CoreLibrary {
  /// Whether the server runs.
  bool agentServerOn = false;

  /// The port the server listens on.
  int agentPort = 52100;

  /// The agents the server has seen.
  List<AgentView> agentsSeen = const [];

  /// The calls recorded, newest first.
  List<AgentActivityView> agentActivity = const [];

  /// The folders the server was started with, and how many times it was stopped.
  final List<String> agentServerFolders = [];
  int agentServerStops = 0;

  /// Makes the next start fail with this error.
  BridgeError? agentServerFailure;

  StreamController<AgentEventView>? _agentEvents;

  /// The pending proposals by resume, as the core would give them.
  final Map<String, ProposalPageView> proposals = {};

  /// What deciding changes did, as `accept 2`, `reject 0`, `acceptAll`, `rejectAll`.
  final List<String> proposalDecisions = [];

  /// Called with the accepted and proposed counts when a review is finished with accepted
  /// changes: the test changes the document the session shows.
  void Function(int accepted, int proposed)? onProposalApplied;

  /// Sends [event] to the interface as the server would.
  void emitAgentEvent(AgentEventView event) => _agentEvents?.add(event);

  @override
  Stream<AgentEventView> startAgentServer(String folder) {
    agentServerFolders.add(folder);
    final failure = agentServerFailure;
    if (failure != null) {
      return Stream<AgentEventView>.error(failure);
    }
    final events = StreamController<AgentEventView>();
    _agentEvents = events;
    agentServerOn = true;
    scheduleMicrotask(
      () => events.add(
        fakeEvent(AgentEventKindView.serverStarted, port: agentPort),
      ),
    );
    return events.stream;
  }

  @override
  Future<void> stopAgentServer() async {
    agentServerStops++;
    agentServerOn = false;
    unawaited(_agentEvents?.close());
    _agentEvents = null;
  }

  @override
  Future<AgentServerView> agentServerStatus() async => AgentServerView(
    on_: agentServerOn,
    port: agentServerOn ? agentPort : null,
    agents: agentsSeen,
    activity: agentActivity,
  );

  @override
  Future<ProposalView?> proposal(String resumeId) async =>
      proposals[resumeId]?.proposal;

  @override
  Future<ProposalPageView?> proposalPage(String resumeId) async =>
      proposals[resumeId];

  ProposalOutcomeView _decided(String resumeId, ProposalPageView page) {
    final changes = page.proposal.changes;
    if (changes.any((c) => c.decision == ProposalDecisionView.pending)) {
      return ProposalOutcomeView(proposal: proposals[resumeId]!.proposal);
    }
    proposals.remove(resumeId);
    final accepted = changes
        .where((c) => c.decision == ProposalDecisionView.accepted)
        .length;
    if (accepted == 0) return const ProposalOutcomeView();
    onProposalApplied?.call(accepted, changes.length);
    return ProposalOutcomeView(
      applied: AppliedChangesView(
        accepted: accepted,
        proposed: changes.length,
        revision: 0,
      ),
    );
  }

  void _setDecisions(
    String resumeId,
    ProposalDecisionView Function(ProposalChangeView change) decide,
  ) {
    final page = proposals[resumeId]!;
    proposals[resumeId] = ProposalPageView(
      proposal: ProposalView(
        id: page.proposal.id,
        agent: page.proposal.agent,
        resumeId: page.proposal.resumeId,
        resumeName: page.proposal.resumeName,
        versionId: page.proposal.versionId,
        versionName: page.proposal.versionName,
        language: page.proposal.language,
        note: page.proposal.note,
        createdUnixMs: page.proposal.createdUnixMs,
        changes: [
          for (final change in page.proposal.changes)
            ProposalChangeView(
              index: change.index,
              kind: change.kind,
              title: change.title,
              reason: change.reason,
              targetNodeId: change.targetNodeId,
              before: change.before,
              after: change.after,
              decision: decide(change),
              stale: change.stale,
            ),
        ],
      ),
      sceneJson: page.sceneJson,
      pages: page.pages,
      marks: page.marks,
    );
  }

  @override
  Future<ProposalOutcomeView> decideProposalChange(
    String resumeId,
    int index, {
    required bool accept,
  }) async {
    proposalDecisions.add('${accept ? 'accept' : 'reject'} $index');
    _setDecisions(
      resumeId,
      (change) => change.index != index
          ? change.decision
          : accept
          ? ProposalDecisionView.accepted
          : ProposalDecisionView.rejected,
    );
    return _decided(resumeId, proposals[resumeId]!);
  }

  @override
  Future<ProposalOutcomeView> acceptAllProposalChanges(String resumeId) async {
    proposalDecisions.add('acceptAll');
    _setDecisions(
      resumeId,
      (change) => change.decision != ProposalDecisionView.pending
          ? change.decision
          : change.stale == null
          ? ProposalDecisionView.accepted
          : ProposalDecisionView.rejected,
    );
    return _decided(resumeId, proposals[resumeId]!);
  }

  @override
  Future<ProposalOutcomeView> rejectAllProposalChanges(String resumeId) async {
    proposalDecisions.add('rejectAll');
    _setDecisions(
      resumeId,
      (change) => change.decision != ProposalDecisionView.pending
          ? change.decision
          : ProposalDecisionView.rejected,
    );
    return _decided(resumeId, proposals[resumeId]!);
  }
}
