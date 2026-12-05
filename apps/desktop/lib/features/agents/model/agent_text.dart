import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

/// How long ago an agent was last seen: "just now", "2 min ago", "3 h ago", "4 days ago".
String lastSeenText(DateTime now, DateTime lastSeen) {
  final ago = now.difference(lastSeen);
  if (ago.inMinutes < 1) return tr('just now');
  if (ago.inHours < 1) {
    return tr('{count} min ago', {'count': ago.inMinutes});
  }
  if (ago.inDays < 1) return tr('{count} h ago', {'count': ago.inHours});
  return trn(ago.inDays, '{count} day ago', '{count} days ago');
}

/// One line of the activity log: the time of day and what happened, "14:32  get_resume Senior".
///
/// The core's summary already starts with the tool for a call ("get_resume Senior") and is a
/// whole sentence for a decision ("accepted 5, rejected 1"), so the tool is not repeated.
String activityLine(AgentActivityView entry) {
  final time = DateTime.fromMillisecondsSinceEpoch(entry.timeUnixMs.toInt());
  final hours = time.hour.toString().padLeft(2, '0');
  final minutes = time.minute.toString().padLeft(2, '0');
  return '$hours:$minutes  ${entry.summary}';
}

/// The names of the three ways an agent may edit, as the radio group of Settings has them.
String agentModeTitle(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst => tr('Ask first (recommended)'),
  AgentModeView.applyAutomatically => tr('Apply automatically'),
  AgentModeView.readOnly => tr('Read-only'),
};

/// The short names of the three modes, as the inspector's segmented control has them.
String agentModeShortTitle(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst => tr('Ask first'),
  AgentModeView.applyAutomatically => tr('Auto-apply'),
  AgentModeView.readOnly => tr('Read-only'),
};

/// What a mode means, under its radio in Settings.
String agentModeHint(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst => tr(
    'Changes show up as a proposal. You accept or reject each one.',
  ),
  AgentModeView.applyAutomatically ||
  AgentModeView.readOnly => agentModeExplanation(mode),
};

/// What a mode means for the person, one sentence, under the inspector's segmented control.
String agentModeExplanation(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst => tr(
    'Edits arrive as a proposal. You accept or reject each change, and '
    'everything stays undoable.',
  ),
  AgentModeView.applyAutomatically => tr(
    'Edits are applied at once. Each batch is one undo step, with a history '
    'snapshot.',
  ),
  AgentModeView.readOnly => tr(
    'Agents can read resumes and run checks, but cannot change anything.',
  ),
};

/// What the toast after a review says: "Accepted 5, rejected 1", "Accepted 6", "Rejected 6".
String reviewOutcomeText({required int accepted, required int rejected}) {
  if (accepted > 0 && rejected > 0) {
    return tr('Accepted {accepted}, rejected {rejected}', {
      'accepted': accepted,
      'rejected': rejected,
    });
  }
  if (accepted > 0) return tr('Accepted {count}', {'count': accepted});
  if (rejected > 0) return tr('Rejected {count}', {'count': rejected});
  return '';
}

/// "Claude Code proposed 6 changes to "Senior"".
String proposalBannerText(ProposalView proposal) {
  return trn(
    proposal.changes.length,
    '{agent} proposed {count} change to "{name}"',
    '{agent} proposed {count} changes to "{name}"',
    {'agent': proposal.agent, 'name': proposal.versionName},
  );
}
