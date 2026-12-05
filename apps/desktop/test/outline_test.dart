import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/editor/view/page_canvas.dart';
import 'package:resume_generator/features/outline/view/outline_panel.dart';
import 'package:resume_generator/features/page_controls/controller/page_controls_controller.dart';
import 'package:resume_generator/features/page_controls/view/add_section_menu.dart';
import 'package:resume_generator/features/page_controls/view/contact_popover.dart';
import 'package:resume_generator/src/bridge/api/editing.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_document_session.dart';
import 'support/fake_resume_core.dart';
import 'support/fixture_core.dart';
import 'support/pump_app.dart';

Finder _eye(RgIcons icon) =>
    find.byWidgetPredicate((w) => w is RgIcon && w.icon == icon);

Finder _inOutline(Finder finder) =>
    find.descendant(of: find.byType(OutlinePanel), matching: finder);

double _canvasOffset(WidgetTester tester) => tester
    .state<ScrollableState>(
      find
          .descendant(
            of: find.byType(PageCanvas),
            matching: find.byType(Scrollable),
          )
          .first,
    )
    .position
    .pixels;

FakeResumeCore _fixtureCoreWithRealSections() {
  final core = fixtureCore();
  core.session.sections = [
    SectionRowView(
      id: PageFixture.nodeOfRun('Summary'),
      kind: SectionKindView.summary,
      label: 'Summary',
      hidden: false,
    ),
    SectionRowView(
      id: PageFixture.nodeOfRun('Experience'),
      kind: SectionKindView.experience,
      label: 'Experience',
      count: 3,
      hidden: false,
    ),
    SectionRowView(
      id: PageFixture.nodeOfRun('Languages'),
      kind: SectionKindView.languages,
      label: 'Languages',
      count: 3,
      hidden: false,
    ),
  ];
  core.session.hiddenNodes.clear();
  return core;
}

