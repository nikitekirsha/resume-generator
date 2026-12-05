import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/view/general_pane.dart';
import 'package:resume_generator/features/settings/view/settings_panel.dart';
import 'package:resume_generator/features/settings/view/settings_select.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/key_events.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

Future<ProviderContainer> _pump(
  WidgetTester tester,
  FakeResumeCore core, {
  SettingsPane pane = SettingsPane.general,
}) async {
  final container = await pumpApp(tester, core, start: const LibraryRoute());
  await openSettingsPane(tester, container, pane);
  return container;
}

/// The phone region select.
final Finder _phoneRegion = find.descendant(
  of: find.byType(PhoneRegionSelect),
  matching: find.byType(RgSelect<String?>),
);

/// The interface language select.
/// The interface language select, found by its label in the language in use.
Finder get _interfaceLanguage => find.descendant(
  of: find.byWidgetPredicate(
    (widget) =>
        widget is SettingsSelect<String?> &&
        widget.label == tr('Interface language'),
  ),
  matching: find.byType(RgSelect<String?>),
);

/// Opens the select [select] and picks [option] from its menu.
Future<void> _choose(WidgetTester tester, Finder select, String option) async {
  await tester.tap(select);
  await tester.pump(const Duration(milliseconds: 100));
  await tester.tap(find.text(option).last);
  await afterTransition(tester);
}

