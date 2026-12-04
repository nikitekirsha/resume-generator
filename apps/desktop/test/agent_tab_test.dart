import 'package:flutter/gestures.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_agents.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

final DateTime _now = DateTime(2026, 12, 4, 14, 40);

Finder _inInspector(Finder finder) =>
    find.descendant(of: find.byType(InspectorPanel), matching: finder);

int _ms(DateTime time) => time.millisecondsSinceEpoch;

AgentActivityView _call(DateTime time, String summary) => AgentActivityView(
  timeUnixMs: _ms(time),
  agent: 'Claude Code',
  tool: summary.split(' ').first,
  summary: summary,
);

/// The editor on the Agent tab, with the server [on] and the agents and calls the design shows.
Future<(ProviderContainer, FakeResumeCore)> _open(
  WidgetTester tester, {
  bool on = true,
}) async {
  final core = FakeResumeCore();
  core.settings = core.settings.copyWith(
    agents: core.settings.agents.copyWith(serverOn: on),
  );
  core.library
    ..agentsSeen = [
      AgentView(
        name: 'Claude Code',
        connected: true,
        lastSeenUnixMs: _ms(_now.subtract(const Duration(minutes: 2))),
      ),
      AgentView(
        name: 'Cursor',
        connected: false,
        lastSeenUnixMs: _ms(_now.subtract(const Duration(hours: 3))),
      ),
    ]
    ..agentActivity = [
      _call(DateTime(2026, 12, 4, 14, 36), 'export_pdf Senior'),
      _call(DateTime(2026, 12, 4, 14, 35), 'accepted 5, rejected 1'),
      _call(DateTime(2026, 12, 4, 14, 33), 'propose 6 changes'),
      _call(DateTime(2026, 12, 4, 14, 32), 'get_resume Senior'),
    ];
  final container = await pumpApp(
    tester,
    core,
    overrides: [appClockProvider.overrideWithValue(() => _now)],
  );
  container.read(editorUiProvider.notifier).showTab(InspectorTab.agent);
  await settle(tester);
  return (container, core);
}

void main() {
  testWidgets('the card says the server is on and that it is local only', (
    tester,
  ) async {
    await _open(tester);
    expect(find.text('Agent server is on'), findsOneWidget);
    expect(find.text('Local only · 127.0.0.1'), findsOneWidget);
    expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isTrue);
    expect(
      find.textContaining('Tools like Claude Code or Cursor'),
      findsNothing,
    );
    await closeApp(tester);
  });

  testWidgets('the card says the server is off and explains what it is for', (
    tester,
  ) async {
    await _open(tester, on: false);
    expect(find.text('Agent server is off'), findsOneWidget);
    expect(find.text('Nothing is listening'), findsOneWidget);
    expect(find.textContaining('Tools like Claude Code or Cursor'), findsOne);
    expect(find.text('No agent has connected yet.'), findsOneWidget);
    expect(find.text('Nothing yet.'), findsOneWidget);
    expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isFalse);
    await closeApp(tester);
  });

  testWidgets('the switch turns the server on and off', (tester) async {
    final (container, core) = await _open(tester, on: false);
    await tester.tap(find.byType(RgSwitch));
    await settle(tester);
    expect(core.library.agentServerOn, isTrue);
    expect(settingsOf(container).agents.serverOn, isTrue);
    expect(find.text('Agent server is on'), findsOneWidget);

    await tester.tap(find.byType(RgSwitch));
    await settle(tester);
    expect(core.library.agentServerOn, isFalse);
    expect(find.text('Agent server is off'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('hovering the switch names the port', (tester) async {
    await _open(tester);
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(RgSwitch)));
    await tester.pump(RgTooltip.showDelay + const Duration(milliseconds: 50));
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.text('Agent server'), findsOneWidget);
    expect(
      find.text('Listens on 127.0.0.1:52100 only; nothing leaves this Mac'),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('a connected agent shows when it was last seen and one seen '
      'earlier says it is not connected', (tester) async {
    await _open(tester);
    expect(find.text('CONNECTED'), findsOneWidget);
    expect(find.text('Claude Code'), findsOneWidget);
    expect(find.text('2 min ago'), findsOneWidget);
    expect(find.text('Cursor'), findsOneWidget);
    expect(find.text('not connected'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the activity lists the time and what happened', (tester) async {
    await _open(tester);
    expect(find.text('ACTIVITY'), findsOneWidget);
    expect(
      find.text(
        '14:32  get_resume Senior\n'
        '14:33  propose 6 changes\n'
        '14:35  accepted 5, rejected 1\n'
        '14:36  export_pdf Senior',
      ),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('what the server reports updates the agents and the activity', (
    tester,
  ) async {
    final (_, core) = await _open(tester);
    core.library
      ..agentsSeen = [
        AgentView(name: 'Windsurf', connected: true, lastSeenUnixMs: _ms(_now)),
      ]
      ..agentActivity = [
        _call(DateTime(2026, 12, 4, 14, 40), 'list_resumes (2)'),
      ]
      ..emitAgentEvent(
        fakeEvent(AgentEventKindView.agentConnected, agent: 'Windsurf'),
      );
    await settle(tester);
    expect(find.text('Windsurf'), findsOneWidget);
    expect(find.text('just now'), findsOneWidget);
    expect(find.text('14:40  list_resumes (2)'), findsOneWidget);
    expect(find.text('Cursor'), findsNothing);
    await closeApp(tester);
  });

  group('When an agent edits', () {
    testWidgets('three choices with the explanation of the chosen one', (
      tester,
    ) async {
      final (container, core) = await _open(tester);
      expect(find.text('WHEN AN AGENT EDITS'), findsOneWidget);
      for (final label in ['Ask first', 'Auto-apply', 'Read-only']) {
        expect(find.text(label), findsOneWidget);
      }
      expect(
        find.text(
          'Edits arrive as a proposal. You accept or reject each change, and '
          'everything stays undoable.',
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('Auto-apply'));
      await settle(tester);
      expect(
        settingsOf(container).agents.mode,
        AgentModeView.applyAutomatically,
      );
      expect(
        core.library.appliedSettings.last.agents.mode,
        AgentModeView.applyAutomatically,
      );
      expect(
        find.text(
          'Edits are applied at once. Each batch is one undo step, with a '
          'history snapshot.',
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('Read-only'));
      await settle(tester);
      expect(settingsOf(container).agents.mode, AgentModeView.readOnly);
      expect(
        find.text(
          'Agents can read resumes and run checks, but cannot change anything.',
        ),
        findsOneWidget,
      );
      await closeApp(tester);
    });
  });

  testWidgets('Connect an agent… opens Settings → Agents', (tester) async {
    final (container, _) = await _open(tester);
    await tester.tap(find.text('Connect an agent…'));
    await settle(tester);
    final panel = container.read(settingsPanelProvider);
    expect(panel.open, isTrue);
    expect(panel.pane, SettingsPane.agents);
    expect(find.text('Run the local agent server'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the inspector keeps its width and tabs', (tester) async {
    await _open(tester);
    expect(_inInspector(find.text('Agent')), findsOneWidget);
    expect(tester.getSize(find.byType(InspectorPanel)).width, 288);
    await closeApp(tester);
  });
}
