import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/features/agents/view/proposal_overlay.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:rg_page/rg_page.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/sample_editor_core.dart';
import 'support/fake_agents.dart';
import 'support/fake_library.dart';
import 'support/fake_resume_core.dart';
import 'support/fixture_core.dart';
import 'support/proposal_support.dart';
import 'support/pump_app.dart';

/// A session whose name can be edited.
final class _EditableSession extends FakeCoreSession {
  _EditableSession({super.sceneJson});

  @override
  EditableFieldView? editableField(String field) => field == 'header.name'
      ? EditableFieldView(
          field: field,
          text: 'Alex Morgan',
          own: false,
          fallback: false,
          generated: false,
          multiline: false,
        )
      : null;
}

/// The core with the server on, so that events reach the interface.
FakeResumeCore _serverOn(FakeResumeCore core) {
  core.settings = core.settings.copyWith(
    agents: core.settings.agents.copyWith(serverOn: true),
  );
  return core;
}

Future<(ProviderContainer, FakeResumeCore)> _open(
  WidgetTester tester, {
  ProposalPageView? proposal,
  AppRoute start = const EditorRoute('resume000001'),
}) async {
  final core = _serverOn(proposalCore(proposal: proposal));
  core.sceneAfterProposal = PageFixture.scene('classic');
  final container = await pumpApp(tester, core, start: start);
  return (container, core);
}

/// The tinted blocks the overlay draws: their colors and sizes.
List<(Color, Size)> _tints(WidgetTester tester) {
  final marks = find.descendant(
    of: find.byType(ProposalOverlay),
    matching: find.byWidgetPredicate(
      (widget) =>
          widget is DecoratedBox &&
          widget.decoration is BoxDecoration &&
          (widget.decoration as BoxDecoration).borderRadius ==
              BorderRadius.circular(ProposalOverlay.tintRadius),
    ),
  );
  return [
    for (final element in marks.evaluate())
      (
        ((element.widget as DecoratedBox).decoration as BoxDecoration).color!,
        element.size!,
      ),
  ];
}

final Color _added = RgColors.statusSuccess.withValues(
  alpha: ProposalOverlay.addedTint,
);
final Color _removed = RgColors.statusDanger.withValues(
  alpha: ProposalOverlay.removedTint,
);

Finder get _popover => find.text('Lead with the result');

