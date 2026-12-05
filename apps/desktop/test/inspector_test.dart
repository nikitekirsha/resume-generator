import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/page_controls/controller/page_highlight.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/fixture_core.dart';
import 'support/pump_app.dart';

Finder _inInspector(Finder finder) =>
    find.descendant(of: find.byType(InspectorPanel), matching: finder);

Future<void> _openTab(WidgetTester tester, String label) async {
  await tester.tap(_inInspector(find.text(label)));
  await settle(tester);
}

void main() {
  testWidgets('the inspector has the four tabs and opens on Design', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());

    for (final label in ['Design', 'Content', 'Check', 'Agent']) {
      expect(_inInspector(find.text(label)), findsOneWidget);
    }
    expect(container.read(editorUiProvider).tab, InspectorTab.design);
    expect(tester.getSize(find.byType(InspectorPanel)).width, 288);

    await closeApp(tester);
  });

  testWidgets('the Design tab shows the design of the open version', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());

    for (final text in [
      'THEME',
      'Standard',
      'Customize...',
      'PAGE',
      'A4',
      'US Letter',
      'Density',
      'Compact',
      'Fit to one page',
      'Tightens spacing',
      'TYPE',
      'Font',
      'Theme default',
      'ACCENT',
    ]) {
      expect(_inInspector(find.text(text)), findsOneWidget, reason: text);
    }
    expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isTrue);
    expect(
      tester
          .widget<RgSwatchPicker<AccentView>>(
            find.byType(RgSwatchPicker<AccentView>),
          )
          .value,
      AccentView.themeDefault,
    );

    await closeApp(tester);
  });

  testWidgets(
    'choosing a theme sends a design intent and the page is read again',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      final pagesBefore = core.glyphBatches.length;

      await tester.tap(_inInspector(find.text('Standard')));
      await settle(tester);
      await tester.tap(find.text('Classic'));
      await settle(tester);

      expect(core.session.calls, contains('setDesign'));
      expect(core.session.designValue.themeId, 'classic');
      expect(_inInspector(find.text('Classic')), findsOneWidget);
      expect(core.session.revision, 1);
      expect(core.glyphBatches.length, greaterThanOrEqualTo(pagesBefore));

      await closeApp(tester);
    },
  );

  testWidgets('the theme list has the themes of the core', (tester) async {
    await pumpApp(tester, FakeResumeCore());

    await tester.tap(_inInspector(find.text('Standard')));
    await settle(tester);

    for (final name in ['Classic', 'Minimal']) {
      expect(find.text(name), findsOneWidget);
    }

    await closeApp(tester);
  });

  testWidgets('the page segmented control switches between A4 and US Letter', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await tester.tap(_inInspector(find.text('US Letter')));
    await settle(tester);

    expect(core.session.designValue.page, PageSizeView.usLetter);

    await closeApp(tester);
  });

  testWidgets(
    'density, fit to one page, font and accent send their own design intents',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);

      await tester.tap(_inInspector(find.text('Compact')));
      await settle(tester);
      await tester.tap(find.text('Regular'));
      await settle(tester);
      expect(core.session.designValue.density, DensityView.regular);

      await tester.tap(find.byType(RgSwitch));
      await settle(tester);
      expect(core.session.designValue.fitToOnePage, isFalse);

      await tester.tap(_inInspector(find.text('Theme default')));
      await settle(tester);
      await tester.tap(find.text('Arimo'));
      await settle(tester);
      expect(core.session.designValue.font, 'Arimo');

      await tester.tapAt(
        tester.getTopLeft(find.byType(RgSwatchPicker<AccentView>)) +
            const Offset(3 + 20 + 8 + 10, 13),
      );
      await settle(tester);
      expect(core.session.designValue.accent, AccentView.violet);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the Content tab sets the job post and shows the keyword match on request',
    (tester) async {
      final core = FakeResumeCore();
      core.session.match = const KeywordMatchView(
        matched: 18,
        matchedKeywords: ['Python', 'dbt'],
        total: 26,
        titleMissing: ['Staff'],
        missing: ['Terraform', 'Airflow'],
        elsewhere: [HiddenKeywordView(keyword: 'Spark', place: 'Brightpath')],
      );
      await pumpApp(tester, core);
      await _openTab(tester, 'Content');
      expect(find.text('TARGET A JOB'), findsOneWidget);
      expect(find.text('18 of 26 keywords are in this version'), findsNothing);

      await tester.enterText(find.byType(EditableText), 'Staff Data Engineer');
      await settle(tester);
      expect(core.session.job, 'Staff Data Engineer');

      await tester.tap(find.text('Match keywords'));
      await settle(tester);

      expect(
        find.text('18 of 26 keywords are in this version'),
        findsOneWidget,
      );
      expect(find.textContaining('Your title lacks "Staff"'), findsOneWidget);
      expect(find.text('NOT IN THE RESUME · 2'), findsOneWidget);
      expect(find.text('Terraform'), findsOneWidget);
      expect(find.text('Spark · in "Brightpath"'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets('Match keywords without a job post asks for one', (tester) async {
    await pumpApp(tester, FakeResumeCore());
    await _openTab(tester, 'Content');

    await tester.tap(find.text('Match keywords'));
    await settle(tester);

    expect(find.text('Paste a job post to see its keywords.'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets(
    'the Included tree counts what the version shows and its boxes show and hide sections',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await _openTab(tester, 'Content');

      expect(find.text('INCLUDED IN "SENIOR"'), findsOneWidget);
      expect(find.text('2 of 3'), findsOneWidget);
      final boxes = find.byType(RgCheckbox);
      expect(boxes, findsNWidgets(3));
      expect(tester.widget<RgCheckbox>(boxes.at(2)).value, isFalse);

      await tester.tap(boxes.at(2));
      await settle(tester);
      expect(core.session.calls, contains('setIncluded section0003 true'));
      expect(find.text('3 of 3'), findsOneWidget);

      await tester.tap(find.text('Summary').last);
      await settle(tester);
      expect(core.session.calls, contains('setIncluded section0001 false'));
      expect(find.text('2 of 3'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the Check tab says ready with the score, the hints and what passes',
    (tester) async {
      await pumpApp(tester, FakeResumeCore());
      await _openTab(tester, 'Check');

      expect(find.text('92'), findsWidgets);
      expect(find.text('Ready to send'), findsOneWidget);
      expect(find.textContaining('Hints, not rules.'), findsOneWidget);
      expect(find.textContaining('2 things could be better.'), findsOneWidget);
      expect(find.text('Text is selectable, single column'), findsOneWidget);
      expect(find.text('Scala is listed in Skills only'), findsOneWidget);
      expect(find.text('Back it with a bullet, or drop it.'), findsOneWidget);
      expect(find.text('View as a parser sees it'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the Check tab says not ready and lists the errors that block the PDF',
    (tester) async {
      final core = FakeResumeCore();
      core.session.report = const CheckReportView(
        score: 54,
        ready: false,
        errors: [
          FindingView(
            title: 'Add your name',
            detail: 'The header has no name.',
            target: 'header',
          ),
          FindingView(
            title: 'No sections in this version',
            detail: "Tick some in What's included.",
          ),
        ],
        hints: [FindingView(title: 'No email in the contacts', detail: 'x')],
        passes: [],
      );
      await pumpApp(tester, core);
      await _openTab(tester, 'Check');

      expect(find.text('Not ready to export'), findsOneWidget);
      expect(find.text('2 errors block the PDF, 1 hint'), findsOneWidget);
      expect(find.text('Add your name'), findsOneWidget);
      expect(find.text('No sections in this version'), findsOneWidget);
      // Only a finding with a target can be opened.
      expect(find.text('Open'), findsNWidgets(1));

      await closeApp(tester);
    },
  );

  testWidgets('Open on a finding asks the canvas to show its target', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());
    await _openTab(tester, 'Check');

    await tester.tap(find.text('Open'));
    await settle(tester);

    expect(
      container.read(editorUiProvider).scrollRequest?.nodeId,
      'section0002',
    );

    await closeApp(tester);
  });

  testWidgets('Open on a finding outlines its place on the page for a moment', (
    tester,
  ) async {
    final core = fixtureCore();
    core.session.report = CheckReportView(
      score: 80,
      ready: true,
      errors: const [],
      hints: [
        FindingView(
          title: 'A bullet without a number',
          detail: 'x',
          target: PageFixture.nodeOfRun('Experience'),
        ),
      ],
      passes: const [],
    );
    await pumpApp(tester, core);
    await _openTab(tester, 'Check');

    await tester.tap(find.text('Open'));
    await settle(tester);

    expect(find.byKey(const ValueKey('highlight')), findsOneWidget);

    await tester.pump(PageHighlight.duration);
    await settle(tester);

    expect(find.byKey(const ValueKey('highlight')), findsNothing);

    await closeApp(tester);
  });
}
