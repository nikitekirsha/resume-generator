import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/native_resume_core.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_instances.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';
import 'package:resume_generator/features/settings/controller/interface_language.dart';

import 'app.dart';

import 'package:resume_generator/shell/window_chrome.dart';

import 'app_config.dart';
import 'fill_form_app.dart';
import 'launch_mode.dart';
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

/// Takes the place of the resume's Fill a form window, loads the native core, configures the
/// window and returns the window's widget: the second process of the application, which reads
/// the library of [launch] and writes nothing. [core] and [instances] default to the native core
/// and to the files of this machine.
///
/// Returns `null` when a window for the resume exists already; it has been asked to come to the
/// front and this process has nothing to show.
Future<Widget?> prepareFillForm(
  FillFormLaunch launch, {
  ResumeCore? core,
  FillFormInstances? instances,
}) async {
  WidgetsFlutterBinding.ensureInitialized();
  final windows = instances ?? FileFillFormInstances();
  if (!await windows.claim(launch.resumeId)) {
    await windows.ask(launch.resumeId);
    return null;
  }
  final resumeCore = core ?? await NativeResumeCore.load();
  await useInterfaceLanguage(launch.interfaceLanguage ?? 'en', resumeCore);
  await WindowSetup.configureFillForm();
  return FillFormApp(
    launch: launch,
    core: resumeCore,
    instances: windows,
    chrome: WindowSetup.chrome,
  );
}

/// Starts what the command line asks for: the application, or the Fill a form window.
///
/// Arguments that make no sense end the process with status 64 and a line on stderr.
Future<void> runResumeGenerator(List<String> arguments) async {
  switch (LaunchMode.parse(arguments)) {
    case MainWindowLaunch():
      runApp(await prepareApp());
    case FillFormMode(:final launch):
      final app = await prepareFillForm(launch);
      if (app == null) exit(0);
      runApp(app);
    case LaunchError(:final message):
      stderr.writeln(message);
      exit(64);
  }
}
