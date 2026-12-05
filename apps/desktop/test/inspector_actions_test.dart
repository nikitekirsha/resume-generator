import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/controller/theme_files.dart';
import 'package:resume_generator/features/inspector/view/custom_accent_popover.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/inspector_actions.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

Finder _inInspector(Finder finder) =>
    find.descendant(of: find.byType(InspectorPanel), matching: finder);

Future<void> _openTab(WidgetTester tester, String label) async {
  await tester.tap(_inInspector(find.text(label)));
  await settle(tester);
}

const _match = KeywordMatchView(
  matched: 18,
  matchedKeywords: ['Python', 'dbt'],
  total: 26,
  titleMissing: ['Staff'],
  missing: ['Terraform', 'Airflow'],
  elsewhere: [HiddenKeywordView(keyword: 'Spark', place: 'Brightpath')],
);

final class _FakeThemeFiles implements ThemeFiles {
  String? savePath = '/tmp/standard.json';
  String? openPath = '/tmp/mine.json';
  final List<String> suggested = [];

  @override
  Future<String?> chooseSavePath(String suggestedName) async {
    suggested.add(suggestedName);
    return savePath;
  }

  @override
  Future<String?> chooseOpenPath() async => openPath;
}

/// Records what is put on the clipboard.
List<String> _captureClipboard(WidgetTester tester) {
  final copied = <String>[];
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
    SystemChannels.platform,
    (call) async {
      if (call.method == 'Clipboard.setData') {
        copied.add((call.arguments as Map)['text'] as String);
      }
      return null;
    },
  );
  addTearDown(
    () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      null,
    ),
  );
  return copied;
}

/// What the core was asked to do, without the autosave timer's calls.
List<String> _intents(FakeResumeCore core) => [
  for (final call in core.session.calls)
    if (call != 'flushIfDue') call,
];

Future<FakeResumeCore> _withMatch(WidgetTester tester) async {
  final core = FakeResumeCore();
  core.session.match = _match;
  core.session.job = 'Staff Data Engineer';
  await pumpApp(tester, core);
  await _openTab(tester, 'Content');
  await tester.tap(find.text('Match keywords'));
  await settle(tester);
  return core;
}

