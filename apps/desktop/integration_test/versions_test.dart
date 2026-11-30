import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/outline/view/outline_panel.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:rg_ui/rg_ui.dart';

/// Pumps until [done] holds; fails after [timeout].
Future<void> pumpUntil(
  WidgetTester tester,
  bool Function() done, {
  Duration timeout = const Duration(seconds: 30),
  String reason = 'the condition',
}) async {
  final deadline = DateTime.now().add(timeout);
  while (!done()) {
    if (DateTime.now().isAfter(deadline)) {
      fail('Timed out waiting for $reason.');
    }
    await tester.pump(const Duration(milliseconds: 100));
  }
}

Finder _inOutline(Finder finder) =>
    find.descendant(of: find.byType(OutlinePanel), matching: finder);

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'versions, languages and history on the real core: a blank version is created, renamed and '
    'deleted, German is added and reviewed, a marked state is restored from the history',
    (tester) async {
      final folder = Directory.systemTemp.createTempSync('rg_integration');
      addTearDown(() => folder.deleteSync(recursive: true));
      await tester.pumpWidget(
        await prepareApp(
          config: AppConfig(dataFolder: folder.path, createSample: true),
        ),
      );
      final container = ProviderScope.containerOf(
        tester.element(find.byType(AppShell)),
      );
      EditorState editor() =>
          container.read(editorControllerProvider).requireValue;
      await pumpUntil(
        tester,
        () => container.read(editorControllerProvider).hasValue,
        reason: 'the editor to load',
      );
      final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
      await mouse.addPointer(location: Offset.zero);
      addTearDown(mouse.removePointer);
      final versionsAtStart = editor().outline.versions.length;
      final firstVersion = editor().outline.versions.first.name;

      // A blank version appears in the outline with its screening score.
      await tester.tap(find.text('New version'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.enterText(
        find.widgetWithText(RgTextField, 'Version name'),
        'Startup 2',
      );
      await tester.tap(find.text('A blank page'));
      await tester.pump();
      await tester.tap(find.text('Create and choose content'));
      await pumpUntil(
        tester,
        () => editor().outline.versions.any((row) => row.name == 'Startup 2'),
        reason: 'the new version',
      );
      await tester.pump(const Duration(milliseconds: 300));
      final created = editor().outline.versions.firstWhere(
        (row) => row.name == 'Startup 2',
      );
      expect(created.open, isTrue);
      expect(editor().outline.versions, hasLength(versionsAtStart + 1));
      expect(_inOutline(find.text('Startup 2')), findsOneWidget);
      expect(_inOutline(find.text('${created.score}')), findsWidgets);
      expect(container.read(editorUiProvider).tab, InspectorTab.content);

      // Renaming goes through "Version settings…" in the row's menu.
      Future<void> openMenu(String name) async {
        await mouse.moveTo(tester.getCenter(_inOutline(find.text(name))));
        await tester.pump();
        await tester.tap(find.bySemanticsLabel('More actions for $name'));
        await tester.pump(const Duration(milliseconds: 300));
      }

      await openMenu('Startup 2');
      await tester.tap(find.text('Version settings…'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.enterText(
        find.widgetWithText(RgTextField, 'Version name'),
        'Startup 3',
      );
      await tester.pump();
      await tester.tap(find.text('Save'));
      await pumpUntil(
        tester,
        () => editor().outline.versions.any((row) => row.name == 'Startup 3'),
        reason: 'the renamed version',
      );
      await tester.pump(const Duration(milliseconds: 300));

      // Deleting asks first.
      await openMenu('Startup 3');
      await tester.tap(find.text('Delete version…'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Delete “Startup 3”?'), findsOneWidget);
      await tester.tap(find.text('Delete'));
      await pumpUntil(
        tester,
        () => editor().outline.versions.length == versionsAtStart,
        reason: 'the version to go',
      );
      await tester.pump(const Duration(milliseconds: 300));
      expect(_inOutline(find.text('Startup 3')), findsNothing);

      // German goes and comes back as a language that lacks every text.
      await tester.tap(find.text('EN'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('Edit languages…'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Resume languages'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Remove German'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('Remove'));
      await pumpUntil(
        tester,
        () => !editor().views.languages.all.contains('de'),
        reason: 'German to be removed',
      );
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('Add a language…'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('German · de'));
      await pumpUntil(
        tester,
        () => editor().views.languages.all.contains('de'),
        reason: 'German to be added',
      );
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.textContaining(RegExp(r'^\d+ not translated$')), findsOne);
      await tester.tap(find.text('Done'));
      await tester.pump(const Duration(milliseconds: 300));

      await tester.tap(find.text('EN'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.textContaining(RegExp(r'^German · \d+ not')));
      await pumpUntil(
        tester,
        () => editor().views.untranslated != null,
        reason: 'the German page',
      );
      await tester.pump(const Duration(milliseconds: 300));
      expect(
        find.textContaining(RegExp(r'texts are not translated to German')),
        findsOneWidget,
      );
      await tester.tap(find.text('Review'));
      await pumpUntil(
        tester,
        () => container.read(pageEditingProvider).active != null,
        reason: 'the first untranslated text to be edited',
      );
      expect(find.text('Next'), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('DE'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('English'));
      await pumpUntil(
        tester,
        () => editor().views.untranslated == null,
        reason: 'the English page',
      );

      // ⌘S keeps the state; after a change the history brings it back.
      await tester.sendKeyDownEvent(LogicalKeyboardKey.meta);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyS);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.meta);
      await pumpUntil(
        tester,
        () => find.text('Saved to the version history').evaluate().isNotEmpty,
        reason: 'the toast about the kept state',
      );
      expect(
        (await tester.runAsync(
          () => editor().session.history(),
        ))!.single.detail,
        'Marked with ⌘S',
      );

      final controller = container.read(editorControllerProvider.notifier);
      await tester.runAsync(() async {
        await controller.edit(
          (session) => session.renameVersion(
            editor().outline.versions.first.id,
            'Renamed',
          ),
        );
      });
      await tester.pump();
      expect(editor().outline.versions.first.name, 'Renamed');

      await tester.tap(find.bySemanticsLabel('More actions'));
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.text('Version history…'));
      await pumpUntil(
        tester,
        () => find.text('Differs from now: 1 version').evaluate().isNotEmpty,
        reason: 'the preview of the kept state',
      );
      await tester.tap(find.text('Restore this state'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text('Go back to this state?'), findsOneWidget);
      await tester.tap(find.text('Restore'));
      await pumpUntil(
        tester,
        () => editor().outline.versions.first.name == firstVersion,
        reason: 'the state to come back',
      );
      await tester.pump(const Duration(milliseconds: 300));
      expect(
        (await tester.runAsync(() => editor().session.history()))!.length,
        2,
        reason: 'the state before the restore is kept too',
      );

      // The restore is one undo step.
      await tester.runAsync(() => controller.undo());
      await tester.pump();
      expect(editor().outline.versions.first.name, 'Renamed');

      await tester.pump(const Duration(seconds: 5));
      await tester.pumpWidget(const SizedBox());
    },
  );
}
