import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/native_resume_core.dart';
import 'package:resume_generator/core/resume_core.dart';

import 'app.dart';
import 'package:resume_generator/shell/window_chrome.dart';

import 'app_config.dart';
import 'window_setup.dart';

/// Loads the native core, configures the window and returns the application widget with its
/// providers.
///
/// [config] and [core] default to this process's and to the native core; the integration test
/// passes its own data folder.
Future<Widget> prepareApp({AppConfig? config, ResumeCore? core}) async {
  WidgetsFlutterBinding.ensureInitialized();
  final appConfig = config ?? AppConfig.forThisProcess();
  final resumeCore = core ?? await NativeResumeCore.load();
  if (appConfig.manageWindow) {
    await WindowSetup.configure();
  }
  return ProviderScope(
    overrides: [
      appConfigProvider.overrideWithValue(appConfig),
      resumeCoreProvider.overrideWithValue(resumeCore),
    ],
    child: ResumeGeneratorApp(
      chrome: appConfig.manageWindow ? WindowSetup.chrome : WindowChrome.system,
    ),
  );
}

/// Starts the application.
Future<void> runResumeGenerator() async => runApp(await prepareApp());