void main() {
  group('keyword match', () {
    testWidgets('the cross on a keyword stops counting it and the word goes', (
      tester,
    ) async {
      final core = await _withMatch(tester);
      expect(find.text('Terraform'), findsOneWidget);

      await tester.tap(find.bySemanticsLabel('Do not count this word').first);
      await settle(tester);

      expect(core.session.calls, contains('ignoreKeyword Terraform true'));
      expect(find.text('Terraform'), findsNothing);
      expect(find.text('NOT IN THE RESUME · 1'), findsOneWidget);
      expect(find.text('18 of 25 keywords are in this version'), findsOne);

      await closeApp(tester);
    });

    testWidgets('Include shows the hidden entry and the row leaves the list', (
      tester,
    ) async {
      final core = await _withMatch(tester);
      expect(
        find.text('YOU HAVE IT, BUT NOT IN THIS VERSION · 1'),
        findsOneWidget,
      );

      await tester.tap(find.text('Include'));
      await settle(tester);

      expect(core.session.calls, contains('includeKeyword Spark'));
      expect(find.text('Spark · in "Brightpath"'), findsNothing);
      expect(find.text('19 of 26 keywords are in this version'), findsOne);

      await closeApp(tester);
    });

    testWidgets('Matches lists the keywords the version has when opened', (
      tester,
    ) async {
      await _withMatch(tester);
      expect(find.text('Matches · 2'), findsOneWidget);
      expect(find.text('Python'), findsNothing);

      await tester.tap(find.text('Matches · 2'));
      await settle(tester);

      expect(find.text('Python'), findsOneWidget);
      expect(find.text('dbt'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets(
      'Fit to the job unticks in one step and the toast undoes the whole step',
      (tester) async {
        final core = await _withMatch(tester);

        await tester.tap(find.text('Fit to the job'));
        await settle(tester);

        expect(core.session.calls, contains('fitToJob'));
        expect(
          find.text('Fitted to the job: 6 points unticked.'),
          findsOneWidget,
        );

        await tester.tap(find.text('Undo').last);
        await settle(tester);
        expect(_intents(core).last, 'undo');

        await closeApp(tester);
      },
    );

    testWidgets('Fit to the job says so when nothing is left to untick', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.session.match = _match;
      core.session.job = 'Staff Data Engineer';
      core.session.fitUnticked = 0;
      await pumpApp(tester, core);
      await _openTab(tester, 'Content');
      await tester.tap(find.text('Match keywords'));
      await settle(tester);

      await tester.tap(find.text('Fit to the job'));
      await settle(tester);

      expect(find.textContaining('Nothing to untick'), findsOneWidget);

      await closeApp(tester);
    });
  });

  group('check buttons', () {
    testWidgets(
      'View as a parser sees it opens the plain text with its footer and Copy',
      (tester) async {
        final copied = _captureClipboard(tester);
        final core = FakeResumeCore();
        core.session.plainTextValue = 'Alex Morgan\nSenior Data Engineer';
        await pumpApp(tester, core);
        await _openTab(tester, 'Check');

        await tester.tap(find.text('View as a parser sees it'));
        await settle(tester);

        expect(find.text('What a parser receives'), findsOneWidget);
        expect(
          find.textContaining('The PDF as plain text in reading order'),
          findsOneWidget,
        );
        expect(
          find.text('Single column, selectable text, 195 words'),
          findsOneWidget,
        );
        final field = tester.widget<EditableText>(
          find.descendant(
            of: find.byType(RgTextArea),
            matching: find.byType(EditableText),
          ),
        );
        expect(field.controller.text, 'Alex Morgan\nSenior Data Engineer');
        expect(field.readOnly, isTrue);

        await tester.tap(find.text('Copy the text'));
        await settle(tester);
        await tester.pump(const Duration(milliseconds: 400));

        expect(copied, ['Alex Morgan\nSenior Data Engineer']);
        expect(find.text('What a parser receives'), findsNothing);
        expect(find.text('Copied'), findsOneWidget);

        await closeApp(tester);
      },
    );

    testWidgets('Close leaves the parser view without copying', (tester) async {
      final copied = _captureClipboard(tester);
      await pumpApp(tester, FakeResumeCore());
      await _openTab(tester, 'Check');
      await tester.tap(find.text('View as a parser sees it'));
      await settle(tester);

      await tester.tap(find.text('Close'));
      await settle(tester);
      await tester.pump(const Duration(milliseconds: 400));

      expect(find.text('What a parser receives'), findsNothing);
      expect(copied, isEmpty);

      await closeApp(tester);
    });
  });

  group('customize', () {
    Future<_FakeThemeFiles> openPanel(
      WidgetTester tester,
      FakeResumeCore core,
    ) async {
      final files = _FakeThemeFiles();
      await pumpApp(
        tester,
        core,
        overrides: [themeFilesProvider.overrideWithValue(files)],
      );
      await tester.tap(find.text('Customize...'));
      await settle(tester);
      return files;
    }

    testWidgets('Customize... opens the panel with the values of the theme', (
      tester,
    ) async {
      await openPanel(tester, FakeResumeCore());

      for (final text in [
        'Standard · customizing',
        'Save as...',
        'SECTION HEADINGS',
        'Rule',
        'Caps',
        'Standard',
        'Chip',
        'BULLETS',
        'SPACING',
        'Section gap',
        '14 pt',
        'Line height',
        '1.45',
      ]) {
        expect(_inInspector(find.text(text)), findsWidgets, reason: text);
      }
      expect(_inInspector(find.text('THEME')), findsNothing);

      await closeApp(tester);
    });

    testWidgets('the back arrow returns to the Design tab', (tester) async {
      final container = await pumpApp(tester, FakeResumeCore());
      await tester.tap(find.text('Customize...'));
      await settle(tester);
      expect(container.read(editorUiProvider).customizing, isTrue);

      await tester.tap(find.bySemanticsLabel('Back to the design'));
      await settle(tester);

      expect(container.read(editorUiProvider).customizing, isFalse);
      expect(_inInspector(find.text('THEME')), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('section headings, bullet and sliders customize the theme', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await openPanel(tester, core);

      await tester.tap(_inInspector(find.text('Chip')));
      await settle(tester);
      expect(_intents(core).last, 'customize chip null');
      expect(core.session.customizationValue.heading, HeadingChoiceView.chip);

      await tester.tap(_inInspector(find.text('Caps')));
      await settle(tester);
      expect(core.session.customizationValue.heading, HeadingChoiceView.caps);

      final gap = _inInspector(find.byType(RgSlider)).first;
      await tester.tapAt(tester.getRect(gap).bottomCenter - const Offset(0, 7));
      await settle(tester);
      expect(core.session.customizationValue.sectionGap, 20);

      await tester.tap(_inInspector(find.text('• Dot')));
      await settle(tester);
      await tester.tap(find.text('– Dash'));
      await settle(tester);
      expect(core.session.customizationValue.bullet, BulletView.dash);

      await closeApp(tester);
    });

    testWidgets('Save as... writes the theme where the save panel says', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final files = await openPanel(tester, core);

      await tester.tap(find.text('Save as...'));
      await settle(tester);

      expect(files.suggested, ['Standard']);
      expect(
        core.session.calls,
        contains('saveTheme /tmp/standard.json Standard'),
      );
      expect(find.text('Theme saved'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('a canceled save panel writes nothing', (tester) async {
      final core = FakeResumeCore();
      final files = await openPanel(tester, core);
      files.savePath = null;

      await tester.tap(find.text('Save as...'));
      await settle(tester);

      expect(core.session.savedThemes, isEmpty);
      expect(find.text('Theme saved'), findsNothing);

      await closeApp(tester);
    });

    testWidgets('an imported theme appears in the Theme select as custom', (
      tester,
    ) async {
      final core = FakeResumeCore();
      await openPanel(tester, core);

      await tester.tap(find.text('Import theme...'));
      await settle(tester);
      expect(core.session.calls, contains('importTheme /tmp/mine.json'));

      await tester.tap(find.bySemanticsLabel('Back to the design'));
      await settle(tester);
      expect(_inInspector(find.text('Imported (custom)')), findsOneWidget);

      await closeApp(tester);
    });
  });

  group('custom accent', () {
    testWidgets(
      'the Custom... swatch opens a picker whose hex field checks the color',
      (tester) async {
        final core = FakeResumeCore();
        await pumpApp(tester, core);

        await tester.tap(find.bySemanticsLabel('Custom...'));
        await settle(tester);
        expect(find.byType(RgColorPicker), findsOneWidget);
        expect(find.bySemanticsLabel('Hex color'), findsOneWidget);

        await tester.enterText(find.byType(EditableText).last, '#33');
        await settle(tester);
        expect(find.text('Use a color like #2F6BDB'), findsOneWidget);
        expect(core.session.designValue.accent, AccentView.themeDefault);

        await tester.enterText(find.byType(EditableText).last, '336699');
        await settle(tester);
        expect(find.text('Use a color like #2F6BDB'), findsNothing);
        expect(core.session.designValue.accent, AccentView.custom);
        expect(core.session.designValue.customAccent, '#336699');

        await closeApp(tester);
      },
    );

    testWidgets(
      'a click in the color area sets the custom accent and its hex',
      (tester) async {
        final core = FakeResumeCore();
        await pumpApp(tester, core);
        await tester.tap(find.bySemanticsLabel('Custom...'));
        await settle(tester);

        final area = find.bySemanticsLabel('Saturation and brightness');
        await tester.tapAt(tester.getTopRight(area) - const Offset(1, -1));
        await settle(tester);

        final hex = core.session.designValue.customAccent!;
        expect(core.session.designValue.accent, AccentView.custom);
        expect(find.text(hex), findsOneWidget);
        expect(HSVColor.fromColor(colorOfHex(hex)).value, closeTo(1, 0.01));

        await closeApp(tester);
      },
    );

    testWidgets('a hue preset sets the custom accent', (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      await tester.tap(find.bySemanticsLabel('Custom...'));
      await settle(tester);

      await tester.tap(find.bySemanticsLabel('Cyan'));
      await settle(tester);

      expect(core.session.designValue.customAccent, '#0E7490');

      await closeApp(tester);
    });

    testWidgets('a custom accent selects the Custom... swatch', (tester) async {
      final core = FakeResumeCore();
      core.session.designValue = const DesignView(
        themeId: 'standard',
        themeName: 'Standard',
        page: PageSizeView.a4,
        density: DensityView.regular,
        fitToOnePage: false,
        accent: AccentView.custom,
        customAccent: '#336699',
      );
      await pumpApp(tester, core);

      final picker = tester.widget<RgSwatchPicker<AccentView>>(
        find.byType(RgSwatchPicker<AccentView>),
      );
      expect(picker.customSelected, isTrue);
      expect(picker.value, isNull);

      await closeApp(tester);
    });

    test('hex colors are normalized and anything else is refused', () {
      expect(normalizeHexColor('#2f6bdb'), '#2F6BDB');
      expect(normalizeHexColor(' 2F6BDB '), '#2F6BDB');
      expect(normalizeHexColor('#2F6BD'), isNull);
      expect(normalizeHexColor('#GGGGGG'), isNull);
      expect(normalizeHexColor('red'), isNull);
      expect(hexOfColor(const Color(0x802F6BDB)), '#2F6BDB');
      expect(hexOfColor(const Color(0xFF00000A)), '#00000A');
    });
  });
}
