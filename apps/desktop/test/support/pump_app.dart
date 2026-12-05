import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/app/app.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:resume_generator/shell/window_chrome.dart';

import 'fake_resume_core.dart';

/// Shows the whole window at [size], 1440 by 900 unless told otherwise, on the fake [core] and waits for it to load. The window
/// starts on the editor of the fake core's first resume; pass [start] for another screen, or
/// `null` to let the settings decide (the onboarding on a fresh installation).
///
/// The platform reads as macOS, so shortcuts and key chips use ⌘. [revealed] collects the paths
/// "Show in Finder" was asked to show.
Future<ProviderContainer> pumpApp(
  WidgetTester tester,
  FakeResumeCore core, {
  WindowChrome chrome = WindowChrome.macos,
  List<String>? revealed,
  List<Override> overrides = const [],
  AppConfig config = const AppConfig(dataFolder: '/data', manageWindow: false),
  AppRoute? start = const EditorRoute('resume000001'),
  Size size = const Size(1440, 900),
}) async {
  debugDefaultTargetPlatformOverride = TargetPlatform.macOS;
  addTearDown(() => debugDefaultTargetPlatformOverride = null);
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        appConfigProvider.overrideWithValue(config),
        resumeCoreProvider.overrideWithValue(core),
        if (start != null) startRouteProvider.overrideWithValue(start),
        fileRevealerProvider.overrideWithValue((path) async {
          revealed?.add(path);
        }),
        ...overrides,
      ],
      child: ResumeGeneratorApp(chrome: chrome),
    ),
  );
  await settle(tester);
  return ProviderScope.containerOf(tester.element(find.byType(WidgetsApp)));
}

/// Lets the loading chain and the intents that follow a gesture finish.
Future<void> settle(WidgetTester tester) async {
  for (var frame = 0; frame < 6; frame++) {
    await tester.pump(const Duration(milliseconds: 20));
  }
}

/// Removes the app so timers and overlays are disposed before the test ends.
Future<void> closeApp(WidgetTester tester) =>
    tester.pumpWidget(const SizedBox());
