import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/view/keyboard_pane.dart';
import 'package:resume_generator/features/settings/view/settings_panel.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:resume_generator/shell/commands/app_command.dart';
import 'package:resume_generator/shell/commands/command_registry.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';
import 'support/settings_support.dart';

Future<ProviderContainer> _pump(
  WidgetTester tester,
  FakeResumeCore core,
) async {
  final container = await pumpApp(tester, core, start: const LibraryRoute());
  await openSettingsPane(tester, container, SettingsPane.keyboard);
  return container;
}

final Finder _searchField = find.descendant(
  of: find.byType(KeyboardPane),
  matching: find.byType(EditableText),
);

Finder _row(String title) =>
    find.ancestor(of: find.text(title), matching: find.byType(Row));

/// The Change button of the row of [title].
Finder _change(String title) =>
    find.descendant(of: _row(title).first, matching: find.text('Change'));

Future<void> _type(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool meta = true,
  bool shift = false,
}) async {
  if (meta) await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
  if (shift) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyEvent(key);
  if (shift) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  if (meta) await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
  await tester.pump(const Duration(milliseconds: 100));
}

void main() {
  group('the pane', () {
    testWidgets('lists every command that has a shortcut and says how to change '
        'one', (tester) async {
      await _pump(tester, FakeResumeCore());
      expect(
        find.text(
          'Every command can be run from the palette; these are the shortcuts. '
          'Click Change, then press the new keys.',
        ),
        findsOneWidget,
      );
      expect(find.text('Reset all'), findsOneWidget);
      expect(find.text('Command palette'), findsOneWidget);
      expect(find.text('Export PDF'), findsOneWidget);
      expect(find.text('New version...'), findsOneWidget);
      expect(find.text('Settings...'), findsOneWidget);
      expect(find.text('Go to section 1'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('search narrows the list', (tester) async {
      await _pump(tester, FakeResumeCore());
      await tester.enterText(_searchField, 'zoom');
      await settle(tester);
      expect(find.text('Zoom in'), findsOneWidget);
      expect(find.text('Zoom out'), findsOneWidget);
      expect(find.text('Export PDF'), findsNothing);
      await tester.enterText(_searchField, 'qqq');
      await settle(tester);
      expect(find.text('No command matches "qqq".'), findsOneWidget);
      await closeApp(tester);
    });

    testWidgets('text-editing keys cannot be changed', (tester) async {
      await _pump(tester, FakeResumeCore());
      for (final title in ['Undo', 'Redo', 'Delete this entry']) {
        final change = tester.widget<RgButton>(
          find.ancestor(of: _change(title), matching: find.byType(RgButton)),
        );
        expect(change.onPressed, isNull, reason: title);
      }
      await closeApp(tester);
    });
  });

  group('changing a shortcut', () {
    testWidgets('Change waits for the keys, then stores them', (tester) async {
      final core = FakeResumeCore();
      final container = await _pump(tester, core);
      await tester.tap(_change('New version...'));
      await settle(tester);
      expect(find.text('Press the new shortcut...'), findsOneWidget);
      expect(find.text('Cancel'), findsOneWidget);

      await _type(tester, LogicalKeyboardKey.keyJ, shift: true);
      expect(find.text('Press the new shortcut...'), findsNothing);
      expect(settingsOf(container).keyboardOverrides, {
        'new-version': 'cmd+shift+j',
      });
      expect(core.savedSettings.last.keyboardOverrides, {
        'new-version': 'cmd+shift+j',
      });
      await closeApp(tester);
    });

    testWidgets('Cancel and Esc leave the shortcut alone', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await tester.tap(find.text('Cancel'));
      await settle(tester);
      expect(find.text('Press the new shortcut...'), findsNothing);

      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settle(tester);
      expect(find.text('Press the new shortcut...'), findsNothing);
      expect(
        find.byType(SettingsPanel),
        findsOneWidget,
        reason: 'Esc cancelled the capture; it did not close the panel too',
      );
      expect(settingsOf(container).keyboardOverrides, isEmpty);
      await closeApp(tester);
    });

    testWidgets('a key without ⌘ or Control is not a shortcut', (tester) async {
      final container = await _pump(tester, FakeResumeCore());
      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await _type(tester, LogicalKeyboardKey.keyJ, meta: false);
      expect(find.text('Press the new shortcut...'), findsOneWidget);
      expect(settingsOf(container).keyboardOverrides, isEmpty);
      await closeApp(tester);
    });

    testWidgets('a shortcut another command has is refused with its name', (
      tester,
    ) async {
      final container = await _pump(tester, FakeResumeCore());
      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await _type(tester, LogicalKeyboardKey.keyK);
      expect(find.text('Also used by Command palette'), findsOneWidget);
      expect(settingsOf(container).keyboardOverrides, isEmpty);

      // Free the key by changing the other command; then it is accepted.
      await tester.tap(_change('Command palette'));
      await settle(tester);
      await _type(tester, LogicalKeyboardKey.keyP, shift: true);
      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await _type(tester, LogicalKeyboardKey.keyK);
      expect(find.text('Also used by Command palette'), findsNothing);
      expect(settingsOf(container).keyboardOverrides, {
        'search': 'cmd+shift+p',
        'export-pdf': 'cmd+k',
      });
      await closeApp(tester);
    });

    testWidgets('choosing the shipped shortcut again removes the override', (
      tester,
    ) async {
      final core = FakeResumeCore();
      core.settings = core.settings.copyWithOverrides({'export-pdf': 'cmd+j'});
      final container = await _pump(tester, core);
      await tester.tap(_change('Export PDF'));
      await settle(tester);
      await _type(tester, LogicalKeyboardKey.keyE);
      expect(settingsOf(container).keyboardOverrides, isEmpty);
      await closeApp(tester);
    });

    testWidgets('Reset all goes back to the shipped shortcuts', (tester) async {
      final core = FakeResumeCore();
      core.settings = core.settings.copyWithOverrides({
        'export-pdf': 'cmd+j',
        'zoom-in': 'cmd+alt+equal',
      });
      final container = await _pump(tester, core);
      await tester.tap(find.text('Reset all'));
      await settle(tester);
      expect(settingsOf(container).keyboardOverrides, isEmpty);
      expect(
        container.read(shortcutMapProvider).of('export-pdf')!.key,
        LogicalKeyboardKey.keyE,
      );
      await closeApp(tester);
    });
  });

  group('a changed shortcut', () {
    testWidgets(
      'works in the window, not the old one, and shows in the palette '
      'and the title bar',
      (tester) async {
        final core = FakeResumeCore();
        core.settings = core.settings.copyWithOverrides({
          'export-pdf': 'cmd+j',
          'search': 'cmd+shift+p',
        });
        await pumpApp(tester, core);

        await _type(tester, LogicalKeyboardKey.keyE);
        await settle(tester);
        expect(core.session.calls, isNot(contains('exportPdf /data/exports')));

        await _type(tester, LogicalKeyboardKey.keyJ);
        await settle(tester);
        expect(core.session.calls, contains('exportPdf /data/exports'));

        // The command bar in the title bar names the new key.
        expect(
          find.descendant(
            of: find.byType(RgSearchField),
            matching: find.text('P'),
          ),
          findsOneWidget,
        );

        // The old key no longer opens the palette; the new one does and lists the key.
        await _type(tester, LogicalKeyboardKey.keyK);
        await tester.pump(const Duration(milliseconds: 400));
        expect(find.byType(EditableText), findsNothing);
        await _type(tester, LogicalKeyboardKey.keyP, shift: true);
        await tester.pump(const Duration(milliseconds: 400));
        expect(find.byType(EditableText), findsOneWidget);
        await tester.enterText(find.byType(EditableText), 'Export');
        await tester.pump(const Duration(milliseconds: 100));
        expect(find.text('⌘J'), findsOneWidget);
        await closeApp(tester);
      },
    );

    testWidgets('and the editor shortcuts follow the setting in the library '
        'too', (tester) async {
      final core = FakeResumeCore();
      core.settings = core.settings.copyWithOverrides({
        'search': 'cmd+shift+p',
      });
      await pumpApp(tester, core, start: const LibraryRoute());
      await _type(tester, LogicalKeyboardKey.keyK);
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.text('Search commands, resumes and sections'), findsNothing);
      await _type(tester, LogicalKeyboardKey.keyP, shift: true);
      await tester.pump(const Duration(milliseconds: 400));
      expect(find.byType(EditableText), findsNWidgets(2));
      await closeApp(tester);
    });
  });

  group('the shortcut catalog', () {
    testWidgets('has an entry for every command of the window that has a '
        'shortcut', (tester) async {
      await pumpApp(tester, FakeResumeCore());
      final ref = tester.element(find.byType(AppShell)) as WidgetRef;
      final catalog = {for (final entry in shortcutCatalog) entry.id};
      final commands = appCommands(ref, openPalette: () {});
      var checked = 0;
      for (final AppCommand command in commands) {
        if (command.shortcut == null) continue;
        checked++;
        final id =
            command.id.startsWith('go-to-') && command.id != 'go-to-library'
            ? sectionShortcutId(
                1 +
                    commands
                        .where(
                          (c) =>
                              c.id.startsWith('go-to-') &&
                              c.id != 'go-to-library',
                        )
                        .toList()
                        .indexOf(command),
              )
            : command.id;
        expect(
          catalog.contains(id) || id == zoomInShiftedId,
          isTrue,
          reason: command.id,
        );
      }
      expect(checked, greaterThan(15));
      await closeApp(tester);
    });

    test('the shipped shortcuts are all different', () {
      final seen = <String>{};
      for (final entry in shortcutCatalog) {
        final shortcut = entry.defaultShortcut;
        final key =
            '${shortcut.key.keyId} ${shortcut.shift} ${shortcut.option} ${shortcut.control}';
        expect(seen.add(key), isTrue, reason: '${entry.id} repeats $key');
      }
    });
  });

  group('the stored form', () {
    test('a shortcut is written and read back', () {
      for (final entry in shortcutCatalog.where((entry) => !entry.fixed)) {
        final text = ShortcutCodec.encode(entry.defaultShortcut)!;
        final read = ShortcutCodec.decode(text)!;
        expect(
          ShortcutCodec.same(read, entry.defaultShortcut),
          isTrue,
          reason: text,
        );
      }
      expect(
        ShortcutCodec.encode(
          const CommandShortcut(LogicalKeyboardKey.keyN, 'N', shift: true),
        ),
        'cmd+shift+n',
      );
      expect(
        ShortcutCodec.encode(
          const CommandShortcut(LogicalKeyboardKey.keyL, 'L', control: true),
        ),
        'ctrl+l',
      );
    });

    test('text that is not a bindable shortcut is not read', () {
      for (final text in [
        '',
        'k',
        'cmd',
        'cmd+enter',
        'cmd+cmd+k',
        'shift+k',
        'cmd+ctrl+k',
        'meta+k',
        'cmd+backspace',
      ]) {
        expect(ShortcutCodec.decode(text), isNull, reason: text);
      }
      expect(ShortcutCodec.decode('cmd+alt+k'), isNotNull);
      expect(ShortcutCodec.decode('ctrl+f5'), isNotNull);
    });

    test('a damaged or fixed override is ignored', () {
      final map = ShortcutMap({'export-pdf': 'nonsense', 'undo': 'cmd+j'});
      expect(map.of('export-pdf')!.key, LogicalKeyboardKey.keyE);
      expect(map.of('undo')!.key, LogicalKeyboardKey.keyZ);
    });

    test('zoom in keeps its shifted twin until it is rebound', () {
      expect(const ShortcutMap.defaults().of(zoomInShiftedId), isNotNull);
      expect(ShortcutMap({'zoom-in': 'cmd+j'}).of(zoomInShiftedId), isNull);
    });

    test('keys become shortcuts only with ⌘ or Control', () {
      CommandShortcut? make(
        LogicalKeyboardKey key, {
        bool meta = false,
        bool alt = false,
      }) => ShortcutCodec.fromKey(
        key,
        meta: meta,
        controlKey: false,
        alt: alt,
        shift: false,
        apple: true,
      );
      expect(make(LogicalKeyboardKey.keyJ), isNull);
      expect(make(LogicalKeyboardKey.keyJ, meta: true), isNotNull);
      expect(make(LogicalKeyboardKey.keyJ, alt: true), isNull);
      expect(make(LogicalKeyboardKey.f5), isNull);
      expect(make(LogicalKeyboardKey.f5, meta: true), isNotNull);
      expect(make(LogicalKeyboardKey.enter, meta: true), isNull);
      expect(make(LogicalKeyboardKey.backspace, meta: true), isNull);
    });
  });
}
