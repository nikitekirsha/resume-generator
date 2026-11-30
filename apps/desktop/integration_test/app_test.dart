import 'dart:convert';
import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:resume_generator/features/editor/view/page_canvas.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
import 'package:resume_generator/features/page_editing/controller/page_editing_controller.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/features/outline/view/outline_panel.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_page/rg_page.dart';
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

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  editingTests();

  testWidgets('the sample resume is drawn from the real core with its status', (
    tester,
  ) async {
    final folder = Directory.systemTemp.createTempSync('rg_integration');
    addTearDown(() => folder.deleteSync(recursive: true));
    final semantics = tester.ensureSemantics();

    await tester.pumpWidget(
      await prepareApp(
        config: AppConfig(dataFolder: folder.path, createSample: true),
      ),
    );
    final pageLabel = find.bySemanticsLabel(
      RegExp(r'^Page 1 of \d+: Alex Morgan'),
    );
    await pumpUntil(
      tester,
      () => pageLabel.evaluate().isNotEmpty,
      reason:
          'the page of the sample resume (${ProviderScope.containerOf(tester.element(find.byType(AppShell))).read(editorControllerProvider)})',
    );

    // The status bar shows the real score, save status and counts.
    expect(find.textContaining(RegExp(r'^Screening \d+$')), findsOneWidget);
    expect(find.text('Saved on this Mac'), findsOneWidget);
    expect(find.textContaining(RegExp(r'^\d+ pages? · \d+ words?$')), findsOne);

    // The name is in the scene and its glyphs are painted: dark pixels where the run is.
    final container = ProviderScope.containerOf(
      tester.element(find.byType(AppShell)),
    );
    final editor = container.read(editorControllerProvider).requireValue;
    final name = editor.scene.pages.first.items
        .whereType<SceneText>()
        .firstWhere((run) => run.text == 'Alex Morgan');
    final boundary = tester.renderObject<RenderRepaintBoundary>(
      find
          .descendant(
            of: find.byType(RgPageView),
            matching: find.byType(RepaintBoundary),
          )
          .first,
    );
    final image = await boundary.toImage();
    final bytes = (await image.toByteData())!;
    final scale = image.width / editor.scene.pages.first.size.width;
    final area = Rect.fromLTRB(
      name.glyphs.first.x,
      name.origin.dy - name.ascent,
      name.glyphs.last.x + name.glyphs.last.advance,
      name.origin.dy,
    );
    expect(
      darkPixels(bytes, image.width, area, scale),
      greaterThan(200),
      reason: 'the name is drawn with its glyph outlines',
    );
    expect(
      darkPixels(bytes, image.width, const Rect.fromLTWH(0, 0, 10, 10), scale),
      0,
      reason: 'the page margin is blank paper',
    );

    await tester.pumpWidget(const SizedBox());
    semantics.dispose();
  });

  testWidgets('an edit goes through the core, shows on the page and is saved', (
    tester,
  ) async {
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
    await pumpUntil(
      tester,
      () => container.read(editorControllerProvider).hasValue,
      reason:
          'the editor to load (${container.read(editorControllerProvider)})',
    );
    final controller = container.read(editorControllerProvider.notifier);
    final before = container.read(editorControllerProvider).requireValue;
    final file = folder.listSync().whereType<File>().firstWhere(
      (file) =>
          file.path.endsWith('.json') && !file.path.endsWith('index.json'),
    );
    final savedBefore = file.lastModifiedSync();

    await tester.runAsync(
      () => controller.moveDown(before.outline.sections.first.id),
    );
    final after = container.read(editorControllerProvider).requireValue;

    expect(after.undoLabel, 'Move section');
    expect(after.revision, greaterThan(before.revision));
    expect(
      after.outline.sections.map((row) => row.id),
      isNot(before.outline.sections.map((row) => row.id)),
    );
    await pumpUntil(
      tester,
      () => file.lastModifiedSync().isAfter(savedBefore),
      reason: 'the autosave to write the file',
    );

    await tester.runAsync(controller.undo);
    expect(
      container.read(editorControllerProvider).requireValue.redoLabel,
      'Move section',
    );

    await tester.pumpWidget(const SizedBox());
  });

  testWidgets(
    'the inspector, the outline and Export PDF work on the real core',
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

      // A theme chosen in the inspector lays the page out again.
      var revision = editor().revision;
      expect(editor().views.design.themeId, 'standard');
      await tester.tap(
        find.descendant(
          of: find.byType(InspectorPanel),
          matching: find.text('Standard'),
        ),
      );
      await tester.pump(const Duration(milliseconds: 200));
      await tester.tap(find.text('Classic'));
      await pumpUntil(
        tester,
        () => editor().revision > revision,
        reason: 'the page to be laid out in the Classic theme',
      );
      expect(editor().views.design.themeId, 'classic');
      expect(find.text('Classic'), findsOneWidget);

      // So does the page size.
      revision = editor().revision;
      await tester.tap(find.text('US Letter'));
      await pumpUntil(
        tester,
        () => editor().revision > revision,
        reason: 'the page to be laid out on US Letter',
      );
      expect(editor().views.design.page, PageSizeView.usLetter);
      expect(editor().scene.pages.first.size.width, closeTo(612, 0.5));

      // The eye of a section hides it in the outline and on the page.
      revision = editor().revision;
      final shown = editor().outline.sections.where((row) => !row.hidden);
      final hiding = shown.first;
      final eyes = find.descendant(
        of: find.byType(OutlinePanel),
        matching: find.byWidgetPredicate(
          (w) => w is RgIcon && w.icon == RgIcons.eye,
        ),
      );
      // The contacts row has the first eye; the sections follow.
      await tester.tap(eyes.at(1));
      await pumpUntil(
        tester,
        () => editor().revision > revision,
        reason: 'the page without the hidden section',
      );
      expect(
        editor().outline.sections
            .firstWhere((row) => row.id == hiding.id)
            .hidden,
        isTrue,
      );
      expect(
        editor().views.included.nodes
            .firstWhere((n) => n.id == hiding.id)
            .ticked,
        isFalse,
      );

      // Export PDF writes the file into the data folder.
      await tester.tap(find.text('Export PDF'));
      final exports = Directory('${folder.path}/exports');
      await pumpUntil(
        tester,
        () =>
            exports.existsSync() &&
            exports.listSync().any((file) => file.path.endsWith('.pdf')),
        reason: 'the PDF to be written',
      );
      final pdf = exports.listSync().whereType<File>().firstWhere(
        (file) => file.path.endsWith('.pdf'),
      );
      expect(pdf.readAsBytesSync().take(4), '%PDF'.codeUnits);
      await pumpUntil(
        tester,
        () => find.textContaining('Downloaded: ').evaluate().isNotEmpty,
        reason: 'the toast that names the file',
      );

      await tester.pumpWidget(const SizedBox());
    },
  );
}

