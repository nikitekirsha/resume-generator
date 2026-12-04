import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/agents/model/agent_text.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';

import 'support/fake_agents.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

FakeResumeCore _core({required bool on}) {
  final core = FakeResumeCore();
  core.settings = core.settings.copyWith(
    agents: core.settings.agents.copyWith(serverOn: on),
  );
  return core;
}

void main() {
  group('the server', () {
    testWidgets('starts with the application when the settings say it is on', (
      tester,
    ) async {
      final core = _core(on: true);
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      expect(core.library.agentServerFolders, ['/data']);
      final state = container.read(agentServerProvider);
      expect(state.running, isTrue);
      expect(state.port, 52100);
      await closeApp(tester);
    });

    testWidgets('stays off when the settings say it is off', (tester) async {
      final core = _core(on: false);
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      expect(core.library.agentServerFolders, isEmpty);
      expect(container.read(agentServerProvider).running, isFalse);
      await closeApp(tester);
    });

    testWidgets('stops when the application is asked to quit', (tester) async {
      final core = _core(on: true);
      await pumpApp(tester, core, start: const LibraryRoute());
      expect(core.library.agentServerOn, isTrue);

      await tester.binding.handleRequestAppExit();
      await settle(tester);

      expect(core.library.agentServerOn, isFalse);
      expect(core.library.agentServerStops, 1);
      await closeApp(tester);
    });

    testWidgets('is off again when the server reports that it stopped', (
      tester,
    ) async {
      final core = _core(on: true);
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      core.library.emitAgentEvent(fakeEvent(AgentEventKindView.serverStopped));
      await settle(tester);
      expect(container.read(agentServerProvider).running, isFalse);
      await closeApp(tester);
    });

    testWidgets('passes what it reports on to the rest of the application', (
      tester,
    ) async {
      final core = _core(on: true);
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      final seen = <AgentEventKindView>[];
      final listener = container
          .read(agentEventsProvider)
          .stream
          .listen((event) => seen.add(event.kind));
      core.library.emitAgentEvent(
        fakeEvent(AgentEventKindView.agentConnected, agent: 'Cursor'),
      );
      await settle(tester);
      addTearDown(listener.cancel);
      expect(seen, [AgentEventKindView.agentConnected]);
      await closeApp(tester);
    });
  });

  group('the texts', () {
    final now = DateTime(2026, 12, 4, 14, 40);

    test('an agent was last seen just now, minutes, hours or days ago', () {
      String seen(Duration ago) => lastSeenText(now, now.subtract(ago));
      expect(seen(const Duration(seconds: 20)), 'just now');
      expect(seen(const Duration(minutes: 2)), '2 min ago');
      expect(seen(const Duration(minutes: 59)), '59 min ago');
      expect(seen(const Duration(hours: 3)), '3 h ago');
      expect(seen(const Duration(days: 1)), '1 day ago');
      expect(seen(const Duration(days: 4)), '4 days ago');
    });

    test('an activity line starts with the time of day, two digits each', () {
      final line = activityLine(
        AgentActivityView(
          timeUnixMs: DateTime(2026, 12, 4, 9, 5).millisecondsSinceEpoch,
          agent: 'Claude Code',
          tool: 'get_resume',
          summary: 'get_resume Senior',
        ),
      );
      expect(line, '09:05  get_resume Senior');
    });

    test('the outcome of a review names what was accepted and rejected', () {
      expect(
        reviewOutcomeText(accepted: 5, rejected: 1),
        'Accepted 5, rejected 1',
      );
      expect(reviewOutcomeText(accepted: 6, rejected: 0), 'Accepted 6');
      expect(reviewOutcomeText(accepted: 0, rejected: 6), 'Rejected 6');
    });

    test('the banner counts the changes', () {
      ProposalView proposal(int changes) => ProposalView(
        id: 'p',
        agent: 'Cursor',
        resumeId: 'r',
        resumeName: 'Data engineer',
        versionId: 'v',
        versionName: 'Senior',
        language: 'en',
        createdUnixMs: 1,
        changes: [for (var i = 0; i < changes; i++) fakeChange(i)],
      );
      expect(
        proposalBannerText(proposal(1)),
        'Cursor proposed 1 change to “Senior”',
      );
      expect(
        proposalBannerText(proposal(6)),
        'Cursor proposed 6 changes to “Senior”',
      );
    });
  });
}
