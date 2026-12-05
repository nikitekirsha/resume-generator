import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:rg_ui/rg_ui.dart';

/// Tells the person what agents did that needs them while they are somewhere else: a proposal
/// for a resume that is not open ("Open"), a resume an agent created ("Open"), a draft an agent
/// left to review ("Review").
final agentNoticesProvider = Provider<AgentNotices>(AgentNotices.new);

/// The toasts for agent events; see [agentNoticesProvider].
class AgentNotices {
  /// Notices for the container of [_ref].
  AgentNotices(this._ref);

  final Ref _ref;

  /// Posts the toast [event] asks for, if it asks for one. A proposal for the resume that is
  /// open needs none: its banner is on the page.
  Future<void> handle(AgentEventView event) async {
    switch (event.kind) {
      case AgentEventKindView.proposalArrived:
        await _proposalArrived(event);
      case AgentEventKindView.resumeCreated:
        await _resumeCreated(event);
      case AgentEventKindView.importCreated:
        await _importCreated(event);
      default:
        break;
    }
  }

  Future<void> _proposalArrived(AgentEventView event) async {
    final resumeId = event.resumeId;
    if (resumeId == null || _ref.read(editorResumeIdProvider) == resumeId) {
      return;
    }
    try {
      final library = await _ref.read(libraryProvider.future);
      final proposal = await library.proposal(resumeId);
      if (proposal == null || !_ref.mounted) return;
      _ref
          .read(appNoticesProvider.notifier)
          .post(
            RgToastData(
              message: tr('{agent} proposed changes to "{name}"', {
                'agent': proposal.agent,
                'name': proposal.resumeName,
              }),
              kind: RgToastKind.info,
              actionLabel: tr('Open'),
              onAction: () =>
                  _ref.read(navigationProvider).openResume(resumeId),
            ),
          );
    } on BridgeError {
      // The proposal was decided or replaced in the meantime; there is nothing to open.
    }
  }

  Future<void> _resumeCreated(AgentEventView event) async {
    final resumeId = event.resumeId;
    if (resumeId == null) return;
    await _ref.read(libraryControllerProvider.notifier).reload();
    if (!_ref.mounted) return;
    _ref
        .read(appNoticesProvider.notifier)
        .post(
          RgToastData(
            message: event.agent == null
                ? tr('An agent created a resume')
                : tr('{agent} created a resume', {'agent': event.agent}),
            kind: RgToastKind.info,
            actionLabel: tr('Open'),
            onAction: () => _ref.read(navigationProvider).openResume(resumeId),
          ),
        );
  }

  Future<void> _importCreated(AgentEventView event) async {
    final id = event.importId;
    if (id == null) return;
    await _ref.read(libraryControllerProvider.notifier).reload();
    if (!_ref.mounted) return;
    try {
      final library = await _ref.read(libraryProvider.future);
      final pending = await library.pendingImport(id);
      if (!_ref.mounted) return;
      _ref
          .read(appNoticesProvider.notifier)
          .post(
            RgToastData(
              message: event.agent == null
                  ? tr('An agent added "{name}" to the library for review', {
                      'name': pending.name,
                    })
                  : tr('{agent} added "{name}" to the library for review', {
                      'agent': event.agent,
                      'name': pending.name,
                    }),
              kind: RgToastKind.info,
              actionLabel: tr('Review'),
              onAction: () =>
                  _ref.read(importFlowProvider.notifier).openPending(id),
            ),
          );
    } on BridgeError {
      // The draft was discarded in the meantime.
    }
  }
}
