import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/glyph_outline_cache.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/agents/controller/agent_server_controller.dart';
import 'package:resume_generator/features/agents/model/agent_text.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

/// A pending proposal of an agent for the open resume, laid out for review.
@immutable
final class ProposalReview {
  /// A review of [page], drawn from [scene], with the change [current] under the popover.
  const ProposalReview({
    required this.page,
    required this.scene,
    required this.outlines,
    required this.current,
    this.popoverOpen = true,
  });

  /// The proposal with its page and the marks of its changes.
  final ProposalPageView page;

  /// The laid-out page with the proposal applied.
  final SceneDocument scene;

  /// The glyphs of [scene].
  final GlyphOutlineCache outlines;

  /// The index of the change the popover is about.
  final int current;

  /// Whether the popover shows; Esc closes it and "Next change" opens it again.
  final bool popoverOpen;

  /// The proposal.
  ProposalView get proposal => page.proposal;

  /// The change the popover is about, if the proposal still has it.
  ProposalChangeView? get currentChange =>
      proposal.changes.where((change) => change.index == current).firstOrNull;

  /// How [currentChange] shows on the page.
  ProposalMarkedChangeView? get currentMark =>
      page.marks.where((mark) => mark.index == current).firstOrNull;

  /// The changes nobody has decided yet.
  Iterable<ProposalChangeView> get pending => proposal.changes.where(
    (change) => change.decision == ProposalDecisionView.pending,
  );

  /// This review with the given values replaced.
  ProposalReview copyWith({int? current, bool? popoverOpen}) => ProposalReview(
    page: page,
    scene: scene,
    outlines: outlines,
    current: current ?? this.current,
    popoverOpen: popoverOpen ?? this.popoverOpen,
  );
}

/// The review of the pending proposal for the open resume, or `null` when there is none.
///
/// While a review exists the canvas shows its page instead of the resume's and on-page editing
/// is off: typing would race the agent's changes. Every decision goes through the core; once
/// the last change is decided the accepted ones are applied as one undo step, the editor reads
/// the resume again and a toast says how many were accepted and rejected.
final proposalReviewProvider =
    AsyncNotifierProvider<ProposalReviewController, ProposalReview?>(
      ProposalReviewController.new,
    );

/// Controller behind [proposalReviewProvider].
class ProposalReviewController extends AsyncNotifier<ProposalReview?> {
  late final GlyphOutlineCache _outlines = GlyphOutlineCache(
    ref.read(resumeCoreProvider).glyphOutlines,
  );
  int _loads = 0;
  bool _deciding = false;

  @override
  Future<ProposalReview?> build() async {
    final resumeId = ref.watch(editorResumeIdProvider);
    final library = ref.watch(libraryProvider.future);
    final events = ref.read(agentEventsProvider).stream.listen(_onEvent);
    ref.onDispose(() => unawaited(events.cancel()));
    if (resumeId == null) return null;
    return _read(await library, resumeId, previous: null);
  }

  void _onEvent(AgentEventView event) {
    // A decision made here reads the proposal itself once the core has answered.
    if (_deciding) return;
    if (event.resumeId == null ||
        event.resumeId != ref.read(editorResumeIdProvider)) {
      return;
    }
    switch (event.kind) {
      case AgentEventKindView.proposalArrived ||
          AgentEventKindView.proposalUpdated ||
          AgentEventKindView.proposalResolved:
        unawaited(reload());
      default:
        break;
    }
  }

  /// Reads the proposal again, for example after the agent replaced it.
  Future<void> reload({int? after}) async {
    final resumeId = ref.read(editorResumeIdProvider);
    if (resumeId == null) return;
    final library = await ref.read(libraryProvider.future);
    final review = await _read(
      library,
      resumeId,
      previous: state.value,
      after: after,
    );
    if (ref.mounted) state = AsyncData(review);
  }

  /// Moves to the next undecided change and shows its popover; after the last one it goes back
  /// to the first.
  void next() {
    final review = state.value;
    if (review == null) return;
    final target = _nextPending(review.proposal, review.current);
    if (target == null) return;
    state = AsyncData(review.copyWith(current: target, popoverOpen: true));
  }