void main() {
  group('opening and closing', () {
    testWidgets('the gear in the editor title bar opens the panel', (
      tester,
    ) async {
      final container = await pumpApp(tester, FakeResumeCore());
      await tester.tap(find.bySemanticsLabel('Settings'));
      await settle(tester);
      expect(container.read(settingsPanelProvider).open, isTrue);
      expect(find.byType(SettingsPanel), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('⌘, opens the panel and Esc closes it', (tester) async {
      final container = await pumpApp(
        tester,
        FakeResumeCore(),
        start: const LibraryRoute(),
      );
      expect(find.byType(SettingsPanel), findsNothing);
      await pressCommand(tester, LogicalKeyboardKey.comma);
      expect(find.byType(SettingsPanel), findsOneWidget);
      expect(container.read(settingsPanelProvider).open, isTrue);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);
      expect(find.byType(SettingsPanel), findsNothing);
      await closeApp(tester);
    });

    testWidgets('⌘, opens the panel on a Russian layout', (tester) async {
      await pumpApp(tester, FakeResumeCore(), start: const LibraryRoute());
      await pressCommandOnLayout(tester, russianBe, PhysicalKeyboardKey.comma);
      await settle(tester);
      expect(find.byType(SettingsPanel), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets(
      'the Settings row at the bottom of the library sidebar opens it',
      (tester) async {
        await pumpApp(tester, FakeResumeCore(), start: const LibraryRoute());
        await tester.tap(find.text('Settings'));
        await settle(tester);
        expect(find.byType(SettingsPanel), findsOneWidget);
        await closeApp(tester);
      },
    );

    testWidgets('the palette has Settings... and runs it', (tester) async {
      await pumpApp(tester, FakeResumeCore(), start: const LibraryRoute());
      await pressCommand(tester, LogicalKeyboardKey.keyK);
      await tester.pump(const Duration(milliseconds: 400));
      await tester.enterText(find.byType(EditableText).last, 'Settings');
      await tester.pump(const Duration(milliseconds: 100));
      expect(find.text('Settings...'), findsWidgets);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await afterTransition(tester);
      expect(find.byType(SettingsPanel), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('the close button and a click on the dimmed window close it', (
      tester,
    ) async {
      await _pump(tester, FakeResumeCore());
      await tester.tap(find.bySemanticsLabel('Close settings'));
      await settle(tester);
      expect(find.byType(SettingsPanel), findsNothing);

      await pressCommand(tester, LogicalKeyboardKey.comma);
      expect(find.byType(SettingsPanel), findsOneWidget);
      await tester.tapAt(const Offset(10, 10));
      await settle(tester);
      expect(find.byType(SettingsPanel), findsNothing);
      await closeApp(tester);
    });

    testWidgets('the panel is 1000 by 760', (tester) async {
      await _pump(tester, FakeResumeCore());
      expect(tester.getSize(find.byType(SettingsPanel)), const Size(1000, 760));
      await closeApp(tester);
    });

    testWidgets('the sidebar lists the panes in a fixed order', (tester) async {
      await _pump(tester, FakeResumeCore());
      final labels = [
        'General',
        'Agents',
        'Import & export',
        'Storage',
        'Keyboard',
      ];
      for (final label in labels) {
        expect(find.text(label), findsWidgets);
      }
      final tops = [
        for (final label in labels)
          tester.getTopLeft(find.text(label).first).dy,
      ];
      expect(tops, [...tops]..sort());
      await closeApp(tester);
    });

    testWidgets('a pane is opened from the sidebar', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      await tester.tap(find.text('Storage'));
      await settle(tester);
      expect(container.read(settingsPanelProvider).pane, SettingsPane.storage);
      expect(find.text('Where your resumes are saved'), findsOneWidget);
      await closeApp(tester);
    });
  });

  group('General', () {
    testWidgets('shows its texts', (tester) async {
      await _pump(tester, FakeResumeCore());
      for (final text in [
        'Language',
        'Interface language',
        'Menus, messages and the screening check. Resumes keep their own languages.',
        'Defaults for new resumes',
        'Paper size',
        'Theme',
        'Date format',
        'Phone region',
        'Used to read numbers typed without a country code.',
        'Editing',
        'Suggest values while typing',
        'Skills, places and tools from a built-in list and your other resumes.',
        'Format phone numbers as I type',
        'International style, for example +49 1512 3456789.',
        'Show keyboard hints while editing a bullet',
        'Resume Generator 0.2.0',
      ]) {
        expect(find.text(text), findsOneWidget, reason: text);
      }
      expect(find.text('Check now'), findsNothing);
      await closeApp(tester);
    });

    testWidgets('the paper size select changes the default', (tester) async {
      final core = FakeResumeCore();
      final container = await _pump(tester, core);
      await _choose(tester, find.byType(RgSelect<PageSizeView>), 'US Letter');
      expect(settingsOf(container).general.paperSize, PageSizeView.usLetter);
      expect(core.savedSettings.last.general.paperSize, PageSizeView.usLetter);
      await closeApp(tester);
    });

    testWidgets('the theme select lists the built-in themes', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      await _choose(tester, find.byType(RgSelect<String>), 'Classic');
      expect(settingsOf(container).general.themeId, 'classic');
      await closeApp(tester);
    });

    testWidgets('the date format select offers the four styles', (
      tester,
    ) async {
      final container = await _pump(tester, FakeResumeCore());
      await tester.tap(find.byType(RgSelect<DateStyleView>));
      await tester.pump(const Duration(milliseconds: 100));
      for (final text in ['Mar 2021', 'March 2021', '03/2021', '2021-03']) {
        expect(find.text(text), findsWidgets, reason: text);
      }
      await tester.tap(find.text('2021-03').last);
      await afterTransition(tester);
      expect(settingsOf(container).general.dateStyle, DateStyleView.isoNumeric);
      await closeApp(tester);
    });

    testWidgets('the phone region lists the system first, then regions by name '
        'with their calling codes', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      // The closed select names the system's region; the menu says where it comes from.
      expect(
        find.descendant(
          of: _phoneRegion,
          matching: find.text('United States (+1)'),
        ),
        findsOneWidget,
      );
      await tester.tap(_phoneRegion);
      await tester.pump(const Duration(milliseconds: 100));
      Finder inMenu(String text) =>
          find.descendant(of: find.byType(RgMenu), matching: find.text(text));
      expect(inMenu('United States (+1), from your system'), findsOneWidget);
      expect(inMenu('Germany (+49)'), findsOneWidget);
      expect(inMenu('France (+33)'), findsOneWidget);
      expect(inMenu('United States (+1)'), findsOneWidget);
      final order = [
        for (final text in [
          'United States (+1), from your system',
          'France (+33)',
          'Germany (+49)',
          'United States (+1)',
        ])
          tester.getTopLeft(inMenu(text)).dy,
      ];
      expect([...order]..sort(), order);
      await tester.tap(find.text('France (+33)'));
      await afterTransition(tester);
      expect(settingsOf(container).general.phoneRegion, 'FR');
      await closeApp(tester);
    });

    testWidgets('the interface language follows the system until one is '
        'chosen; the choice translates the window and reaches the core', (
      tester,
    ) async {
      final core = FakeResumeCore();
      final container = await _pump(tester, core);
      expect(
        find.descendant(of: _interfaceLanguage, matching: find.text('English')),
        findsOneWidget,
      );
      expect(core.interfaceLanguages, ['en']);
      await tester.tap(_interfaceLanguage);
      await tester.pump(const Duration(milliseconds: 100));
      expect(find.text('English, from your system'), findsOneWidget);
      await tester.tap(find.text('Deutsch').last);
      await afterTransition(tester);
      await settle(tester);
      expect(settingsOf(container).interfaceLanguage, 'de');
      expect(core.savedSettings.last.interfaceLanguage, 'de');
      expect(core.interfaceLanguages.last, 'de');
      expect(RgStrings.language, 'de');
      expect(find.text(tr('Interface language')), findsOneWidget);
      expect(find.text('Interface language'), findsNothing);
      await _choose(
        tester,
        _interfaceLanguage,
        tr('{name}, from your system', {'name': 'English'}),
      );
      await settle(tester);
      expect(settingsOf(container).interfaceLanguage, isNull);
      expect(RgStrings.language, 'en');
      await closeApp(tester);
    });

    testWidgets('each editing switch changes its setting', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      final switches = find.byType(RgSwitch);
      expect(switches, findsNWidgets(3));
      await tester.tap(switches.at(0));
      await tester.tap(switches.at(1));
      await tester.tap(switches.at(2));
      await settle(tester);
      final editing = settingsOf(container).editing;
      expect(
        (
          editing.suggestValues,
          editing.formatPhoneNumbers,
          editing.showBulletHints,
        ),
        (false, false, false),
      );
      await closeApp(tester);
    });
  });
}
