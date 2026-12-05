import 'dart:convert';

import 'package:resume_generator/src/bridge/api/agents.dart';

/// The tools Settings explains how to connect, in the order of its tabs.
enum AgentClient {
  /// Anthropic's coding agent in the terminal.
  claudeCode('Claude Code'),

  /// The Cursor editor.
  cursor('Cursor'),

  /// The Claude desktop app.
  claudeDesktop('Claude Desktop'),

  /// The OpenCode agent in the terminal.
  opencode('OpenCode'),

  /// Any other client that starts an MCP server over stdio.
  other('Other (JSON)');

  const AgentClient(this.label);

  /// The name on the tab.
  final String label;

  /// The name the server is registered under in the client.
  static const String serverName = 'resume-generator';

  /// What to run or paste into this client to reach the app through [command].
  String setup(BridgeCommandView command) => switch (this) {
    claudeCode => 'claude mcp add $serverName -- ${command.line}',
    cursor || claudeDesktop => _json({
      'mcpServers': {serverName: _entry(command)},
    }),
    opencode => _json({
      'mcp': {
        serverName: {
          'type': 'local',
          'command': [command.program, ...command.args],
          'enabled': true,
        },
      },
    }),
    other => _json({'type': 'stdio', ..._entry(command)}),
  };

  /// A sentence about where the setup goes.
  String get hint => switch (this) {
    claudeCode =>
      'The command starts a small bridge that talks to this app. The app must be '
          'open for agents to edit.',
    cursor =>
      'Add it to ~/.cursor/mcp.json, or to .cursor/mcp.json in a project. The app '
          'must be open for agents to edit.',
    claudeDesktop =>
      'Add it to claude_desktop_config.json (Settings → Developer → Edit Config) '
          'and restart Claude Desktop. The app must be open for agents to edit.',
    opencode =>
      'Add it to ~/.config/opencode/opencode.json, or to opencode.json in a project. '
          'The app must be open for agents to edit.',
    other =>
      'Any client that starts an MCP server over stdio can use this entry. The app '
          'must be open for agents to edit.',
  };

  static Map<String, Object> _entry(BridgeCommandView command) => {
    'command': command.program,
    'args': command.args,
  };

  static String _json(Map<String, Object> value) =>
      const JsonEncoder.withIndent('  ').convert(value);
}