/// Editing text in place on the real core: click into a bullet, type, Return, type the next
/// bullet, Backspace on an empty bullet and undo, checking the document through the bridge and
/// the page. Prints the time from a keystroke to the caret drawn for it.
void editingTests() {
  testWidgets(
    'typing in a bullet, Return, Backspace on an empty bullet and undo edit the real document',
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
      await pumpUntil(
        tester,
        () => container.read(editorControllerProvider).hasValue,
        reason: 'the editor to load',
      );
      EditorState editor() =>
          container.read(editorControllerProvider).requireValue;
      final editing = container.read(pageEditingProvider.notifier);
      Future<void> settleEditing() async {
        await tester.runAsync(editing.idle);
        await tester.pump();
      }

      String fieldText(String field) =>
          editor().session.editableField(field)?.text ?? '<gone>';
      String pageText(String field) => editor().scene.pages
          .expand((page) => page.items)
          .whereType<SceneText>()
          .where(
            (run) =>
                (run.source?.target is SceneFieldTarget) &&
                (run.source!.target as SceneFieldTarget).field == field,
          )
          .map((run) => run.text)
          .join(' ');

      // The first bullet shown on the page, and a point just right of its first line.
      final bulletRun = editor().scene.pages.first.items
          .whereType<SceneText>()
          .firstWhere(
            (run) =>
                run.source?.target is SceneFieldTarget &&
                (run.source!.target as SceneFieldTarget).field.endsWith(
                  '.bullet',
                ),
          );
      final field = (bulletRun.source!.target as SceneFieldTarget).field;
      final original = fieldText(field);
      final surface = find.byType(PageEditingSurface).first;
      final scale =
          tester.getSize(surface).width / editor().scene.pages.first.size.width;

      // Bring the line into view, then click just beside its text.
      final scrollable = tester.state<ScrollableState>(
        find
            .descendant(
              of: find.byType(PageCanvas),
              matching: find.byType(Scrollable),
            )
            .first,
      );
      final lineTop =
          tester.getTopLeft(surface).dy + bulletRun.origin.dy * scale;
      final viewport = tester.getRect(find.byType(PageCanvas));
      if (lineTop < viewport.top + 40 || lineTop > viewport.bottom - 80) {
        scrollable.position.jumpTo(
          scrollable.position.pixels + lineTop - viewport.center.dy,
        );
        await tester.pump();
      }
      final origin = tester.getTopLeft(surface);
      await tester.tapAt(
        origin +
            Offset(
              (bulletRun.origin.dx + bulletRun.glyphs.last.x) * scale + 12,
              (bulletRun.origin.dy - bulletRun.ascent / 2) * scale,
            ),
      );
      await settleEditing();
      expect(editing.state.active?.field, field, reason: 'the click edits it');
      expect(editing.state.caret, isNotNull);
      expect(find.text('new bullet'), findsOneWidget);

      // To the end of the whole bullet, then type; every keystroke is timed.
      await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
      await settleEditing();
      expect(editing.state.value.selection.extentOffset, original.length);

      final latencies = <Duration>[];
      var typed = original;
      Future<void> typeCharacter(String character) async {
        final caretBefore = editing.state.caret;
        final watch = Stopwatch()..start();
        typed += character;
        tester.testTextInput.updateEditingValue(
          TextEditingValue(
            text: typed,
            selection: TextSelection.collapsed(offset: typed.length),
          ),
        );
        // The page is shown and the caret drawn for the new text.
        await tester.runAsync(() async {
          while (editing.state.caret == caretBefore) {
            await Future<void>.delayed(const Duration(microseconds: 100));
          }
        });
        latencies.add(watch.elapsed);
        await tester.pump();
      }

      for (final character in 'Xyz tested 123456789'.split('')) {
        await typeCharacter(character);
      }
      await settleEditing();
      expect(fieldText(field), '${original}Xyz tested 123456789');
      expect(
        pageText(field).replaceAll(' ', ''),
        '${original}Xyz tested 123456789'.replaceAll(' ', ''),
        reason: 'the page shows the typed text',
      );
      latencies.sort();
      debugPrint(
        'keystroke to caret drawn: n=${latencies.length} '
        'min=${latencies.first.inMicroseconds / 1000} ms '
        'median=${latencies[latencies.length ~/ 2].inMicroseconds / 1000} ms '
        'max=${latencies.last.inMicroseconds / 1000} ms',
      );
      expect(
        latencies[latencies.length ~/ 2],
        lessThan(const Duration(milliseconds: 60)),
        reason: 'typing is responsive in a debug build',
      );

      // Return makes the next bullet; the caret is in it and the line has a place on the page.
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await settleEditing();
      final second = editing.state.active!.field;
      expect(second, isNot(field));
      expect(fieldText(second), '');
      expect(editing.state.active!.previousBullet, field.split('.').first);
      expect(
        editing.state.caret,
        isNotNull,
        reason: 'an empty bullet has a caret',
      );

      tester.testTextInput.updateEditingValue(
        const TextEditingValue(
          text: 'Second bullet',
          selection: TextSelection.collapsed(offset: 13),
        ),
      );
      await settleEditing();
      expect(fieldText(second), 'Second bullet');
      expect(pageText(second), 'Second bullet');

      // Return and Backspace on the empty bullet leave things as they were.
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await settleEditing();
      final third = editing.state.active!.field;
      expect(fieldText(third), '');
      await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
      await settleEditing();
      expect(fieldText(third), '<gone>');
      expect(editing.state.active!.field, second);
      expect(editing.state.value.selection.extentOffset, 13);

      // The autosave wrote the typed text to the file.
      final file = folder.listSync().whereType<File>().firstWhere(
        (file) =>
            file.path.endsWith('.json') && !file.path.endsWith('index.json'),
      );
      await pumpUntil(
        tester,
        () => utf8.decode(file.readAsBytesSync()).contains('Second bullet'),
        reason: 'the autosave to write the new bullet',
      );

      // Undo goes back through the steps: the deleted bullet, the third bullet, the second
      // bullet's typing and the bullet, then the whole first typing burst in one step.
      Future<void> undo() async {
        await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyZ);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
        await settleEditing();
      }

      await undo();
      expect(fieldText(third), '', reason: 'the removed bullet is back');
      await undo();
      expect(fieldText(third), '<gone>');
      expect(fieldText(second), 'Second bullet');
      await undo();
      expect(fieldText(second), '');
      expect(editing.state.value.text, '');
      await undo();
      expect(
        fieldText(second),
        '<gone>',
        reason: 'the second bullet is undone',
      );
      expect(
        editing.state.active?.field,
        field,
        reason: 'the bullet above is edited',
      );
      expect(fieldText(field), '${original}Xyz tested 123456789');
      await undo();
      expect(
        fieldText(field),
        original,
        reason: 'the typing burst was one step',
      );
      expect(pageText(field).replaceAll(' ', ''), original.replaceAll(' ', ''));

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await settleEditing();
      expect(editing.state.editing, isFalse);
      await tester.pumpWidget(const SizedBox());
    },
  );
}

/// How many pixels inside [area] (in points) are dark, in an RGBA image [pixelsPerPoint] wide.
int darkPixels(ByteData rgba, int width, Rect area, double pixelsPerPoint) {
  var count = 0;
  final rect = Rect.fromLTRB(
    area.left * pixelsPerPoint,
    area.top * pixelsPerPoint,
    area.right * pixelsPerPoint,
    area.bottom * pixelsPerPoint,
  );
  for (var y = rect.top.floor(); y < rect.bottom.ceil(); y++) {
    for (var x = rect.left.floor(); x < rect.right.ceil(); x++) {
      final offset = (y * width + x) * 4;
      final luminance =
          (rgba.getUint8(offset) +
              rgba.getUint8(offset + 1) +
              rgba.getUint8(offset + 2)) /
          3;
      if (luminance < 128) count++;
    }
  }
  return count;
}