void main() {
  testWidgets(
    'the outline lists the header, contacts, sections and versions with their counts and scores',
    (tester) async {
      await pumpApp(tester, FakeResumeCore());

      for (final text in [
        'OUTLINE',
        'VERSIONS',
        'Header',
        'Contacts',
        '5',
        'Summary',
        'Experience',
        'Projects',
        'Add section',
        'Senior',
        '92',
        'Startup',
        '81',
      ]) {
        expect(_inOutline(find.text(text)), findsOneWidget, reason: text);
      }

      await closeApp(tester);
    },
  );

  testWidgets(
    'Contacts opens the popover that adds the first contact while there is none',
    (tester) async {
      final session = FakeDocumentSession()..showContactsHint(shown: true);
      session.extraBlocks.add(
        const PageBlockView(
          node: 'contacts',
          kind: BlockKindView.contacts,
          section: 'contacts',
          page: 0,
          rect: RectView(x: 50, y: 5, width: 530, height: 10),
        ),
      );
      final core = FakeResumeCore(session: session);
      session.contactsCount = 0;
      final container = await pumpApp(tester, core);
      container.read(pageControlsProvider.notifier).refreshBlocks();

      await tester.tap(_inOutline(find.text('Contacts')));
      await settle(tester);

      expect(find.byType(ContactPopover), findsOneWidget);
      expect(find.text('Remove'), findsNothing);

      await closeApp(tester);
    },
  );

  testWidgets('Contacts only scrolls while the resume has contacts', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());

    await tester.tap(_inOutline(find.text('Contacts')));
    await settle(tester);

    expect(find.byType(ContactPopover), findsNothing);

    await closeApp(tester);
  });

  testWidgets('a hidden section shows the crossed eye and no count', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore());

    expect(_inOutline(_eye(RgIcons.eyeOff)), findsOneWidget);
    expect(_inOutline(find.text('2')), findsNothing);

    await closeApp(tester);
  });

  testWidgets(
    'the eye hides a section in the open version and the outline follows',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);
      final eyes = _inOutline(_eye(RgIcons.eye));
      final before = eyes.evaluate().length;

      // Contacts, Summary, Experience have an eye; tap the one of Experience.
      await tester.tap(eyes.at(2));
      await settle(tester);

      expect(core.session.calls, contains('setIncluded section0002 false'));
      expect(_inOutline(_eye(RgIcons.eye)), findsNWidgets(before - 1));
      expect(_inOutline(_eye(RgIcons.eyeOff)), findsNWidgets(2));

      await tester.tap(_inOutline(_eye(RgIcons.eyeOff)).first);
      await settle(tester);
      expect(
        core.session.calls.where((call) => call.startsWith('setIncluded')),
        hasLength(2),
      );

      await closeApp(tester);
    },
  );

  testWidgets('dragging a section row onto another moves the section and the '
      'outline follows', (tester) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);
    final summary = tester.getCenter(_inOutline(find.text('Summary')));
    final projects = tester.getRect(_inOutline(find.text('Projects')));

    final mouse = await tester.startGesture(
      summary,
      kind: PointerDeviceKind.mouse,
    );
    await mouse.moveBy(const Offset(0, 10));
    await tester.pump();
    await mouse.moveTo(Offset(summary.dx, projects.center.dy + 10));
    await tester.pump();
    await mouse.up();
    await settle(tester);

    expect(core.session.calls, contains('moveBefore section0001 null'));
    expect(core.session.undoLabel, 'Move section');
    final labels = [
      for (final row in tester.widgetList<RgOutlineRow>(
        _inOutline(find.byType(RgOutlineRow)),
      ))
        row.label,
    ];
    expect(labels.indexOf('Summary'), greaterThan(labels.indexOf('Projects')));
    await closeApp(tester);
  });

  testWidgets('the header and contacts rows have no grip and cannot be '
      'dragged', (tester) async {
    await pumpApp(tester, FakeResumeCore());
    final rows = tester.widgetList<RgOutlineRow>(
      _inOutline(find.byType(RgOutlineRow)),
    );
    expect(
      rows.firstWhere((row) => row.label == 'Header').reorderable,
      isFalse,
    );
    expect(
      rows.firstWhere((row) => row.label == 'Contacts').reorderable,
      isFalse,
    );
    expect(
      rows.firstWhere((row) => row.label == 'Experience').reorderable,
      isTrue,
    );
    await closeApp(tester);
  });

  testWidgets('clicking a version opens it', (tester) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    await tester.tap(_inOutline(find.text('Startup')));
    await settle(tester);

    expect(core.session.calls, contains('selectVersion version00002'));
    expect(
      find.descendant(
        of: find.byType(OutlinePanel),
        matching: find.byWidgetPredicate(
          (w) => w is RgOutlineRow && w.label == 'Startup' && w.selected,
        ),
      ),
      findsOneWidget,
    );

    await closeApp(tester);
  });

  testWidgets('clicking a section scrolls the canvas to it and selects it', (
    tester,
  ) async {
    final core = _fixtureCoreWithRealSections();
    final container = await pumpApp(tester, core);
    expect(_canvasOffset(tester), 0);

    await tester.tap(_inOutline(find.text('Languages')));
    await settle(tester);

    expect(_canvasOffset(tester), greaterThan(100));
    expect(
      container.read(editorUiProvider).selectedSection,
      PageFixture.nodeOfRun('Languages'),
    );

    await closeApp(tester);
  });

  testWidgets('scrolling the canvas selects the section in view', (
    tester,
  ) async {
    final core = _fixtureCoreWithRealSections();
    final container = await pumpApp(tester, core);
    expect(container.read(editorUiProvider).selectedSection, 'header');

    await tester.drag(find.byType(PageCanvas), const Offset(0, -500));
    await settle(tester);

    expect(container.read(editorUiProvider).selectedSection, isNot('header'));

    await closeApp(tester);
  });

  testWidgets(
    'Add section opens the menu of sections and adds the one chosen',
    (tester) async {
      final core = FakeResumeCore();
      await pumpApp(tester, core);

      await tester.tap(_inOutline(find.text('Add section')));
      await settle(tester);
      expect(find.text('Find a section'), findsOneWidget);
      for (final label in const [
        'Projects',
        'Certifications',
        'Publications and talks',
        'Volunteering',
        'Awards',
        'Text block',
        'List of items',
      ]) {
        expect(
          find.descendant(
            of: find.byType(AddSectionMenu),
            matching: find.text(label),
          ),
          findsOneWidget,
          reason: label,
        );
      }

      await tester.tap(
        find.descendant(
          of: find.byType(AddSectionMenu),
          matching: find.text('Awards'),
        ),
      );
      await settle(tester);

      expect(core.session.calls, contains('insertSection awards null'));
      expect(find.text('Find a section'), findsNothing);

      await closeApp(tester);
    },
  );

  testWidgets('closing the outline leaves a rail with one icon per row', (
    tester,
  ) async {
    final core = FakeResumeCore();
    final container = await pumpApp(tester, core);

    unawaited(Future(container.read(editorUiProvider.notifier).toggleOutline));
    await settle(tester);

    expect(find.byType(OutlinePanel), findsNothing);
    expect(tester.getSize(find.byType(OutlineRail)).width, 52);
    // Header, Contacts, three sections, Add section, two versions, New version.
    expect(
      find.descendant(
        of: find.byType(OutlineRail),
        matching: find.byType(RgIconButton),
      ),
      findsNWidgets(9),
    );
    await tester.tap(find.bySemanticsLabel('Startup'));
    await settle(tester);
    expect(core.session.calls, contains('selectVersion version00002'));

    await closeApp(tester);
  });

  testWidgets('the outline is 232 px wide on bg/sidebar', (tester) async {
    await pumpApp(tester, FakeResumeCore());

    expect(tester.getSize(find.byType(OutlinePanel)).width, 232);

    await closeApp(tester);
  });
}
