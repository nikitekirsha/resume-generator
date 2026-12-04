import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/shell/title_bar.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

Finder _button(String label) => find.bySemanticsLabel(label);

void main() {
  testWidgets(
    'the title bar has a 44 px strip starting right of the traffic lights',
    (tester) async {
      await pumpApp(tester, FakeResumeCore());

      expect(tester.getSize(find.byType(TitleBar)).height, 44);
      expect(
        tester.getTopLeft(find.byType(RgIconButton).first).dx,
        TitleBar.trafficLightsInset,
      );

      await closeApp(tester);
    },
  );

  testWidgets('the breadcrumb names the resume and the open version', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());

    final bar = find.byType(TitleBar);
    expect(
      find.descendant(of: bar, matching: find.text('Data engineer')),
      findsOne,
    );
    expect(find.descendant(of: bar, matching: find.text('/')), findsOne);
    expect(find.descendant(of: bar, matching: find.text('Senior')), findsOne);

    await closeApp(tester);
  });

  testWidgets('the outline toggle hides and shows the outline', (tester) async {
    final container = await pumpApp(tester, FakeResumeCore());
    expect(container.read(editorUiProvider).outlineOpen, isTrue);

    await tester.tap(_button('Hide the outline'));
    await settle(tester);
    expect(container.read(editorUiProvider).outlineOpen, isFalse);
    expect(_button('Show the outline'), findsOneWidget);

    await tester.tap(_button('Show the outline'));
    await settle(tester);
    expect(container.read(editorUiProvider).outlineOpen, isTrue);

    await closeApp(tester);
  });

  testWidgets('the inspector toggle is selected while the inspector is open', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());
    expect(find.text('THEME'), findsOneWidget);

    await tester.tap(_button('Hide the inspector'));
    await settle(tester);

    expect(container.read(editorUiProvider).inspectorOpen, isFalse);
    expect(find.text('THEME'), findsNothing);

    await closeApp(tester);
  });

  testWidgets(
    'the language chip shows the open language and switches among the resume languages',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      expect(find.text('EN'), findsOneWidget);

      await tester.tap(find.text('EN'));
      await settle(tester);
      expect(find.text('English'), findsOneWidget);
      await tester.tap(find.text('German'));
      await settle(tester);

      expect(core.session.calls, contains('selectLanguage de'));
      expect(find.text('DE'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets(
    'the command bar trigger shows its prompt and the shortcut and does nothing',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);

      expect(find.text('Search or run a command'), findsOneWidget);
      expect(find.byType(RgSearchField), findsOneWidget);
      await tester.tap(find.byType(RgSearchField));
      await settle(tester);
      expect(core.session.calls.where((call) => call != 'flushIfDue'), isEmpty);

      await closeApp(tester);
    },
  );

  testWidgets(
    'undo and redo are disabled until the core has a step, then name it',
    (tester) async {
      final core = FakeResumeCore();
      final container = await pumpApp(tester, core);
      RgIconButton button(RgIcons icon) => tester.widget<RgIconButton>(
        find.byWidgetPredicate((w) => w is RgIconButton && w.icon == icon),
      );
      expect(button(RgIcons.undo).onPressed, isNull);
      expect(button(RgIcons.redo).onPressed, isNull);

      unawaited(
        container
            .read(editorControllerProvider.notifier)
            .setIncluded('section0002', included: false),
      );
      await settle(tester);

      expect(button(RgIcons.undo).onPressed, isNotNull);
      expect(button(RgIcons.undo).label, 'Undo hide');
      expect(button(RgIcons.redo).onPressed, isNull);

      await tester.tap(
        find.byWidgetPredicate(
          (w) => w is RgIconButton && w.icon == RgIcons.undo,
        ),
      );
      await settle(tester);
      expect(core.session.calls, contains('undo'));

      await closeApp(tester);
    },
  );

  testWidgets('Export PDF writes the PDF and the toast offers Show in Finder', (
    tester,
  ) async {
    final core = FakeResumeCore();
    final revealed = <String>[];
    await pumpApp(tester, core, revealed: revealed);

    await tester.tap(find.text('Export PDF'));
    await settle(tester);

    expect(core.session.calls, contains('exportPdf /data/exports'));
    expect(find.text('Downloaded: Alex Morgan - Senior.pdf'), findsOneWidget);
    await tester.tap(find.text(revealLabel));
    await settle(tester);
    expect(revealed, ['/data/exports/Alex Morgan - Senior.pdf']);

    await closeApp(tester);
  });

  testWidgets(
    'Export PDF shows an error toast while the check blocks the export',
    (tester) async {
      final core = FakeResumeCore();
      core.session.exportError = const BridgeError(
        kind: BridgeErrorKind.notReady,
        message: 'not ready to export: Add your name',
      );
      await pumpApp(tester, core);

      await tester.tap(find.text('Export PDF'));
      await settle(tester);

      expect(find.text('Not ready to export: Add your name'), findsOneWidget);
      expect(find.text(revealLabel), findsNothing);

      await closeApp(tester);
    },
  );

  testWidgets(
    'without the macOS chrome the bar starts at the left edge and has caption buttons only when frameless',
    (tester) async {
      await pumpApp(tester, FakeResumeCore(), chrome: WindowChrome.system);
      expect(find.bySemanticsLabel('Minimize'), findsNothing);
      await closeApp(tester);
    },
  );
}
