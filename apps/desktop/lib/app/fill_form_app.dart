import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_controller.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_instances.dart';
import 'package:resume_generator/features/fill_form/model/fill_form_launch.dart';
import 'package:resume_generator/features/fill_form/view/fill_form_screen.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:rg_ui/rg_ui.dart';

/// The application of the Fill a form process: one screen on the library of [launch], with its
/// providers. It has no settings, no autosave, no onboarding and no agent server.
class FillFormApp extends StatelessWidget {
  /// The window of [launch] on [core]; [instances] is where requests to come to the front
  /// arrive, and [chrome] says who draws the title bar.
  const FillFormApp({
    required this.launch,
    required this.core,
    required this.instances,
    this.chrome = WindowChrome.system,
    this.overrides = const [],
    super.key,
  });

  /// What the window lists and where it reads from.
  final FillFormLaunch launch;

  /// The core the library is opened through.
  final ResumeCore core;

  /// The windows of the machine; this process holds the one of [launch].
  final FillFormInstances instances;

  /// Who draws the title bar.
  final WindowChrome chrome;

  /// Further provider overrides; tests replace the native window.
  final List<Override> overrides;

  @override
  Widget build(BuildContext context) {
    return ProviderScope(
      overrides: [
        resumeCoreProvider.overrideWithValue(core),
        fillFormLaunchProvider.overrideWithValue(launch),
        fillFormInstancesProvider.overrideWithValue(instances),
        ...overrides,
      ],
      child: WidgetsApp(
        title: tr('Fill a form'),
        color: RgColors.accentDefault,
        debugShowCheckedModeBanner: false,
        textStyle: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
        home: FillFormScreen(chrome: chrome),
        pageRouteBuilder: <T>(settings, builder) => PageRouteBuilder<T>(
          settings: settings,
          pageBuilder: (context, _, _) => builder(context),
        ),
      ),
    );
  }
}