void main() {
  group('the banner', () {
    testWidgets('says who proposed how many changes to which version and '
        'offers Reject all, Next change and Accept all', (tester) async {
      await _open(tester);
      expect(
        find.text('Claude Code proposed 6 changes to "Senior"'),
        findsOneWidget,
      );
      for (final label in ['Reject all', 'Next change', 'Accept all']) {
        expect(find.text(label), findsOneWidget);
      }
      await closeApp(tester);
    });

    testWidgets('sits over the top of the canvas, 40 px high, under the title '
        'bar', (tester) async {
      await _open(tester);
      final banner = find.ancestor(
        of: find.text('Accept all'),
        matching: find.byType(Container),
      );
      final rect = tester.getRect(banner.last);
      expect(rect.height, 40);
      expect(rect.top, 44);
      await closeApp(tester);
    });

    testWidgets('is not there without a proposal', (tester) async {
      final core = _serverOn(sampleEditorCore());
      await pumpApp(tester, core);
      expect(find.text('Accept all'), findsNothing);
      expect(find.byType(PageEditingSurface), findsWidgets);
      await closeApp(tester);
    });
  });

  group('the page', () {
    testWidgets('shows the proposal in place of the resume, painted with a '
        'green block for an edit and a red one for a removal', (tester) async {
      await _open(tester);
      final tints = _tints(tester);
      expect(tints, hasLength(2));
      expect(tints[0].$1, _added);
      expect(tints[1].$1, _removed);
      expect(tints[0].$2.width, closeTo(523.5 * 4 / 3, 0.01));
      expect(tints[0].$2.height, closeTo(15 * 4 / 3, 0.01));
      await closeApp(tester);
    });

    testWidgets('has the bars of the blocks at their left edges', (
      tester,
    ) async {
      await _open(tester);
      final bars = find.descendant(
        of: find.byType(ProposalOverlay),
        matching: find.byWidgetPredicate(
          (widget) =>
              widget is ColoredBox &&
              (widget.color == RgColors.statusSuccess ||
                  widget.color == RgColors.statusDanger),
        ),
      );
      expect(bars, findsNWidgets(2));
      for (final element in bars.evaluate()) {
        expect(element.size!.width, ProposalOverlay.barWidth);
        expect(element.size!.height, closeTo(15 * 4 / 3, 0.01));
      }
      await closeApp(tester);
    });

    testWidgets('cannot be edited while the proposal is shown', (tester) async {
      await _open(tester);
      expect(find.byType(PageEditingSurface), findsNothing);
      expect(find.byType(ProposalOverlay), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('draws the scene of the proposal, not the resume', (
      tester,
    ) async {
      final proposal = designProposal();
      final changed = fakeProposalPage(
        sceneJson: PageFixture.scene('classic'),
        changes: proposal.proposal.changes,
        marks: proposal.marks,
      );
      await _open(tester, proposal: changed);
      final page = tester.widget<RgPageView>(find.byType(RgPageView));
      expect(
        page.page.items.length,
        SceneDocument.parse(PageFixture.scene('classic'))
            .pages
            .first
            .items
            .length,
      );
      await closeApp(tester);
    });
  });

  group('the popover', () {
    testWidgets('shows the title and the reason of the current change with '
        'Reject and Accept', (tester) async {
      await _open(tester);
      expect(_popover, findsOneWidget);
      expect(
        find.text('Added the −85% figure from your Northwind notes.'),
        findsOneWidget,
      );
      final buttons = find.descendant(
        of: find.byType(ProposalOverlay),
        matching: find.byType(RgButton),
      );
      expect(buttons, findsNWidgets(2));
      expect(find.text('Reject'), findsOneWidget);
      expect(find.text('Accept'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('sits by its block: 37 px above the '
        'block and its right edge 19 px past the block', (tester) async {
      await _open(tester);
      final page = tester.getTopLeft(find.byType(RgPageView));
      final popover = tester.getRect(
        find.ancestor(of: _popover, matching: find.byType(Container)).first,
      );
      expect(popover.width, closeTo(300, 0.001));
      expect(popover.top - page.dy, closeTo(190.5 * 4 / 3 - 37, 0.5));
      expect(popover.right - page.dx, closeTo((36 + 523.5) * 4 / 3 + 19, 0.5));
      await closeApp(tester);
    });

    testWidgets('Esc closes it and Next change opens it again', (tester) async {
      await _open(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);
      expect(_popover, findsNothing);
      await tester.tap(find.text('Next change'));
      await settle(tester);
      expect(find.text('Drop the long first bullet'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('a change the document moved away from says why and cannot '
        'be accepted', (tester) async {
      final proposal = designProposal(staleFirst: 'The text was edited since.');
      final (_, core) = await _open(tester, proposal: proposal);
      expect(find.text('The text was edited since.'), findsOneWidget);
      await tester.tap(find.text('Accept'));
      await settle(tester);
      expect(core.library.proposalDecisions, isEmpty);
      await closeApp(tester);
    });
  });

  group('Next change', () {
    testWidgets('goes through the changes in order and starts again after '
        'the last', (tester) async {
      await _open(tester);
      final titles = <String>[];
      for (var i = 0; i < 7; i++) {
        final title = tester
            .widget<ProposalOverlay>(find.byType(ProposalOverlay))
            .review
            .currentChange!
            .title;
        titles.add(title);
        await tester.tap(find.text('Next change'));
        await settle(tester);
      }
      expect(titles, [
        'Lead with the result',
        'Drop the long first bullet',
        'Hide Projects in Senior',
        'Try the Classic theme',
        'Add a version for Stripe',
        'Show Languages',
        'Lead with the result',
      ]);
      await closeApp(tester);
    });

    testWidgets('a change without a block shows its popover at the top of '
        'the page', (tester) async {
      await _open(tester);
      for (var i = 0; i < 2; i++) {
        await tester.tap(find.text('Next change'));
        await settle(tester);
      }
      final page = tester.getTopLeft(find.byType(RgPageView));
      final popover = tester.getRect(
        find
            .ancestor(
              of: find.text('Hide Projects in Senior'),
              matching: find.byType(Container),
            )
            .first,
      );
      expect(popover.top - page.dy, ProposalOverlay.popoverMargin);
      await closeApp(tester);
    });
  });

  group('deciding', () {
    testWidgets('Accept takes the change and moves on to the next one', (
      tester,
    ) async {
      final (_, core) = await _open(tester);
      await tester.tap(find.text('Accept'));
      await settle(tester);
      expect(core.library.proposalDecisions, ['accept 0']);
      expect(_popover, findsNothing);
      expect(find.text('Drop the long first bullet'), findsOneWidget);
      expect(_tints(tester), hasLength(1));
      expect(_tints(tester).single.$1, _removed);
      expect(find.text('Claude Code proposed 6 changes to "Senior"'), findsOne);
      await closeApp(tester);
    });

    testWidgets('Reject leaves the change out and moves on', (tester) async {
      final (_, core) = await _open(tester);
      await tester.tap(find.text('Reject'));
      await settle(tester);
      expect(core.library.proposalDecisions, ['reject 0']);
      expect(find.text('Drop the long first bullet'), findsOneWidget);
      expect(_tints(tester), hasLength(1));
      await closeApp(tester);
    });

    testWidgets('Accept all applies the changes: the page is the resume again '
        'with one undo step and a toast', (tester) async {
      final (container, core) = await _open(tester);
      await tester.tap(find.text('Accept all'));
      await settle(tester);

      expect(core.library.proposalDecisions, ['acceptAll']);
      expect(find.text('Accept all'), findsNothing);
      expect(find.byType(ProposalOverlay), findsNothing);
      expect(find.byType(PageEditingSurface), findsWidgets);
      expect(find.text('Accepted 6'), findsOneWidget);
      final editor = container.read(editorControllerProvider).value!;
      expect(editor.undoLabel, '6 changes from Claude Code');
      expect(
        tester.widget<RgPageView>(find.byType(RgPageView)).page.items.length,
        SceneDocument.parse(PageFixture.scene('classic'))
            .pages
            .first
            .items
            .length,
      );
      expect(container.read(proposalReviewProvider).value, isNull);
      await closeApp(tester);
    });

    testWidgets('Reject all leaves the resume as it is and says so', (
      tester,
    ) async {
      final (container, core) = await _open(tester);
      final before = container.read(editorControllerProvider).value!.revision;
      await tester.tap(find.text('Reject all'));
      await settle(tester);

      expect(core.library.proposalDecisions, ['rejectAll']);
      expect(find.text('Rejected 6'), findsOneWidget);
      expect(find.byType(ProposalOverlay), findsNothing);
      final editor = container.read(editorControllerProvider).value!;
      expect(editor.revision, before);
      expect(editor.undoLabel, isNull);
      await closeApp(tester);
    });

    testWidgets('the interface tour waits until the review is over', (
      tester,
    ) async {
      final core = _serverOn(proposalCore());
      core.sceneAfterProposal = PageFixture.scene('classic');
      core.settings = core.settings.copyWith(interfaceTourShown: false);
      await pumpApp(tester, core);
      expect(find.text('Reject all'), findsOneWidget);
      expect(find.text('1 OF 6'), findsNothing);

      await tester.tap(find.text('Reject all'));
      await settle(tester);
      await settle(tester);
      expect(find.text('1 OF 6'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('deciding every change one by one ends the review with the '
        'counts in a toast', (tester) async {
      final (container, core) = await _open(tester);
      for (var i = 0; i < 5; i++) {
        await tester.tap(find.text(i == 3 ? 'Reject' : 'Accept').last);
        await settle(tester);
        expect(find.text('Accept all'), findsOneWidget, reason: 'after $i');
      }
      await tester.tap(find.text('Accept').last);
      await settle(tester);

      expect(core.library.proposalDecisions, [
        'accept 0',
        'accept 1',
        'accept 2',
        'reject 3',
        'accept 4',
        'accept 5',
      ]);
      expect(find.text('Accepted 5, rejected 1'), findsOneWidget);
      expect(find.text('Accept all'), findsNothing);
      expect(
        container.read(editorControllerProvider).value!.undoLabel,
        '5 of 6 changes from Claude Code',
      );
      await closeApp(tester);
    });

    testWidgets('undo reverts the accepted changes in one step', (
      tester,
    ) async {
      final (container, core) = await _open(tester);
      await tester.tap(find.text('Accept all'));
      await settle(tester);
      core.session.undoLabel = null;
      await container.read(editorControllerProvider.notifier).undo();
      await settle(tester);
      expect(core.session.calls, contains('undo'));
      await closeApp(tester);
    });
  });

  group('a proposal that arrives', () {
    testWidgets('while the resume is open shows the banner at once', (
      tester,
    ) async {
      final core = _serverOn(sampleEditorCore());
      await pumpApp(tester, core);
      expect(find.text('Accept all'), findsNothing);

      core.library.proposals['resume000001'] = designProposal();
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.proposalArrived,
          agent: 'Claude Code',
          resumeId: 'resume000001',
          changes: 6,
        ),
      );
      await settle(tester);

      expect(find.text('Claude Code proposed 6 changes to "Senior"'), findsOne);
      expect(find.byType(PageEditingSurface), findsNothing);
      await closeApp(tester);
    });

    testWidgets('replaced by the agent shows the new one', (tester) async {
      final (_, core) = await _open(tester);
      final first = designProposal();
      core.library.proposals['resume000001'] = fakeProposalPage(
        sceneJson: first.sceneJson,
        changes: first.proposal.changes.take(2).toList(),
        marks: first.marks.take(2).toList(),
      );
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.proposalUpdated,
          resumeId: 'resume000001',
          changes: 2,
        ),
      );
      await settle(tester);
      expect(find.text('Claude Code proposed 2 changes to "Senior"'), findsOne);
      await closeApp(tester);
    });

    testWidgets('typing in a field is finished before the proposal takes '
        'the page', (tester) async {
      final core = _serverOn(
        fixtureCore(session: _EditableSession(sceneJson: PageFixture.scene())),
      );
      final container = await pumpApp(tester, core);
      await container
          .read(pageEditingProvider.notifier)
          .startEditing('header.name');
      await settle(tester);
      expect(container.read(pageEditingProvider).active, isNotNull);

      core.library.proposals['resume000001'] = designProposal();
      core.library.emitAgentEvent(
        fakeEvent(AgentEventKindView.proposalArrived, resumeId: 'resume000001'),
      );
      await settle(tester);

      expect(container.read(proposalReviewProvider).value, isNotNull);
      expect(container.read(pageEditingProvider).active, isNull);
      await closeApp(tester);
    });

    testWidgets('for a resume that is not open is a toast that opens it', (
      tester,
    ) async {
      final core = _serverOn(sampleEditorCore());
      core.library.proposals['resume000001'] = designProposal();
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.proposalArrived,
          agent: 'Claude Code',
          resumeId: 'resume000001',
          changes: 6,
        ),
      );
      await settle(tester);
      await settle(tester);

      expect(
        find.text('Claude Code proposed changes to "Data engineer"'),
        findsOneWidget,
      );
      expect(container.read(appRouteProvider), const LibraryRoute());
      await tester.tap(find.text('Open'));
      await settle(tester);
      await settle(tester);

      expect(
        container.read(appRouteProvider),
        const EditorRoute('resume000001'),
      );
      expect(
        find.text('Claude Code proposed 6 changes to "Senior"'),
        findsOneWidget,
      );
      await closeApp(tester);
    });

    testWidgets('for the open resume needs no toast', (tester) async {
      final (_, core) = await _open(tester);
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.proposalArrived,
          agent: 'Claude Code',
          resumeId: 'resume000001',
          changes: 6,
        ),
      );
      await settle(tester);
      expect(find.textContaining('proposed changes to'), findsNothing);
      await closeApp(tester);
    });
  });

  group('what agents do besides proposing', () {
    testWidgets('an edit applied automatically reloads the open resume and '
        'its undo history has the step', (tester) async {
      final core = _serverOn(sampleEditorCore());
      final container = await pumpApp(tester, core);
      final before = container.read(editorControllerProvider).value!;
      expect(before.undoLabel, isNull);

      core.session
        ..revision = before.revision + 1
        ..undoLabel = '3 changes from Claude Code'
        ..sceneJson = PageFixture.scene('classic');
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.resumeChanged,
          resumeId: 'resume000001',
          revision: before.revision + 1,
        ),
      );
      await settle(tester);

      final after = container.read(editorControllerProvider).value!;
      expect(after.revision, before.revision + 1);
      expect(after.undoLabel, '3 changes from Claude Code');
      expect(identical(after.scene, before.scene), isFalse);
      await closeApp(tester);
    });

    testWidgets('a change to another resume leaves the open one alone', (
      tester,
    ) async {
      final core = _serverOn(sampleEditorCore());
      final container = await pumpApp(tester, core);
      final before = container.read(editorControllerProvider).value!;
      core.session.revision += 1;
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.resumeChanged,
          resumeId: 'resume000002',
          revision: 5,
        ),
      );
      await settle(tester);
      expect(
        identical(
          container.read(editorControllerProvider).value!.scene,
          before.scene,
        ),
        isTrue,
      );
      await closeApp(tester);
    });

    testWidgets('a resume an agent creates appears in the library with a '
        'toast that opens it', (tester) async {
      final core = _serverOn(sampleEditorCore());
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.resumeCreated,
          agent: 'Claude Code',
          resumeId: 'resume000001',
        ),
      );
      await settle(tester);
      await settle(tester);

      expect(find.text('Claude Code created a resume'), findsOneWidget);
      await tester.tap(find.text('Open'));
      await settle(tester);
      await settle(tester);
      expect(
        container.read(appRouteProvider),
        const EditorRoute('resume000001'),
      );
      await closeApp(tester);
    });

    testWidgets('a draft an agent leaves to review is a toast that opens '
        'the review', (tester) async {
      final core = _serverOn(sampleEditorCore());
      final draft = fakePending(id: 'draft00000007', name: 'Pasted resume');
      core.library.pending[draft.id] = draft;
      final container = await pumpApp(
        tester,
        core,
        start: const LibraryRoute(),
      );
      core.library.emitAgentEvent(
        fakeEvent(
          AgentEventKindView.importCreated,
          agent: 'Claude Code',
          importId: draft.id,
        ),
      );
      await settle(tester);
      await settle(tester);

      expect(
        find.text(
          'Claude Code added "Pasted resume" to the library for review',
        ),
        findsOneWidget,
      );
      await tester.tap(find.text('Review'));
      await settle(tester);
      await settle(tester);

      expect(container.read(appRouteProvider), const ImportRoute());
      final stage = container.read(importFlowProvider);
      expect(stage, isA<ImportReviewStage>());
      expect((stage as ImportReviewStage).pending.id, draft.id);
      await closeApp(tester);
    });
  });
}
