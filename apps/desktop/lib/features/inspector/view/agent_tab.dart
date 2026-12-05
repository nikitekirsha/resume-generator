import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/agents/model/agent_text.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

/// The Agent tab of the inspector: whether the local agent server runs, which agents have
/// connected, what agents may do and what they did lately.
class AgentTab extends ConsumerWidget {
  /// Creates the tab.
  const AgentTab({super.key});

  /// The most calls the log shows.
  static const int activityLines = 30;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final server = ref.watch(agentServerProvider);
    final mode = ref.watch(
      currentSettingsProvider.select((settings) => settings.agents.mode),
    );
    final now = ref.read(appClockProvider)();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: RgSpacing.x4,
      children: [
        _StatusCard(server: server),
        if (!server.running && !server.starting)
          Text(
            tr(
              'Tools like Claude Code or Cursor can read your resumes and propose edits '
              'while the server is on. It listens on this Mac only, and every proposed '
              'change waits for your approval.',
            ),
            style: RgTextStyles.bodyParagraph.copyWith(
              color: RgColors.textSecondary,
            ),
          ),
        _Group(
          label: tr('CONNECTED'),
          spacing: 6,
          children: [
            if (server.agents.isEmpty)
              Text(
                tr('No agent has connected yet.'),
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
            for (final agent in server.agents)
              _AgentRow(agent: agent, now: now),
          ],
        ),
        _Group(
          label: tr('WHEN AN AGENT EDITS'),
          children: [
            RgSegmentedControl<AgentModeView>(
              semanticLabel: tr('When an agent edits'),
              value: mode,
              onChanged: ref.read(agentServerProvider.notifier).setMode,
              segments: [
                for (final mode in AgentModeView.values)
                  RgSegment(value: mode, label: agentModeShortTitle(mode)),
              ],
            ),
            Text(
              agentModeExplanation(mode),
              style: RgTextStyles.metaParagraph.copyWith(
                color: RgColors.textTertiary,
              ),
            ),
          ],
        ),
        RgButton(
          label: tr('Connect an agent...'),
          icon: RgIcons.plug,
          expand: true,
          onPressed: () => ref
              .read(settingsPanelProvider.notifier)
              .show(SettingsPane.agents),
        ),
        _Group(
          label: tr('ACTIVITY'),
          spacing: 6,
          children: [
            if (server.activity.isEmpty)
              Text(
                tr('Nothing yet.'),
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textTertiary,
                ),
              )
            else
              Text(
                [
                  // The core keeps the newest first; the log reads in time order.
                  for (final entry
                      in server.activity.take(activityLines).toList().reversed)
                    activityLine(entry),
                ].join('\n'),
                style: RgTextStyles.codeSmall.copyWith(
                  height: 1.7,
                  color: RgColors.textSecondary,
                ),
              ),
          ],
        ),
      ],
    );
  }
}

class _StatusCard extends ConsumerWidget {
  const _StatusCard({required this.server});

  final AgentServerState server;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final on = server.running;
    final title = on
        ? tr('Agent server is on')
        : server.starting
        ? tr('Starting the agent server...')
        : tr('Agent server is off');
    final detail = on
        ? tr('Local only · 127.0.0.1')
        : tr('Nothing is listening');
    final enabled = ref.watch(
      currentSettingsProvider.select((settings) => settings.agents.serverOn),
    );
    final port = server.port;
    return Container(
      padding: const EdgeInsets.all(RgSpacing.x3),
      decoration: BoxDecoration(
        color: RgColors.bgSurface,
        border: Border.all(color: RgColors.borderSubtle),
        borderRadius: RgRadii.popover,
      ),
      child: Row(
        spacing: 10,
        children: [
          DecoratedBox(
            decoration: BoxDecoration(
              color: on ? RgColors.statusSuccess : RgColors.textDisabled,
              shape: BoxShape.circle,
            ),
            child: const SizedBox.square(dimension: 8),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: RgTextStyles.bodyStrong.copyWith(
                    color: RgColors.textPrimary,
                  ),
                ),
                Text(
                  detail,
                  style: RgTextStyles.codeSmall.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
              ],
            ),
          ),
          RgTooltip.rich(
            title: tr('Agent server'),
            description: tr(
              'Listens on {address} only; nothing leaves this Mac',
              {'address': port == null ? '127.0.0.1' : '127.0.0.1:$port'},
            ),
            child: RgSwitch(
              value: enabled,
              onChanged: ref.read(agentServerProvider.notifier).setServerOn,
            ),
          ),
        ],
      ),
    );
  }
}

class _Group extends StatelessWidget {
  const _Group({
    required this.label,
    required this.children,
    this.spacing = RgSpacing.x2,
  });

  final String label;
  final List<Widget> children;
  final double spacing;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: spacing,
      children: [
        Text(
          label,
          style: RgTextStyles.groupLabel.copyWith(color: RgColors.textTertiary),
        ),
        ...children,
      ],
    );
  }
}

class _AgentRow extends StatelessWidget {
  const _AgentRow({required this.agent, required this.now});

  final AgentView agent;
  final DateTime now;

  @override
  Widget build(BuildContext context) {
    final lastSeen = DateTime.fromMillisecondsSinceEpoch(
      agent.lastSeenUnixMs.toInt(),
    );
    return Row(
      spacing: RgSpacing.x2,
      children: [
        RgIcon(
          RgIcons.terminal,
          tone: agent.connected ? RgIconTone.secondary : RgIconTone.tertiary,
        ),
        Expanded(
          child: Text(
            agent.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: RgTextStyles.body.copyWith(
              color: agent.connected
                  ? RgColors.textPrimary
                  : RgColors.textTertiary,
            ),
          ),
        ),
        if (agent.connected)
          RgBadge(label: lastSeenText(now, lastSeen), kind: RgBadgeKind.success)
        else
          Text(
            tr('not connected'),
            style: RgTextStyles.meta.copyWith(color: RgColors.textTertiary),
          ),
      ],
    );
  }
}
