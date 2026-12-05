import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/clipboard_support.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

const String _program =
    '/Applications/Resume Generator.app/Contents/MacOS/resume-generator';

Future<(ProviderContainer, FakeResumeCore)> _open(
  WidgetTester tester, {
  bool serverOn = false,
  FakeResumeCore? core,
}) async {
  final fake = core ?? FakeResumeCore();
  fake.settings = fake.settings.copyWith(
    agents: fake.settings.agents.copyWith(serverOn: serverOn),
  );
  final container = await pumpApp(tester, fake, start: const LibraryRoute());
  await openSettingsPane(tester, container, SettingsPane.agents);
  return (container, fake);
}

void main() {
  testWidgets('the pane shows the texts of the design', (tester) async {
    await _open(tester);
    for (final text in [
      'Agents',
      'Let tools on this Mac, like Claude Code or Cursor, read and edit your '
          'resumes through MCP.',
      'Run the local agent server',
      'Listens on 127.0.0.1 only. Off by default. Nothing is sent to the '
          'internet.',
      'Connect an agent',
      'Claude Code',
      'Claude Desktop',
      'Codex',
      'Cursor',
      'OpenCode',
      'Other (JSON)',
      'Copy',
      'The command starts a small bridge that talks to this app. The app must '
          'be open for agents to edit.',
      'When an agent wants to edit',
      'Ask first (recommended)',
      'Changes show up as a proposal. You accept or reject each one.',
      'Apply automatically',
      'Edits are applied at once. Each batch is one undo step, with a history '
          'snapshot.',
      'Read-only',
      'Agents can read resumes and run checks, but cannot change anything.',
    ]) {
      expect(find.text(text), findsWidgets, reason: text);
    }
    await closeApp(tester);
  });

  testWidgets('the sidebar has Agents between General and Import & export', (
    tester,
  ) async {
    await _open(tester);
    double top(String label) => tester.getTopLeft(find.text(label).first).dy;
    expect(top('General'), lessThan(top('Agents')));
    expect(top('Agents'), lessThan(top('Import & export')));
    await closeApp(tester);
  });

  group('the switch', () {
    testWidgets('turns the server on in the settings and starts it where the '
        'bridge looks for its connection file', (tester) async {
      final (container, core) = await _open(tester);
      expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isFalse);

      await tester.tap(find.byType(RgSwitch));
      await settle(tester);

      expect(settingsOf(container).agents.serverOn, isTrue);
      expect(core.savedSettings.last.agents.serverOn, isTrue);
      expect(core.library.agentServerFolders, ['/data']);
      expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isTrue);
      await closeApp(tester);
    });

    testWidgets('turns the server off and stops it', (tester) async {
      final (container, core) = await _open(tester, serverOn: true);
      expect(core.library.agentServerOn, isTrue);

      await tester.tap(find.byType(RgSwitch));
      await settle(tester);

      expect(settingsOf(container).agents.serverOn, isFalse);
      expect(core.library.agentServerOn, isFalse);
      await closeApp(tester);
    });

    testWidgets('a server that cannot start is an error toast and the switch '
        'goes back off', (tester) async {
      final core = FakeResumeCore();
      core.library.agentServerFailure = const BridgeError(
        kind: BridgeErrorKind.core,
        message: 'Address already in use',
      );
      final (container, _) = await _open(tester, serverOn: true, core: core);
      await settle(tester);

      expect(settingsOf(container).agents.serverOn, isFalse);
      expect(
        find.text('The agent server could not start. Address already in use'),
        findsOneWidget,
      );
      expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isFalse);
      await closeApp(tester);
    });
  });

  group('Connect an agent', () {
    testWidgets('Claude Code gets the command with the real path of the '
        'bridge', (tester) async {
      await _open(tester);
      expect(
        find.text('claude mcp add resume-generator -- "$_program" mcp'),
        findsOneWidget,
      );
      await closeApp(tester);
    });

    testWidgets('Cursor and Claude Desktop get the mcpServers entry', (
      tester,
    ) async {
      await _open(tester);
      const entry =
          '''{
  "mcpServers": {
    "resume-generator": {
      "command": "$_program",
      "args": [
        "mcp"
      ]
    }
  }
}''';
      await tester.tap(find.text('Cursor'));
      await settle(tester);
      expect(find.text(entry), findsOneWidget);
      expect(find.textContaining('~/.cursor/mcp.json'), findsOneWidget);

      await tester.tap(find.text('Claude Desktop'));
      await settle(tester);
      expect(find.text(entry), findsOneWidget);
      expect(find.textContaining('claude_desktop_config.json'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('Codex gets the command that adds the bridge to its config', (
      tester,
    ) async {
      await _open(tester);
      await tester.tap(find.text('Codex'));
      await settle(tester);
      expect(
        find.text('codex mcp add resume-generator -- "$_program" mcp'),
        findsOneWidget,
      );
      expect(find.textContaining('~/.codex/config.toml'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('OpenCode gets a local entry with the command as a list', (
      tester,
    ) async {
      await _open(tester);
      await tester.tap(find.text('OpenCode'));
      await settle(tester);
      expect(
        find.text('''{
  "mcp": {
    "resume-generator": {
      "type": "local",
      "command": [
        "$_program",
        "mcp"
      ],
      "enabled": true
    }
  }
}'''),
        findsOneWidget,
      );
      expect(
        find.textContaining('~/.config/opencode/opencode.json'),
        findsOneWidget,
      );
      await closeApp(tester);
    });

    testWidgets('Other gets the stdio entry itself', (tester) async {
      await _open(tester);
      await tester.tap(find.text('Other (JSON)'));
      await settle(tester);
      expect(
        find.text('''{
  "type": "stdio",
  "command": "$_program",
  "args": [
    "mcp"
  ]
}'''),
        findsOneWidget,
      );
      await closeApp(tester);
    });

    testWidgets('a development build passes the folder of its connection '
        'file', (tester) async {
      final core = FakeResumeCore()
        ..bridgeCommand = const BridgeCommandView(
          program: '/repo/core/target/debug/resume-generator',
          args: ['mcp', '--folder', '/repo/.devdata'],
          line: '/repo/core/target/debug/resume-generator mcp --folder /repo/.devdata',
          exists: true,
        );
      await _open(tester, core: core);
      expect(
        find.text(
          'claude mcp add resume-generator -- '
          '/repo/core/target/debug/resume-generator mcp --folder /repo/.devdata',
        ),
        findsOneWidget,
      );
      await closeApp(tester);
    });

    testWidgets('Copy puts the text of the open tab on the clipboard', (
      tester,
    ) async {
      final copied = collectClipboard();
      await _open(tester);
      await tester.tap(find.text('Copy'));
      await tester.pump();
      expect(copied, ['claude mcp add resume-generator -- "$_program" mcp']);

      await tester.tap(find.text('Other (JSON)'));
      await settle(tester);
      await tester.tap(find.text('Copy'));
      await tester.pump();
      expect(copied.last, startsWith('{\n  "type": "stdio"'));
      await closeApp(tester);
    });

    testWidgets('a bridge that is not built yet says how to build it', (
      tester,
    ) async {
      final core = FakeResumeCore()
        ..bridgeCommand = const BridgeCommandView(
          program: '/repo/core/target/debug/resume-generator',
          args: ['mcp'],
          line: '/repo/core/target/debug/resume-generator mcp',
          exists: false,
        );
      await _open(tester, core: core);
      expect(find.textContaining('cargo build -p rg_mcp'), findsOneWidget);
      await closeApp(tester);
    });
  });

  group('When an agent wants to edit', () {
    testWidgets('Ask first is the choice of a fresh installation', (
      tester,
    ) async {
      await _open(tester);
      final group = tester.widget<RgRadioGroup<AgentModeView>>(
        find.byType(RgRadioGroup<AgentModeView>),
      );
      expect(group.value, AgentModeView.askFirst);
      await closeApp(tester);
    });

    testWidgets('choosing a mode stores it and gives it to the library', (
      tester,
    ) async {
      final (container, core) = await _open(tester);
      await tester.tap(find.text('Apply automatically'));
      await settle(tester);
      expect(
        settingsOf(container).agents.mode,
        AgentModeView.applyAutomatically,
      );
      expect(
        core.library.appliedSettings.last.agents.mode,
        AgentModeView.applyAutomatically,
      );

      await tester.tap(find.text('Read-only'));
      await settle(tester);
      expect(settingsOf(container).agents.mode, AgentModeView.readOnly);
      expect(core.savedSettings.last.agents.mode, AgentModeView.readOnly);
      await closeApp(tester);
    });
  });
}
