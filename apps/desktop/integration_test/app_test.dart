import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:resume_generator/features/inspector/view/inspector_panel.dart';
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
