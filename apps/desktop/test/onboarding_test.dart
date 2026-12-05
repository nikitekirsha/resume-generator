import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/features/onboarding/controller/onboarding_controller.dart';
import 'package:resume_generator/features/page_controls/controller/phone_region.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_library.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

/// A fresh installation: the settings say the onboarding is not done.
FakeResumeCore _fresh() => FakeResumeCore()..settings = freshSettings();

Future<void> _continue(WidgetTester tester) async {
  await tester.tap(find.text('Continue'));
  await settle(tester);
}

void main() {
  testWidgets(
    'a fresh installation starts on the onboarding, not the library',
    (tester) async {
      final container = await pumpApp(tester, _fresh(), start: null);
      expect(container.read(appRouteProvider), const OnboardingRoute());
      expect(
        find.text('Bring the resume you already have, or start from scratch'),
        findsOneWidget,
      );
      await closeApp(tester);
    },
  );

  testWidgets('after the onboarding the window starts on the library', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore(), start: null);
    expect(container.read(appRouteProvider), const LibraryRoute());
    await closeApp(tester);
  });

  group('step 1', () {
    testWidgets(
      'shows the design texts with three ways to start, numbered 1 to 3',
      (tester) async {
        await pumpApp(tester, _fresh(), start: null);
        for (final text in [
          'WELCOME',
          'Bring the resume you already have, or start from scratch',
          'Write it once, keep a version for every job, and export a PDF that '
              'people and screening software both read correctly.',
          'Everything stays on this Mac. No account.',
          'HOW DO YOU WANT TO START?',
          'Import a resume',
          'PDF, DOCX, plain text, or LinkedIn data ZIP',
          '1',
          'Have an agent draft it',
          'Claude Code, Cursor and others, over a local connection',
          '2',
          'Start with a blank page',
          'Type your name and build from there',
          '3',
          'Skip, open the library',
          'Continue',
        ]) {
          expect(find.text(text), findsOneWidget, reason: text);
        }
        await closeApp(tester);
      },
    );

    testWidgets('the keys 1, 2 and 3 choose a way to start', (tester) async {
      final container = await pumpApp(tester, _fresh(), start: null);
      expect(
        container.read(onboardingProvider).start,
        OnboardingStart.importResume,
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.digit2);
      await settle(tester);
      expect(container.read(onboardingProvider).start, OnboardingStart.agent);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit3);
      await settle(tester);
      expect(
        container.read(onboardingProvider).start,
        OnboardingStart.blankPage,
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.digit1);
      await settle(tester);
      expect(
        container.read(onboardingProvider).start,
        OnboardingStart.importResume,
      );
      await closeApp(tester);
    });

    testWidgets('Skip opens the library and the onboarding is done', (
      tester,
    ) async {
      final core = _fresh();
      final container = await pumpApp(tester, core, start: null);
      await tester.tap(find.text('Skip, open the library'));
      await settle(tester);
      expect(container.read(appRouteProvider), const LibraryRoute());
      expect(settingsOf(container).onboardingCompleted, isTrue);
      expect(core.savedSettings.last.onboardingCompleted, isTrue);
      expect(settingsOf(container).general.paperSize, PageSizeView.a4);
      await closeApp(tester);
    });
  });

  group('example resumes', () {
    testWidgets('a new library opens with the example resumes', (tester) async {
      final core = _fresh();
      core.library.entries.clear();
      await pumpApp(tester, core, start: null);

      await tester.tap(find.text('Skip, open the library'));
      await settle(tester);

      for (final name in FakeLibrary.exampleNames) {
        expect(find.text(name), findsOneWidget);
      }
      await closeApp(tester);
    });

    testWidgets('a library with resumes gets no examples', (tester) async {
      final core = _fresh();
      final before = core.library.entries.length;
      await pumpApp(tester, core, start: null);

      await tester.tap(find.text('Skip, open the library'));
      await settle(tester);

      expect(core.library.calls, contains('addExamplesIfEmpty'));
      expect(core.library.entries.length, before);
      expect(find.textContaining('Example:'), findsNothing);
      await closeApp(tester);
    });

    testWidgets('the examples come before a blank resume started from the '
        'onboarding', (tester) async {
      final core = _fresh();
      core.library.entries.clear();
      await pumpApp(tester, core, start: null);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit3);
      await _continue(tester);
      await tester.tap(find.text('Open Resume Generator'));
      await settle(tester);
      await settle(tester);

      final calls = core.library.calls;
      expect(
        calls.indexOf('addExamplesIfEmpty'),
        lessThan(calls.indexOf('createBlank  en')),
      );
      expect(core.library.entries.length, FakeLibrary.exampleNames.length + 1);
      await closeApp(tester);
    });
  });

  group('step 2', () {
    testWidgets('shows the design texts with the agents switch off', (
      tester,
    ) async {
      await pumpApp(tester, _fresh(), start: null);
      await _continue(tester);
      for (final text in [
        'STEP 2 OF 2',
        'Two quick defaults',
        'Change any of this later in Settings.',
        'Paper size',
        'A4',
        'US Letter',
        'Phone region',
        'Allow agents on this Mac',
        'Lets tools like Claude Code propose edits. Each one is reviewed by you. '
            'Off is fine.',
        'Back',
        'Open Resume Generator',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isFalse);
      await closeApp(tester);
    });

    testWidgets('Back returns to step 1', (tester) async {
      await pumpApp(tester, _fresh(), start: null);
      await _continue(tester);
      await tester.tap(find.text('Back'));
      await settle(tester);
      expect(find.text('HOW DO YOU WANT TO START?'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('the paper starts as A4 in a region that uses A4', (
      tester,
    ) async {
      final container = await pumpApp(
        tester,
        _fresh(),
        start: null,
        overrides: [systemRegionProvider.overrideWithValue('DE')],
      );
      expect(container.read(onboardingProvider).paperSize, PageSizeView.a4);
      await closeApp(tester);
    });

    testWidgets('the paper starts as US Letter in Canada, Mexico and the '
        'Philippines', (tester) async {
      for (final region in ['US', 'CA', 'MX', 'PH']) {
        final container = await pumpApp(
          tester,
          _fresh(),
          start: null,
          overrides: [systemRegionProvider.overrideWithValue(region)],
        );
        expect(
          container.read(onboardingProvider).paperSize,
          PageSizeView.usLetter,
          reason: region,
        );
        await closeApp(tester);
      }
    });

    testWidgets('the system region names itself in the phone region select', (
      tester,
    ) async {
      await pumpApp(
        tester,
        _fresh(),
        start: null,
        overrides: [systemRegionProvider.overrideWithValue('DE')],
      );
      await _continue(tester);
      expect(find.text('Germany (+49), from your system'), findsOneWidget);
      await closeApp(tester);
    });
  });

  group('Open Resume Generator', () {
    testWidgets('saves the chosen defaults and shows the import screen after '
        '"Import a resume"', (tester) async {
      final core = _fresh();
      final container = await pumpApp(
        tester,
        core,
        start: null,
        overrides: [systemRegionProvider.overrideWithValue('DE')],
      );
      await _continue(tester);
      await tester.tap(find.text('US Letter'));
      await tester.tap(find.byType(RgSelect<String?>));
      await tester.pump(const Duration(milliseconds: 100));
      await tester.tap(find.text('France (+33)'));
      await afterTransition(tester);
      await tester.tap(find.text('Open Resume Generator'));
      await settle(tester);

      final settings = settingsOf(container);
      expect(settings.onboardingCompleted, isTrue);
      expect(settings.general.paperSize, PageSizeView.usLetter);
      expect(settings.general.phoneRegion, 'FR');
      expect(core.savedSettings.last.general.phoneRegion, 'FR');
      expect(container.read(appRouteProvider), const ImportRoute());
      expect(container.read(importFlowProvider), isA<ImportDropStage>());
      await closeApp(tester);
    });

    testWidgets('opens a new blank resume in the editor after "Start with a '
        'blank page", made with the chosen paper', (tester) async {
      final core = _fresh();
      final container = await pumpApp(tester, core, start: null);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit3);
      await _continue(tester);
      await tester.tap(find.text('A4'));
      await tester.tap(find.text('Open Resume Generator'));
      await settle(tester);
      await settle(tester);

      expect(core.library.calls, contains('createBlank  en'));
      expect(
        core.library.appliedSettings.last.general.paperSize,
        PageSizeView.a4,
      );
      expect(
        container.read(appRouteProvider),
        EditorRoute(core.library.createdId),
      );
      await closeApp(tester);
    });

    testWidgets(
      'leaves the defaults and the choice alone until it is pressed',
      (tester) async {
        final core = _fresh();
        await pumpApp(tester, core, start: null);
        await _continue(tester);
        await tester.tap(find.text('A4'));
        await settle(tester);
        expect(core.savedSettings, isEmpty);
        await closeApp(tester);
      },
    );
    testWidgets('"Allow agents on this Mac" turns the agent server on in the '
        'settings', (tester) async {
      final core = _fresh();
      final container = await pumpApp(tester, core, start: null);
      await _continue(tester);
      await tester.tap(find.byType(RgSwitch));
      await settle(tester);
      expect(settingsOf(container).agents.serverOn, isFalse);
      await tester.tap(find.text('Open Resume Generator'));
      await settle(tester);

      expect(settingsOf(container).agents.serverOn, isTrue);
      expect(core.savedSettings.last.agents.serverOn, isTrue);
      expect(core.library.agentServerFolders, ['/data']);
      await closeApp(tester);
    });

    testWidgets('the switch stays off by default and Skip leaves the server '
        'off', (tester) async {
      final core = _fresh();
      final container = await pumpApp(tester, core, start: null);
      await _continue(tester);
      expect(container.read(onboardingProvider).allowAgents, isFalse);
      await tester.tap(find.text('Back'));
      await settle(tester);
      await tester.tap(find.text('Skip, open the library'));
      await settle(tester);
      expect(settingsOf(container).agents.serverOn, isFalse);
      await closeApp(tester);
    });

    testWidgets('"Have an agent draft it" turns the agents switch on and opens '
        'Settings → Agents once the onboarding is done', (tester) async {
      final core = _fresh();
      final container = await pumpApp(tester, core, start: null);
      await tester.sendKeyEvent(LogicalKeyboardKey.digit2);
      await _continue(tester);
      expect(tester.widget<RgSwitch>(find.byType(RgSwitch)).value, isTrue);
      await tester.tap(find.text('Open Resume Generator'));
      await settle(tester);

      expect(container.read(appRouteProvider), const LibraryRoute());
      final panel = container.read(settingsPanelProvider);
      expect(panel.open, isTrue);
      expect(panel.pane, SettingsPane.agents);
      expect(find.text('Run the local agent server'), findsOneWidget);
      await closeApp(tester);
    });
  });
}
