import 'dart:convert';
import 'dart:io';

import 'package:resume_generator/app/app_config.dart';

/// The configuration of a test run on the data folder [dataFolder]: the settings file next to
/// it says the onboarding is done, so the window starts on the library. Pass
/// [onboardingDone] `false` to see a fresh installation.
AppConfig testConfig(
  String dataFolder, {
  bool createSample = false,
  bool onboardingDone = true,
}) {
  final settings = File('$dataFolder/.settings.json');
  settings.parent.createSync(recursive: true);
  if (onboardingDone) {
    settings.writeAsStringSync(
      jsonEncode({
        'settings_version': 1,
        'onboarding_completed': true,
        'interface_tour_shown': true,
      }),
    );
  }
  return AppConfig(dataFolder: dataFolder, createSample: createSample);
}
