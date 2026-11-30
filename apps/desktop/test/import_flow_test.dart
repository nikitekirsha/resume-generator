import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/import/controller/resume_file_picker.dart';
import 'package:resume_generator/features/import/model/import_stage.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/fake_library.dart';
import 'support/fake_resume_core.dart';
import 'support/pump_app.dart';

final class _Picker implements ResumeFilePicker {
  _Picker(this.path);

  final String? path;

  @override
  Future<String?> choose() async => path;
}

/// An import flow that starts on [stage].
final class _FixedFlow extends ImportFlow {
  _FixedFlow(this.stage);

  final ImportStage stage;

  @override
  ImportStage build() => stage;
}

Future<(ProviderContainer, FakeResumeCore)> _pumpLibrary(
  WidgetTester tester, {
  String? pickedPath,
  FakeResumeCore? core,
}) async {
  final fake = core ?? FakeResumeCore();
  final container = await pumpApp(
    tester,
    fake,
    start: const LibraryRoute(),
    overrides: [
      resumeFilePickerProvider.overrideWithValue(_Picker(pickedPath)),
    ],
  );
  return (container, fake);
}

Future<void> _review(WidgetTester tester, ProviderContainer container) async {
  await container
      .read(importFlowProvider.notifier)
      .readFile('/home/alex-morgan-cv.pdf');
  await settle(tester);
}

