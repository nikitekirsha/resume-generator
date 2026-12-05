import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/agent_connection.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/agents/model/agent_client.dart';
import 'package:resume_generator/features/agents/model/agent_text.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_pane_scaffold.dart';

/// The Agents pane: the switch of the local agent server, how to connect a tool to it and what
/// agents may do to the resumes.
class AgentsPane extends ConsumerStatefulWidget {
  /// Creates the pane.
  const AgentsPane({super.key});

  @override
  ConsumerState<AgentsPane> createState() => _AgentsPaneState();
}

class _AgentsPaneState extends ConsumerState<AgentsPane> {
  AgentClient _client = AgentClient.claudeCode;

  /// What is shown while the bridge program is not known: its name, which works when it is on
  /// the PATH.
  static const BridgeCommandView _unknownCommand = BridgeCommandView(
    program: 'resume-generator',
    args: ['mcp'],
    line: 'resume-generator mcp',
    exists: true,
  );

  @override
  Widget build(BuildContext context) {
    final agents = ref.watch(currentSettingsProvider).agents;
    final controller = ref.read(agentServerProvider.notifier);
    final command = ref.watch(agentBridgeCommandProvider).value;
    return SettingsPaneScaffold(
      title: tr('Agents'),
      hint: tr(
        'Let tools on this Mac, like Claude Code or Cursor, read and edit your '
        'resumes through MCP.',
      ),
      padding: SettingsPaneScaffold.hintedPadding,
      children: [
        RgSettingsBox(
          padding: const EdgeInsets.symmetric(
            horizontal: RgSpacing.x4,
            vertical: 14,
          ),
          child: Row(
            spacing: RgSpacing.x3,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    Text(
                      tr('Run the local agent server'),
                      style: RgTextStyles.bannerTitle.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      tr(
                        'Listens on 127.0.0.1 only. Off by default. Nothing is sent to the internet.',
                      ),
                      style: RgTextStyles.small.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
              ),
              RgSwitch(
                value: agents.serverOn,
                onChanged: controller.setServerOn,
              ),
            ],
          ),
        ),
        RgSettingsBox(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: RgSpacing.x3,
            children: [
              Text(
                tr('Connect an agent'),
                style: RgTextStyles.bannerTitle.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
              Align(
                alignment: Alignment.centerLeft,
                child: RgSegmentedControl<AgentClient>(
                  expand: false,
                  semanticLabel: tr('Agent'),
                  value: _client,
                  onChanged: (client) => setState(() => _client = client),
                  segments: [
                    for (final client in AgentClient.values)
                      RgSegment(value: client, label: client.label),
                  ],
                ),
              ),
              RgCodeBlock(
                key: ValueKey(_client),
                text: _client.setup(command ?? _unknownCommand),
                semanticLabel: tr('Setup for {agent}', {
                  'agent': _client.label,
                }),
              ),
              Text(
                _client.hint,
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
              if (command != null && !command.exists)
                Text(
                  tr(
                    'The bridge program is not built yet: run "cargo build -p rg_mcp" '
                    'in the repository.',
                  ),
                  style: RgTextStyles.small.copyWith(
                    color: RgColors.statusWarning,
                  ),
                ),
            ],
          ),
        ),
        RgSettingsBox(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 10,
            children: [
              Text(
                tr('When an agent wants to edit'),
                style: RgTextStyles.bannerTitle.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
              RgRadioGroup<AgentModeView>(
                value: agents.mode,
                onChanged: controller.setMode,
                semanticLabel: tr('When an agent wants to edit'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 10,
                  children: [
                    for (final mode in AgentModeView.values)
                      RgRadio<AgentModeView>(
                        value: mode,
                        title: agentModeTitle(mode),
                        hint: agentModeHint(mode),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
