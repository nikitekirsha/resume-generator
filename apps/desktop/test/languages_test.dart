import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/languages/view/resume_languages_dialog.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/versions.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

FakeResumeCore _coreWithGerman({int untranslated = 3}) {
  final core = FakeResumeCore();
  core.session.languageRowsValue = [
    core.session.languageRowsValue.first,
    LanguageRowView(
      tag: 'de',
      primary: false,
      exported: true,
      untranslated: untranslated,
    ),
  ];
  return core;
}

List<String> _calls(FakeResumeCore core) =>
    core.session.calls.where((call) => call != 'flushIfDue').toList();

Future<void> _dialogGone(WidgetTester tester) async {
  await tester.pump(const Duration(milliseconds: 300));
  await tester.pump();
}

Finder _icon(RgIcons icon) =>
    find.byWidgetPredicate((w) => w is RgIcon && w.icon == icon);

void main() {
  testWidgets(
    'the language menu marks the open language, tells how many texts another lacks and offers Edit languages',
    (tester) async {
      final core = _coreWithGerman();
      await pumpApp(tester, core);

      await tester.tap(find.text('EN'));
      await settle(tester);

      expect(find.text('English'), findsOneWidget);
      expect(find.text('German · 3 not translated'), findsOneWidget);
      expect(find.text('Edit languages...'), findsOneWidget);
      expect(
        find.descendant(
          of: find.ancestor(
            of: find.text('English'),
            matching: find.byType(RgMenuItem),
          ),
          matching: _icon(RgIcons.check),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: find.ancestor(
            of: find.text('German · 3 not translated'),
            matching: find.byType(RgMenuItem),
          ),
          matching: _icon(RgIcons.alert),
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('German · 3 not translated'));
      await settle(tester);
      expect(_calls(core), ['selectLanguage de']);

      await closeApp(tester);
    },
  );

  testWidgets('a language that lacks nothing is listed by its name only', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithGerman(untranslated: 0));

    await tester.tap(find.text('EN'));
    await settle(tester);

    expect(find.text('German'), findsOneWidget);
    expect(find.textContaining('not translated'), findsNothing);

    await closeApp(tester);
  });

  testWidgets('⌃L switches to the next language and wraps around', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    Future<void> next() async {
      await tester.sendKeyDownEvent(LogicalKeyboardKey.control);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyL);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.control);
      await settle(tester);
    }

    await next();
    expect(find.text('DE'), findsOneWidget);
    await next();
    expect(find.text('EN'), findsOneWidget);
    expect(_calls(core), ['selectLanguage de', 'selectLanguage en']);

    await closeApp(tester);
  });

  group('the Resume languages dialog', () {
    Future<FakeResumeCore> open(WidgetTester tester) async {
      final core = _coreWithGerman();
      await pumpApp(tester, core);
      await tester.tap(find.text('EN'));
      await settle(tester);
      await tester.tap(find.text('Edit languages...'));
      await settle(tester);
      return core;
    }

    testWidgets('lists each language with its status and export checkbox', (
      tester,
    ) async {
      await open(tester);

      expect(find.byType(ResumeLanguagesDialog), findsOneWidget);
      for (final text in [
        'Resume languages',
        'Each language is a separate translation of the same resume. Switch between them in the title bar.',
        'Main language of this resume',
        'Translate the texts yourself',
        'Complete',
        '3 not translated',
        'The checkbox includes a language in "Export all versions".',
        'Add a language...',
        'Done',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      expect(find.byType(RgCheckbox), findsNWidgets(2));
      expect(
        tester
            .widgetList<RgBadge>(
              find.descendant(
                of: find.byType(ResumeLanguagesDialog),
                matching: find.byType(RgBadge),
              ),
            )
            .map((badge) => badge.kind),
        [RgBadgeKind.success, RgBadgeKind.warning],
      );
      expect(
        find.bySemanticsLabel('Remove English'),
        findsNothing,
        reason: 'the main language stays',
      );

      await closeApp(tester);
    });

    testWidgets(
      'the checkbox includes or leaves out a language in the export',
      (tester) async {
        final core = await open(tester);

        await tester.tap(find.bySemanticsLabel('Export German'));
        await settle(tester);

        expect(_calls(core), contains('setExportedLanguages en'));
        expect(
          tester.widget<RgCheckbox>(find.byType(RgCheckbox).last).value,
          isFalse,
        );

        await closeApp(tester);
      },
    );

    testWidgets('adds a language chosen from the list of common languages', (
      tester,
    ) async {
      final core = await open(tester);

      await tester.tap(find.text('Add a language...'));
      await settle(tester);
      expect(find.text('French · fr'), findsOneWidget);
      expect(find.text('German · de'), findsNothing, reason: 'already added');
      expect(find.text('Portuguese (Brazil) · pt-BR'), findsOneWidget);
      await tester.tap(find.text('French · fr'));
      await settle(tester);

      expect(_calls(core), ['addLanguage fr']);
      expect(find.text('French'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets('removing a language asks first', (tester) async {
      final core = await open(tester);

      await tester.tap(find.bySemanticsLabel('Remove German'));
      await settle(tester);
      expect(find.text('Remove German?'), findsOneWidget);
      await tester.tap(find.text('Cancel'));
      await settle(tester);
      await _dialogGone(tester);
      expect(_calls(core), isEmpty);

      await tester.tap(find.bySemanticsLabel('Remove German'));
      await settle(tester);
      await tester.tap(find.text('Remove'));
      await settle(tester);

      expect(_calls(core), ['removeLanguage de']);
      expect(find.text('German'), findsNothing);

      await closeApp(tester);
    });

    testWidgets('Done closes the dialog', (tester) async {
      await open(tester);

      await tester.tap(find.text('Done'));
      await settle(tester);
      await _dialogGone(tester);

      expect(find.byType(ResumeLanguagesDialog), findsNothing);

      await closeApp(tester);
    });
  });

  group('the untranslated banner', () {
    FakeResumeCore german() {
      final core = _coreWithGerman();
      core.session
        ..untranslatedValue = const UntranslatedView(language: 'de', count: 3)
        ..untranslatedTextsValue = const [
          UntranslatedTextView(field: 'section0001.prose', text: 'Summary'),
          UntranslatedTextView(
            field: 'entry00001.organization',
            text: 'Northwind Logistics',
          ),
          UntranslatedTextView(field: 'group00001.group_label', text: 'Skills'),
        ];
      return core;
    }

    testWidgets('names the texts and offers Review', (tester) async {
      await pumpApp(tester, german());

      expect(
        find.text(
          '3 texts are not translated to German: "Summary", "Northwind Logistics", "Skills"',
        ),
        findsOneWidget,
      );
      expect(find.text('Review'), findsOneWidget);

      await closeApp(tester);
    });

    testWidgets(
      'Review goes to the first text, Next to the next one and around',
      (tester) async {
        final core = german();
        final container = await pumpApp(tester, core);
        String? scrolledTo() =>
            container.read(editorUiProvider).scrollRequest?.nodeId;

        await tester.tap(find.text('Review'));
        await settle(tester);
        expect(scrolledTo(), 'section0001');
        expect(find.text('Review'), findsNothing);

        await tester.tap(find.text('Next'));
        await settle(tester);
        expect(scrolledTo(), 'entry00001');
        await tester.tap(find.text('Next'));
        await settle(tester);
        expect(scrolledTo(), 'group00001');
        await tester.tap(find.text('Next'));
        await settle(tester);
        expect(scrolledTo(), 'section0001');

        await closeApp(tester);
      },
    );

    testWidgets('says "text is" for a single text', (tester) async {
      final core = german();
      core.session
        ..untranslatedValue = const UntranslatedView(language: 'de', count: 1)
        ..untranslatedTextsValue = const [
          UntranslatedTextView(field: 'section0001.prose', text: 'Summary'),
        ];
      await pumpApp(tester, core);

      expect(
        find.text('1 text is not translated to German: "Summary"'),
        findsOneWidget,
      );

      await closeApp(tester);
    });
  });
}
