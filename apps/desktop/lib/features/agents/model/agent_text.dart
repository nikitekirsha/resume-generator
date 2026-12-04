import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';

/// How long ago an agent was last seen: "just now", "2 min ago", "3 h ago", "4 days ago".
String lastSeenText(DateTime now, DateTime lastSeen) {
  final ago = now.difference(lastSeen);
  if (ago.inMinutes < 1) return 'just now';
  if (ago.inHours < 1) return '${ago.inMinutes} min ago';
  if (ago.inDays < 1) return '${ago.inHours} h ago';
  final days = ago.inDays;
  return '$days ${days == 1 ? 'day' : 'days'} ago';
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
  AgentModeView.askFirst => 'Ask first (recommended)',
  AgentModeView.applyAutomatically => 'Apply automatically',
  AgentModeView.readOnly => 'Read-only',
};

/// The short names of the three modes, as the inspector's segmented control has them.
String agentModeShortTitle(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst => 'Ask first',
  AgentModeView.applyAutomatically => 'Auto-apply',
  AgentModeView.readOnly => 'Read-only',
};

/// What a mode means, under its radio in Settings.
String agentModeHint(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst =>
    'Changes show up as a proposal. You accept or reject each one.',
  AgentModeView.applyAutomatically ||
  AgentModeView.readOnly => agentModeExplanation(mode),
};

/// What a mode means for the person, one sentence, under the inspector's segmented control.
String agentModeExplanation(AgentModeView mode) => switch (mode) {
  AgentModeView.askFirst =>
    'Edits arrive as a proposal. You accept or reject each change, and '
        'everything stays undoable.',
  AgentModeView.applyAutomatically =>
    'Edits are applied at once. Each batch is one undo step, with a history '
        'snapshot.',
  AgentModeView.readOnly =>
    'Agents can read resumes and run checks, but cannot change anything.',
};

/// What the toast after a review says: "Accepted 5, rejected 1", "Accepted 6", "Rejected 6".
String reviewOutcomeText({required int accepted, required int rejected}) {
  final parts = [
    if (accepted > 0) 'accepted $accepted',
    if (rejected > 0) 'rejected $rejected',
  ];
  final text = parts.join(', ');
  return text.isEmpty ? text : '${text[0].toUpperCase()}${text.substring(1)}';
}

/// "Claude Code proposed 6 changes to “Senior”".
String proposalBannerText(ProposalView proposal) {
  final count = proposal.changes.length;
  final noun = count == 1 ? 'change' : 'changes';
  return '${proposal.agent} proposed $count $noun to “${proposal.versionName}”';
}
