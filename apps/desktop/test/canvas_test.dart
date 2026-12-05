import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/page_controls/view/add_section_menu.dart';
import 'package:resume_generator/features/page_editing/view/page_editing_surface.dart';
import 'package:resume_generator/features/editor/view/empty_version_state.dart';
import 'package:resume_generator/features/editor/view/untranslated_banner.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/editor/view/page_canvas.dart';

import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

void main() {
  testWidgets(
    'the first page starts 28 px below the top of the canvas, centered',
    (tester) async {
      await pumpApp(tester, FakeResumeCore());

      final page = find.bySemanticsLabel(RegExp('^Page 1')).first;
      final canvasTop = tester.getTopLeft(find.byType(PageCanvas)).dy;
      expect(tester.getTopLeft(page).dy - canvasTop, 28);
      const canvasCenter = 232 + (1440 - 232 - 288) / 2;
      expect(tester.getCenter(page).dx, closeTo(canvasCenter, 1));

      await closeApp(tester);
    },
  );

  testWidgets(
    'the page is as large as the paper at 100 percent and scales with the zoom',
    (tester) async {
      final container = await pumpApp(tester, FakeResumeCore());
      final page = find.bySemanticsLabel(RegExp('^Page 1')).first;
      expect(tester.getSize(page).width, closeTo(595.276 * 4 / 3, 0.5));

      container.read(editorUiProvider.notifier).zoomOut();
      await settle(tester);

      expect(tester.getSize(page).width, closeTo(595.276 * 4 / 3 * 0.75, 0.5));

      await closeApp(tester);
    },
  );

  testWidgets(
    'a version without sections shows its empty state with its two actions',
    (tester) async {
      final core = FakeResumeCore();
      core.session.hiddenNodes.addAll(['section0001', 'section0002']);
      final container = await pumpApp(tester, core);

      expect(find.byType(EmptyVersionState), findsOneWidget);
      expect(find.text('This version has no sections yet'), findsOneWidget);
      expect(find.text('Add a section'), findsOneWidget);

      await tester.tap(find.text('Include sections...'));
      await settle(tester);

      expect(container.read(editorUiProvider).tab, InspectorTab.content);

      await closeApp(tester);
    },
  );

  testWidgets(
    'a resume without any section shows the empty state under the header',
    (tester) async {
      final core = FakeResumeCore();
      core.session
        ..sections = const []
        ..hiddenNodes.clear();
      await pumpApp(tester, core);

      final page = find.bySemanticsLabel(RegExp('^Page 1')).first;
      final message = find.text('This version has no sections yet');
      expect(message, findsOneWidget);
      expect(find.text('Include sections...'), findsOneWidget);
      // The header, drawn by the core, ends at 50 points; the message is below it.
      const headerBottom = 50 * 4 / 3;
      expect(
        tester.getTopLeft(message).dy - tester.getTopLeft(page).dy,
        greaterThan(headerBottom),
      );
      expect(
        find.byType(PageEditingSurface),
        findsOneWidget,
        reason: 'the header stays editable',
      );

      await closeApp(tester);
    },
  );

  testWidgets('a mouse wheel with Ctrl held zooms instead of scrolling', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());
    final page = find.bySemanticsLabel(RegExp('^Page 1')).first;
    final pointer = TestPointer(1, PointerDeviceKind.mouse);
    pointer.hover(tester.getCenter(page));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendEventToBinding(pointer.scroll(const Offset(0, -100)));
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await settle(tester);
    final zoomedIn = container.read(editorUiProvider).effectiveZoom;
    expect(zoomedIn, greaterThan(1));
    expect(container.read(editorUiProvider).fitWidth, isFalse);

    await tester.sendEventToBinding(pointer.scroll(const Offset(0, -100)));
    await settle(tester);
    expect(
      container.read(editorUiProvider).effectiveZoom,
      zoomedIn,
      reason: 'without a modifier the wheel scrolls',
    );
    await closeApp(tester);
  });

  testWidgets('dragging with Space held moves the canvas instead of the page', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());
    final canvas = find.byType(PageCanvas);
    final scroll = Scrollable.of(
      tester.element(find.bySemanticsLabel(RegExp('^Page 1')).first),
      axis: Axis.vertical,
    ).position;
    final center = tester.getCenter(canvas);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.space);
    await tester.pump();
    final gesture = await tester.startGesture(
      center,
      kind: PointerDeviceKind.mouse,
    );
    await gesture.moveBy(const Offset(0, -120));
    await gesture.up();
    await tester.sendKeyUpEvent(LogicalKeyboardKey.space);
    await settle(tester);
    expect(scroll.pixels, greaterThan(0));
    await closeApp(tester);
  });

  testWidgets('pinching on a trackpad zooms with the pinch, within the steps', (
    tester,
  ) async {
    final container = await pumpApp(tester, FakeResumeCore());
    container.read(editorUiProvider.notifier).actualSize();
    await settle(tester);
    final center = tester.getCenter(
      find.bySemanticsLabel(RegExp('^Page 1')).first,
    );
    final pointer = TestPointer(2, PointerDeviceKind.trackpad);

    await tester.sendEventToBinding(pointer.panZoomStart(center));
    await tester.sendEventToBinding(pointer.panZoomUpdate(center, scale: 1.5));
    await settle(tester);
    expect(container.read(editorUiProvider).effectiveZoom, closeTo(1.5, 1e-9));

    await tester.sendEventToBinding(pointer.panZoomUpdate(center, scale: 10));
    await tester.sendEventToBinding(pointer.panZoomEnd());
    await settle(tester);
    expect(container.read(editorUiProvider).effectiveZoom, zoomSteps.last);
    await closeApp(tester);
  });

  testWidgets('Add a section in the empty state opens the menu of sections', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.session.hiddenNodes.addAll(['section0001', 'section0002']);
    await pumpApp(tester, core);

    await tester.tap(find.text('Add a section'));
    await settle(tester);

    expect(find.byType(AddSectionMenu), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets(
    'a language that lacks texts gets a warning banner above the page',
    (tester) async {
      final core = FakeResumeCore();
      core.session.languagesValue = const LanguagesView(
        current: 'de',
        primary: 'en',
        all: ['en', 'de'],
      );
      core.session.untranslatedValue = const UntranslatedView(
        language: 'de',
        count: 3,
      );
      await pumpApp(tester, core);

      expect(find.byType(UntranslatedBanner), findsOneWidget);
      expect(find.text('3 texts are not translated to German'), findsOneWidget);
      expect(find.text('DE'), findsOneWidget);

      await closeApp(tester);
    },
  );
}
