import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/library/view/resume_card.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:rg_ui/rg_ui.dart';

import 'support/open_resume.dart';

/// The plain text of the design's resume, with an end date the importer is unsure about.
const String _sample = '''Alex Morgan
Senior Data Engineer
Berlin, Germany · alex.morgan@example.com · +49 1512 3456789

EXPERIENCE
Senior Data Engineer, Northwind Logistics    Mar 2021 – Present
- Designed the shipment-tracking warehouse used by operations and billing
- Moved 40 nightly jobs to dbt with data contracts

Data Engineer, Clinic Labs    Jun 2018 – 02/21
- Built a streaming ingest for clinic events (Kafka, Flink)

EDUCATION
BSc Computer Science, Technical University of Berlin    2012 – 2016
''';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('a text file is imported, reviewed and created; the editor shows '
      'it and the library lists its card', (tester) async {
    final folder = Directory.systemTemp.createTempSync('rg_library');
    addTearDown(() => folder.deleteSync(recursive: true));
    final file = File('${folder.path}/alex-morgan.txt')
      ..writeAsStringSync(_sample);

    await tester.pumpWidget(
      await prepareApp(config: AppConfig(dataFolder: '${folder.path}/data')),
    );
    final container = ProviderScope.containerOf(
      tester.element(find.byType(AppShell)),
    );
    await pumpUntil(
      tester,
      () => find.text('No resumes yet').evaluate().isNotEmpty,
      reason: 'the empty library',
    );

    // Dropping a file calls this; the file panel cannot be driven from a test.
    await container.read(importFlowProvider.notifier).readFile(file.path);
    await pumpUntil(
      tester,
      () => find.text('Review what we found').evaluate().isNotEmpty,
      reason: 'the review',
    );
    expect(find.text('Import · alex-morgan.txt'), findsOneWidget);
    expect(find.text('Alex Morgan'), findsWidgets);
    expect(find.text('Check'), findsWidgets);

    await tester.tap(find.text('Create resume'));
    final pageLabel = find.bySemanticsLabel(
      RegExp(r'^Page 1 of \d+: Alex Morgan'),
    );
    final semantics = tester.ensureSemantics();
    await pumpUntil(
      tester,
      () => pageLabel.evaluate().isNotEmpty,
      reason: 'the new resume in the editor',
    );
    expect(container.read(appRouteProvider), isA<EditorRoute>());
    expect(find.text('Export PDF'), findsOneWidget);

    // The breadcrumb goes back to the library, where the resume has its card.
    await tester.tap(find.bySemanticsLabel(RegExp(r'^Back to the library')));
    await pumpUntil(
      tester,
      () => find.byType(ResumeCard).evaluate().isNotEmpty,
      reason: 'the card of the new resume',
    );
    expect(container.read(appRouteProvider), isA<LibraryRoute>());
    expect(find.byType(ResumeCard), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(RgThumbnailCard),
        matching: find.textContaining('1 version'),
      ),
      findsOneWidget,
    );
    semantics.dispose();
    await tester.pumpWidget(const SizedBox());
  });
}