void main() {
  testWidgets('Import… opens the drop screen with its two ways in', (
    tester,
  ) async {
    final (container, _) = await _pumpLibrary(tester);
    await tester.tap(find.text('Import…'));
    await settle(tester);
    expect(container.read(appRouteProvider), const ImportRoute());
    expect(find.text('Import'), findsOneWidget);
    expect(find.text('Drop your resume here'), findsOneWidget);
    expect(
      find.text(
        'PDF, DOCX, plain text, or the ZIP from LinkedIn’s “Get a copy of your data”',
      ),
      findsOneWidget,
    );
    expect(find.text('Choose file…'), findsOneWidget);
    expect(find.text('Paste text'), findsOneWidget);
    expect(
      find.text(
        'Files are read on this Mac. Nothing is uploaded. Scanned PDFs '
        'without text can’t be read yet.',
      ),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('Choose file… reads the chosen file and shows the review', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(
      tester,
      pickedPath: '/home/alex-morgan-cv.pdf',
    );
    await tester.tap(find.text('Import a file'));
    await settle(tester);
    await tester.tap(find.text('Choose file…'));
    await settle(tester);
    expect(container.read(importFlowProvider), isA<ImportReviewStage>());
    expect(find.text('Import · alex-morgan-cv.pdf'), findsOneWidget);
    expect(core.library.pending, isNotEmpty);
    await closeApp(tester);
  });

  testWidgets('cancelling the file panel stays on the drop screen', (
    tester,
  ) async {
    await _pumpLibrary(tester);
    await tester.tap(find.text('Import a file'));
    await settle(tester);
    await tester.tap(find.text('Choose file…'));
    await settle(tester);
    expect(find.text('Drop your resume here'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('the LinkedIn screen lists the steps and takes the ZIP', (
    tester,
  ) async {
    final (_, core) = await _pumpLibrary(
      tester,
      pickedPath: '/home/Basic_LinkedInDataExport.zip',
    );
    await tester.tap(find.text('LinkedIn data'));
    await settle(tester);
    expect(find.text('Import · LinkedIn data'), findsOneWidget);
    expect(find.text('Import from LinkedIn'), findsOneWidget);
    expect(find.text('Drop the ZIP here'), findsOneWidget);
    expect(find.textContaining('LinkedIn emails a link'), findsOneWidget);
    await tester.tap(find.text('Choose a file…'));
    await settle(tester);
    expect(
      core.library.pending.values.single.name,
      'Basic_LinkedInDataExport.zip',
    );
    await closeApp(tester);
  });

  testWidgets('the paste screen counts what it recognizes and reads the text', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await tester.tap(find.text('Paste text'));
    await settle(tester);
    expect(find.text('Import · Paste text'), findsOneWidget);
    expect(find.text('Paste the text of your resume'), findsOneWidget);
    expect(find.text('Paste or type the text of your resume'), findsOneWidget);
    RgButton review() => tester.widget<RgButton>(
      find.widgetWithText(RgButton, 'Review what we found'),
    );
    expect(review().onPressed, isNull);

    await tester.enterText(
      find.byType(EditableText),
      'Alex Morgan\nEXPERIENCE\nEngineer',
    );
    await tester.pump();
    expect(
      find.text('4 words · 1 section and 1 job recognized so far'),
      findsOneWidget,
    );
    expect(review().onPressed, isNotNull);
    await tester.tap(find.text('Review what we found'));
    await settle(tester);
    expect(container.read(importFlowProvider), isA<ImportReviewStage>());
    expect(core.library.originals.values.single, contains('EXPERIENCE'));
    await closeApp(tester);
  });

  testWidgets('the reading screen shows the steps the core reported', (
    tester,
  ) async {
    await pumpApp(
      tester,
      FakeResumeCore(),
      start: const ImportRoute(),
      overrides: [
        importFlowProvider.overrideWith(
          () => _FixedFlow(
            const ImportReadingStage(
              source: 'alex-morgan-cv.pdf',
              steps: [
                ImportProgressView(
                  step: ImportStepView.readText,
                  finished: false,
                ),
                ImportProgressView(
                  step: ImportStepView.readText,
                  finished: true,
                  pages: 1,
                ),
                ImportProgressView(
                  step: ImportStepView.findSectionsAndDates,
                  finished: false,
                ),
              ],
            ),
          ),
        ),
      ],
    );
    expect(find.text('Import · alex-morgan-cv.pdf'), findsOneWidget);
    expect(find.text('alex-morgan-cv.pdf'), findsOneWidget);
    expect(find.text('Read the text layer: 1 page'), findsOneWidget);
    expect(find.text('Finding sections and dates'), findsOneWidget);
    expect(find.text('Checking contacts and links'), findsOneWidget);
    expect(
      tester.widget<RgProgressBar>(find.byType(RgProgressBar)).value,
      closeTo(0.5, 0.001),
    );
    await closeApp(tester);
  });

  testWidgets('the review lists the original, each row with OK or Check and '
      'the note about unmatched lines', (tester) async {
    final (container, _) = await _pumpLibrary(tester);
    await _review(tester, container);
    expect(find.text('Review what we found'), findsOneWidget);
    expect(
      find.text(
        'Read on this Mac, nothing was uploaded. 6 sections, 2 need a look.',
      ),
      findsOneWidget,
    );
    expect(find.text('ORIGINAL'), findsOneWidget);
    expect(find.text('Page 1 of 1 · text layer found'), findsOneWidget);
    expect(find.text('Text of alex-morgan-cv.pdf'), findsOneWidget);
    for (final field in [
      'Name',
      'Headline',
      'Contacts',
      'Experience',
      'Skills',
      'Education',
    ]) {
      expect(find.text(field), findsOneWidget, reason: field);
    }
    expect(find.text('OK'), findsNWidgets(4));
    expect(find.text('Check'), findsNWidgets(2));
    expect(
      find.text('3 jobs · Clinic Labs: end date reads “02/21”'),
      findsOneWidget,
    );
    expect(find.text('14 skills in one line. Group them?'), findsOneWidget);
    expect(
      find.text('2 unmatched lines will be kept as notes.'),
      findsOneWidget,
    );
    expect(find.text('Cancel'), findsOneWidget);
    expect(find.text('Create resume'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('a doubtful date is confirmed or edited, and a typo says so', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await _review(tester, container);
    final end = find.widgetWithText(RgTextField, 'End date');
    expect(tester.widget<RgTextField>(end).controller.text, 'Feb 2021');
    expect(
      find.text('Looks like February 2021. Confirm or edit.'),
      findsOneWidget,
    );

    await tester.enterText(
      find.descendant(of: end, matching: find.byType(EditableText)),
      'soon',
    );
    await tester.tap(find.text('Confirm'));
    await settle(tester);
    expect(find.text('“soon” is not a date'), findsOneWidget);
    expect(find.text('Check'), findsNWidgets(2));

    await tester.enterText(
      find.descendant(of: end, matching: find.byType(EditableText)),
      'Mar 2021',
    );
    await tester.tap(find.text('Confirm'));
    await settle(tester);
    expect(
      core.library.calls,
      contains('resolveDoubtDates 1 Jun 2018|Mar 2021'),
    );
    expect(find.text('Check'), findsOneWidget);
    expect(
      find.text(
        'Read on this Mac, nothing was uploaded. 6 sections, 1 needs a look.',
      ),
      findsNothing,
    );
    await closeApp(tester);
  });

  testWidgets('removing a proposed skill group asks the core to drop it', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await _review(tester, container);
    final cloud = find.widgetWithText(
      RgTag,
      'Cloud: AWS, GCP, Terraform, Docker, …',
    );
    expect(cloud, findsOneWidget);
    await tester.tap(
      find.descendant(of: cloud, matching: find.byType(RgPressable)),
    );
    await settle(tester);
    expect(core.library.calls, contains('removeProposedGroup 2 2'));
    expect(find.textContaining('Cloud:'), findsNothing);
    expect(find.textContaining('Languages:'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('Create resume makes the resume and opens it in the editor', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await _review(tester, container);
    await tester.tap(find.text('Create resume'));
    await settle(tester);
    await settle(tester);
    expect(
      core.library.calls.any((c) => c.startsWith('createFromImport')),
      isTrue,
    );
    expect(container.read(appRouteProvider), const EditorRoute('resume000099'));
    expect(find.text('Alex Morgan'), findsWidgets);
    await closeApp(tester);
  });

  testWidgets('Cancel on a draft just read throws it away and goes back', (
    tester,
  ) async {
    final (container, core) = await _pumpLibrary(tester);
    await _review(tester, container);
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    expect(core.library.pending, isEmpty);
    expect(find.text('Untitled import'), findsNothing);
    await closeApp(tester);
  });

  testWidgets('Esc on a review opened from the library keeps the draft there', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.library
      ..pending['draft1'] = fakePending(id: 'draft1')
      ..entries.add(
        const LibraryEntry(
          id: 'draft1',
          name: 'alex-morgan-cv.pdf',
          file: '',
          damaged: false,
          modifiedUnixMs: 1,
          versions: [],
          archived: false,
          source: ImportSourceKindView.pdf,
          pendingImport: true,
        ),
      );
    final (container, _) = await _pumpLibrary(tester, core: core);
    await container.read(importFlowProvider.notifier).openPending('draft1');
    await settle(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    expect(core.library.pending, contains('draft1'));
    await closeApp(tester);
  });

  testWidgets('a scanned PDF says it has no text and offers the alternatives', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.library.importFailure = const BridgeError(
      kind: BridgeErrorKind.importNoTextLayer,
      message: 'the PDF has no text layer',
    );
    final (container, _) = await _pumpLibrary(tester, core: core);
    await container
        .read(importFlowProvider.notifier)
        .readFile('/home/scan.pdf');
    await settle(tester);
    expect(find.text('Import · scan.pdf'), findsOneWidget);
    expect(find.text('This PDF has no text to read'), findsOneWidget);
    expect(
      find.textContaining('It looks like a scan: every page is a picture.'),
      findsOneWidget,
    );
    expect(find.text('Choose another file…'), findsOneWidget);
    await tester.tap(find.text('Paste the text instead'));
    await settle(tester);
    expect(find.text('Paste the text of your resume'), findsOneWidget);
    await closeApp(tester);
  });

  testWidgets('another kind of failure shows the core\'s reason', (
    tester,
  ) async {
    final core = FakeResumeCore();
    core.library.importFailure = const BridgeError(
      kind: BridgeErrorKind.importUnreadable,
      message: 'resume.png: this kind of file cannot be imported',
    );
    final (container, _) = await _pumpLibrary(tester, core: core);
    await container
        .read(importFlowProvider.notifier)
        .readFile('/home/resume.png');
    await settle(tester);
    expect(find.text('This file can’t be read'), findsOneWidget);
    expect(
      find.text('Resume.png: this kind of file cannot be imported.'),
      findsOneWidget,
    );
    await closeApp(tester);
  });

  testWidgets('a file dropped on the library starts an import', (tester) async {
    final (container, core) = await _pumpLibrary(tester);
    // The drop target calls this when the platform delivers a file.
    await container.read(importFlowProvider.notifier).readFile('/home/cv.docx');
    await settle(tester);
    expect(
      core.library.pending.values.single.source,
      ImportSourceKindView.docx,
    );
    expect(container.read(appRouteProvider), const ImportRoute());
    await closeApp(tester);
  });

  testWidgets('the back button of the import goes to the library', (
    tester,
  ) async {
    final (container, _) = await _pumpLibrary(tester);
    await tester.tap(find.text('Import…'));
    await settle(tester);
    await tester.tap(find.bySemanticsLabel('Back to the library'));
    await settle(tester);
    expect(container.read(appRouteProvider), const LibraryRoute());
    await closeApp(tester);
  });
}
