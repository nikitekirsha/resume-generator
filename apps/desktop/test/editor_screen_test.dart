import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/src/bridge/api/views.dart';

import 'support/fake_resume_core.dart';

Future<void> pumpApp(
  WidgetTester tester,
  FakeResumeCore core, {
  bool customTitleBar = false,
}) async {
  tester.view
    ..physicalSize = const Size(1440, 900)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        appConfigProvider.overrideWithValue(
          const AppConfig(dataFolder: '/data', manageWindow: false),
        ),
        resumeCoreProvider.overrideWithValue(core),
      ],
      child: ResumeGeneratorApp(customTitleBar: customTitleBar),
    ),
  );
  // The core answers from memory; a few frames let the loading chain finish.
  for (var frame = 0; frame < 5; frame++) {
    await tester.pump(const Duration(milliseconds: 10));
  }
}

Future<void> closeApp(WidgetTester tester) =>
    tester.pumpWidget(const SizedBox());

void main() {
  testWidgets(
    'the canvas shows the first page with a label naming the resume',
    (tester) async {
      final semantics = tester.ensureSemantics();
      await pumpApp(tester, FakeResumeCore());

      expect(
        find.bySemanticsLabel(
          'Page 1 of 1: Alex Morgan – Senior Data Engineer',
        ),
        findsOneWidget,
      );

      await closeApp(tester);
      semantics.dispose();
    },
  );

  testWidgets(
    'the status bar shows save status, pages and words, and the score',
    (tester) async {
      await pumpApp(tester, FakeResumeCore());

      expect(find.text('Saved on this Mac'), findsOneWidget);
      expect(find.text('1 page · 195 words'), findsOneWidget);
      expect(find.text('Screening 92'), findsOneWidget);

      await closeApp(tester);
    },
  );

  testWidgets('the status bar follows the save status of the core', (
    tester,
  ) async {
    final core = FakeResumeCore();
    await pumpApp(tester, core);

    core.session.status = const StatusBarView(
      save: SaveStatusView(state: SaveState.couldNotSave, detail: 'disk full'),
      pages: 2,
      words: 1,
      screeningScore: 40,
    );
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump();

    expect(find.text('Could not save'), findsOneWidget);
    expect(find.text('2 pages · 1 word'), findsOneWidget);
    expect(find.text('Screening 40'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('an empty library shows why there is no page', (tester) async {
    await pumpApp(tester, FakeResumeCore(entries: const []));

    expect(find.text('There is no resume in the library yet.'), findsOneWidget);

    await closeApp(tester);
  });

  testWidgets('the macOS title bar names the resume and its open version', (
    tester,
  ) async {
    await pumpApp(tester, FakeResumeCore(), customTitleBar: true);

    expect(find.text('Data engineer'), findsOneWidget);
    expect(find.text('Senior'), findsOneWidget);

    await closeApp(tester);
  });
}
