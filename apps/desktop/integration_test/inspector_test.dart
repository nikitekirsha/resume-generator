import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_test.dart' show openSample;
import 'support/open_resume.dart' show pumpUntil;

/// Fit to the job with Undo from the toast, the parser view, Customize and the command palette,
/// all on the real core.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'fit to the job and undo, the parser view, customizing headings and the palette',
    (tester) async {
      final container = await openSample(tester);
      EditorState editor() =>
          container.read(editorControllerProvider).requireValue;
      Finder inInspector(Finder finder) =>
          find.descendant(of: find.byType(InspectorPanel), matching: finder);

      // Paste a job post, match it and fit the version to it.
      await tester.tap(inInspector(find.text('Content')));
      await tester.pump(const Duration(milliseconds: 200));
      await tester.enterText(
        find.byType(EditableText).last,
        'Data Engineer. You build pipelines with Kafka, Flink, dbt and Airflow.',
      );
      await pumpUntil(
        tester,
        () => editor().views.jobText.contains('Kafka'),
        reason: 'the job post to reach the core',
      );
      await tester.tap(find.text('Match keywords'));
      await pumpUntil(
        tester,
        () => find
            .textContaining('keywords are in this version')
            .evaluate()
            .isNotEmpty,
        reason: 'the keyword match',
      );
      final shownBefore = editor().views.included.shown;
      await tester.tap(find.text('Fit to the job'));
      await pumpUntil(
        tester,
        () => find.textContaining('Fitted to the job: ').evaluate().isNotEmpty,
        reason: 'the toast that says what was unticked',
      );
      final shownAfter = editor().views.included.shown;
      expect(shownAfter, lessThan(shownBefore));
      expect(
        find.text(
          'Fitted to the job: ${shownBefore - shownAfter} '
          '${shownBefore - shownAfter == 1 ? 'point' : 'points'} unticked.',
        ),
        findsOneWidget,
      );
      await tester.tap(find.text('Undo').last);
      await pumpUntil(
        tester,
        () => editor().views.included.shown == shownBefore,
        reason: 'the toast Undo to tick the bullets again',
      );

      // The parser view shows the core's plain text.
      await tester.tap(inInspector(find.text('Check')));
      await tester.pump(const Duration(milliseconds: 200));
      await tester.tap(find.text('View as a parser sees it'));
      await pumpUntil(
        tester,
        () => find.text('What a parser receives').evaluate().isNotEmpty,
        reason: 'the parser view',
      );
      final text = tester
          .widget<EditableText>(
            find.descendant(
              of: find.byType(RgTextArea),
              matching: find.byType(EditableText),
            ),
          )
          .controller
          .text;
      expect(text, contains('Alex Morgan'));
      expect(
        find.text(
          'Single column, selectable text, ${editor().status.words} words',
        ),
        findsOneWidget,
      );
      await tester.tap(find.text('Close'));
      await tester.pump(const Duration(milliseconds: 400));
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.text('What a parser receives'), findsNothing);

      // Section headings as chips lay the page out again.
      await tester.tap(inInspector(find.text('Design')));
      await tester.pump(const Duration(milliseconds: 200));
      await tester.tap(find.text('Customize…'));
      await tester.pump(const Duration(milliseconds: 200));
      expect(find.text('Standard · customizing'), findsOneWidget);
      final revision = editor().revision;
      final pageBefore = await _pageJson(tester, editor());
      await tester.tap(inInspector(find.text('Chip')));
      // The page is published first and the inspector's views right after it, so wait for
      // both rather than for the revision alone.
      await pumpUntil(
        tester,
        () =>
            editor().revision > revision &&
            editor().views.customization.heading == HeadingChoiceView.chip,
        reason:
            'the page laid out with chip headings and the inspector updated',
      );
      expect(editor().views.design.themeId, isNull);
      expect(editor().views.design.themeName, 'Standard');
      expect(
        await _pageJson(tester, editor()),
        isNot(pageBefore),
        reason: 'the page is drawn again with chip headings',
      );

      // ⌘K opens the palette; a section is a command that jumps to it.
      await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyK);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      await pumpUntil(
        tester,
        () => find.byType(CommandPalette).evaluate().isNotEmpty,
        reason: 'the command palette',
      );
      await tester.enterText(
        find.descendant(
          of: find.byType(CommandPalette),
          matching: find.byType(EditableText),
        ),
        'go to skills',
      );
      await tester.pump(const Duration(milliseconds: 100));
      final skills = editor().outline.sections.firstWhere(
        (row) => row.label == 'Skills',
      );
      await tester.tap(
        find.descendant(
          of: find.byType(CommandPalette),
          matching: find.text('Go to Skills'),
        ),
      );
      await pumpUntil(
        tester,
        () =>
            container.read(editorUiProvider).scrollRequest?.nodeId == skills.id,
        reason: 'the canvas to be asked to scroll to Skills',
      );
      expect(container.read(editorUiProvider).selectedSection, skills.id);
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.byType(CommandPalette), findsNothing);

      await tester.pumpWidget(const SizedBox());
    },
  );
}

/// The scene of the page as the core lays it out now.
Future<String> _pageJson(WidgetTester tester, EditorState editor) async =>
    (await tester.runAsync(() => editor.session.page()))!.sceneJson;
