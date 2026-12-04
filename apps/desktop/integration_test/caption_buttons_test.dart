import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:window_manager/window_manager.dart';

import 'support/open_resume.dart';
import 'support/test_config.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'the caption buttons of the frameless window are drawn, and Maximize and Minimize reach '
    'the window manager',
    (tester) async {
      final folder = Directory.systemTemp.createTempSync('rg_integration');
      addTearDown(() => folder.deleteSync(recursive: true));
      final semantics = tester.ensureSemantics();
      await tester.pumpWidget(
        await prepareApp(config: testConfig(folder.path, createSample: true)),
      );
      await pumpUntil(
        tester,
        () => find.bySemanticsLabel('Maximize').evaluate().isNotEmpty,
        reason: 'the caption buttons',
      );
      expect(find.bySemanticsLabel('Minimize'), findsOneWidget);
      expect(find.bySemanticsLabel('Close'), findsOneWidget);

      final window = WindowManager.instance.getCurrent()!;
      expect(window.isMaximized, isFalse);
      await tester.tap(find.bySemanticsLabel('Maximize'));
      await pumpUntil(
        tester,
        () => window.isMaximized,
        reason: 'the window to maximize',
      );

      await tester.tap(find.bySemanticsLabel('Maximize'));
      await pumpUntil(
        tester,
        () => !window.isMaximized,
        reason: 'the window to be restored',
      );

      await tester.tap(find.bySemanticsLabel('Minimize'));
      await pumpUntil(
        tester,
        () => window.isMinimized,
        reason: 'the window to minimize',
      );
      window.restore();
      await pumpUntil(
        tester,
        () => !window.isMinimized,
        reason: 'the window to come back',
      );
      semantics.dispose();
    },
    skip: !(Platform.isWindows || Platform.isLinux),
  );
}
