import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/tour/controller/interface_tour_controller.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';
import 'package:resume_generator/features/tour/view/interface_tour_overlay.dart';
import 'package:resume_generator/features/tour/view/tour_target_marker.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:resume_generator/shell/commands/command_palette.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/design_core.dart';
import 'support/fake_resume_core.dart';
import 'support/fixture_core.dart';
import 'support/pump_app.dart';

const _titles = [
  'Your resume, part by part',
  'Edit right on the page',
  'One resume, several languages',
  'Design, content, check',
  'Everything from the keyboard',
  'Export when you’re ready',
];

FakeResumeCore _coreWithTourDue() =>
    FakeResumeCore()
      ..settings = settledSettings().copyWith(interfaceTourShown: false);

Future<void> _press(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyEvent(key);
  await settle(tester);
}

Future<void> _next(WidgetTester tester) async {
  await tester.tap(find.text('Next'));
  await settle(tester);
}

void main() {
  testWidgets('the tour points at a part that appears after it started', (
    tester,
  ) async {
    final showTarget = ValueNotifier(false);
    addTearDown(showTarget.dispose);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          shortcutMapProvider.overrideWithValue(const ShortcutMap.defaults()),
        ],
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: MediaQuery(
            data: const MediaQueryData(size: Size(800, 600)),
            child: Overlay(
              initialEntries: [
                OverlayEntry(
                  builder: (_) => Stack(
                    children: [
                      ValueListenableBuilder(
                        valueListenable: showTarget,
                        builder: (_, show, _) => show
                            ? const Positioned(
                                left: 0,
                                top: 0,
                                width: 240,
                                height: 600,
                                child: TourTargetMarker(
                                  target: TourTarget.outline,
                                  child: SizedBox.expand(),
                                ),
                              )
                            : const SizedBox.shrink(),
                      ),
                      const Positioned.fill(
                        child: InterfaceTourOverlay(step: 0),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await settle(tester);
    expect(tester.widget<RgSpotlight>(find.byType(RgSpotlight)).target, isNull);

    showTarget.value = true;
    await settle(tester);
    expect(
      tester.widget<RgSpotlight>(find.byType(RgSpotlight)).target,
      const Rect.fromLTWH(0, 0, 240, 600),
    );
    await closeApp(tester);
  });

  testWidgets('the tour starts the first time the editor opens', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithTourDue());
    expect(find.text('1 OF 6'), findsOneWidget);
    expect(find.text(_titles[0]), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the tour is remembered as shown in the settings', (
    tester,
  ) async {
    final core = _coreWithTourDue();
    final container = await pumpApp(tester, core);
    expect(container.read(currentSettingsProvider).interfaceTourShown, isTrue);
    await container.read(settingsProvider.notifier).saved;
    expect(core.savedSettings.last.interfaceTourShown, isTrue);
    await closeApp(tester);
  });

  testWidgets('a tour that was shown does not start again', (tester) async {
    await pumpApp(tester, FakeResumeCore());
    expect(find.text('1 OF 6'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('the tour waits for the onboarding to be done', (tester) async {
    final core = FakeResumeCore()..settings = freshSettings();
    await pumpApp(tester, core);
    expect(find.text('1 OF 6'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('Next walks through the six steps in order and Done ends it', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithTourDue());
    for (var step = 0; step < _titles.length; step++) {
      expect(find.text('${step + 1} OF 6'), findsOneWidget);
      expect(find.text(_titles[step]), findsOneWidget);
      if (step < _titles.length - 1) {
        expect(find.text('Done'), findsNothing);
        await _next(tester);
      }
    }
    expect(find.text('Next'), findsNothing);
    await tester.tap(find.text('Done'));
    await settle(tester);
    expect(find.text('6 OF 6'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('Back returns to the previous step and is off on the first', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithTourDue());
    final back = find.widgetWithText(RgButton, 'Back');
    expect(tester.widget<RgButton>(back).onPressed, isNull);
    await _next(tester);
    expect(find.text('2 OF 6'), findsOneWidget);
    await tester.tap(back);
    await settle(tester);
    expect(find.text('1 OF 6'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('Skip ends the tour', (tester) async {
    await pumpApp(tester, _coreWithTourDue());
    await tester.tap(find.text('Skip'));
    await settle(tester);
    expect(find.text('1 OF 6'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('the arrow keys and Return move between steps and Esc skips', (
    tester,
  ) async {
    await pumpApp(tester, _coreWithTourDue());
    await _press(tester, LogicalKeyboardKey.arrowRight);
    expect(find.text('2 OF 6'), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.enter);
    expect(find.text('3 OF 6'), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.arrowLeft);
    expect(find.text('2 OF 6'), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.escape);
    expect(find.text('2 OF 6'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('focus moves into the popover and returns when the tour ends', (
    tester,
  ) async {
    final core = _coreWithTourDue();
    final container = await pumpApp(tester, core);
    expect(
      find.descendant(
        of: find.byType(RgSpotlight),
        matching: find.byType(Focus),
      ),
      findsWidgets,
    );
    final focused = FocusManager.instance.primaryFocus!;
    expect(
      focused.ancestors.any((node) => node.debugLabel == 'interface tour') ||
          focused.debugLabel == 'interface tour',
      isTrue,
    );
    container.read(interfaceTourProvider.notifier).skip();
    await settle(tester);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      isNot('interface tour'),
    );
    await closeApp(tester);
  });

  testWidgets('the texts show the shortcuts of the platform', (tester) async {
    await pumpApp(tester, _coreWithTourDue());
    await _next(tester);
    expect(find.textContaining('⌘Z undoes anything.'), findsOneWidget);
    await _next(tester);
    await _next(tester);
    await _next(tester);
    expect(find.textContaining('Press ⌘K to jump'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the palette command Take the interface tour starts it again', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());
    await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyK);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.enterText(
      find.descendant(
        of: find.byType(CommandPalette),
        matching: find.byType(EditableText),
      ),
      'interface tour',
    );
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.text('Take the interface tour'), findsOneWidget);
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text('1 OF 6'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('step 1 matches the design', (tester) async {
    final core = designEditorCore()
      ..settings = settledSettings().copyWith(interfaceTourShown: false);
    final container = await pumpApp(tester, core);
    container
        .read(editorUiProvider.notifier)
        .selectSection(PageFixture.nodeOfRun('Experience'));
    await settle(tester);
    await expectLater(
      find.byType(WidgetsApp),
      matchesGoldenFile('goldens/editor_interface_tour.png'),
    );
    await closeApp(tester);
  });
}
