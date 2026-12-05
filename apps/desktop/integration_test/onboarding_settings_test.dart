import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:resume_generator/app/run_app.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/app_shell.dart';

import 'support/open_resume.dart';
import 'support/test_config.dart';
import 'support/data_folder.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('a fresh installation shows the onboarding; finishing it writes '
      'the hidden settings file, and the settings show the real library', (
    tester,
  ) async {
    final folder = temporaryDataFolder('rg_onboarding');
    final data = '${folder.path}/data';

    await tester.pumpWidget(
      await prepareApp(config: testConfig(data, onboardingDone: false)),
    );
    final container = ProviderScope.containerOf(
      tester.element(find.byType(AppShell)),
    );
    await pumpUntil(
      tester,
      () => find.text('HOW DO YOU WANT TO START?').evaluate().isNotEmpty,
      reason: 'the onboarding',
    );
    expect(container.read(appRouteProvider), const OnboardingRoute());

    await tester.tap(find.text('Continue'));
    await tester.pump(const Duration(milliseconds: 200));
    await tester.tap(find.text('US Letter'));
    await tester.pump(const Duration(milliseconds: 200));
    await tester.tap(find.text('Open Resume Generator'));
    await pumpUntil(
      tester,
      () => container.read(appRouteProvider) is ImportRoute,
      reason: 'the import screen',
    );

    final file = File('$data/.settings.json');
    await pumpUntil(
      tester,
      () => file.existsSync(),
      reason: 'the settings file',
    );
    final written = jsonDecode(file.readAsStringSync()) as Map<String, Object?>;
    expect(written['onboarding_completed'], true);
    expect((written['general']! as Map)['paper_size'], 'us_letter');

    // The settings show the numbers of the library the core opened, which starts with the
    // example resumes.
    container.read(settingsPanelProvider.notifier).show(SettingsPane.storage);
    await pumpUntil(
      tester,
      () => find.textContaining('3 resumes').evaluate().isNotEmpty,
      reason: 'the numbers of the library',
    );
    await tester.pumpWidget(const SizedBox());
  });
}