  /// Closes the popover.
  void closePopover() {
    final review = state.value;
    if (review == null || !review.popoverOpen) return;
    state = AsyncData(review.copyWith(popoverOpen: false));
  }

  /// Accepts the change [index].
  Future<void> accept(int index) => _decide(
    (library, resumeId) =>
        library.decideProposalChange(resumeId, index, accept: true),
    after: index,
  );

  /// Rejects the change [index].
  Future<void> reject(int index) => _decide(
    (library, resumeId) =>
        library.decideProposalChange(resumeId, index, accept: false),
    after: index,
  );

  /// Accepts every change that still applies.
  Future<void> acceptAll() => _decide(
    (library, resumeId) => library.acceptAllProposalChanges(resumeId),
  );

  /// Rejects every change that is not decided yet.
  Future<void> rejectAll() => _decide(
    (library, resumeId) => library.rejectAllProposalChanges(resumeId),
  );

  Future<void> _decide(
    Future<ProposalOutcomeView> Function(CoreLibrary library, String resumeId)
    decide, {
    int? after,
  }) async {
    final review = state.value;
    final resumeId = ref.read(editorResumeIdProvider);
    if (review == null || resumeId == null || _deciding) return;
    _deciding = true;
    try {
      final library = await ref.read(libraryProvider.future);
      final outcome = await decide(library, resumeId);
      if (outcome.proposal == null) {
        await _finish(review, outcome.applied);
      } else {
        final next = await _read(
          library,
          resumeId,
          previous: review,
          after: after,
        );
        if (ref.mounted) state = AsyncData(next);
      }
    } on BridgeError catch (error) {
      if (!ref.mounted) return;
      ref.read(appNoticesProvider.notifier).postError(error.message);
      await reload(after: after);
    } finally {
      _deciding = false;
    }
  }

  /// Every change is decided: the editor shows the resume as it is now and a toast says what
  /// came of the review.
  Future<void> _finish(
    ProposalReview review,
    AppliedChangesView? applied,
  ) async {
    final accepted = applied?.accepted ?? 0;
    final rejected = review.proposal.changes.length - accepted;
    if (applied != null) {
      await ref.read(editorControllerProvider.notifier).reloadAfterAgent();
    }
    if (!ref.mounted) return;
    state = const AsyncData(null);
    ref
        .read(appNoticesProvider.notifier)
        .post(
          RgToastData(
            message: reviewOutcomeText(accepted: accepted, rejected: rejected),
          ),
        );
  }

  Future<ProposalReview?> _read(
    CoreLibrary library,
    String resumeId, {
    required ProposalReview? previous,
    int? after,
  }) async {
    final load = ++_loads;
    final page = await library.proposalPage(resumeId);
    if (page == null) return null;
    final scene = SceneDocument.parse(page.sceneJson);
    await _outlines.prepare(scene);
    if (load != _loads) return state.value;
    final target = _target(page.proposal, previous?.current, after);
    if (previous == null) {
      // A proposal is about to take the page: finish what was typed first.
      await ref.read(pageEditingProvider.notifier).stopEditing();
    }
    return ProposalReview(
      page: page,
      scene: scene,
      outlines: _outlines,
      current: target,
      popoverOpen: after != null || (previous?.popoverOpen ?? true),
    );
  }

  /// The change the popover is about: the first undecided one after [after] (the one just
  /// decided), else the one it was about if it is still undecided, else the first undecided.
  static int _target(ProposalView proposal, int? kept, int? after) {
    if (after != null) return _nextPending(proposal, after) ?? 0;
    final stays = proposal.changes.any(
      (change) =>
          change.index == kept &&
          change.decision == ProposalDecisionView.pending,
    );
    return stays ? kept! : _nextPending(proposal, -1) ?? 0;
  }

  /// The first undecided change after [index], else the first undecided one.
  static int? _nextPending(ProposalView proposal, int index) {
    final pending = [
      for (final change in proposal.changes)
        if (change.decision == ProposalDecisionView.pending) change.index,
    ];
    return pending.where((i) => i > index).firstOrNull ?? pending.firstOrNull;
  }
}
