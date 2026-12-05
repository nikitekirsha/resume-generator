import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/view/agent_host.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/import/view/import_drop_target.dart';
import 'package:resume_generator/features/import/view/import_window.dart';
import 'package:resume_generator/features/library/view/library_window.dart';
import 'package:resume_generator/features/onboarding/view/onboarding_window.dart';
import 'package:resume_generator/features/update/controller/update_host.dart';
import 'package:resume_generator/features/settings/controller/interface_language.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/controller/storage_controller.dart';
import 'package:resume_generator/features/settings/view/settings_overlay.dart';
import 'package:resume_generator/shell/commands/shortcut_catalog.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_notices.dart';
import 'app_route.dart';
import 'commands/app_command.dart';
import 'editor_window.dart';
import 'status_bar.dart';
import 'window_chrome.dart';

/// The frame of the main window: the screen of the current route (the library, the editor, the
/// import or the onboarding) with the settings panel and toasts above it. A file dropped on the
/// library or the import starts an import.
///
/// Nothing is shown until the settings and the texts of the interface language are loaded: the
/// settings decide the first screen and the folder of the library.
class AppShell extends ConsumerWidget {
  /// Creates the shell; [chrome] says who draws the title bar.
  const AppShell({
    this.chrome = WindowChrome.system,
    this.draggableTitleBar = true,
    super.key,
  });

  /// Who draws the title bar; [WindowChrome.system] adds none.
  final WindowChrome chrome;

  /// Whether the application's title bar moves the window when dragged.
  final bool draggableTitleBar;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.listen(interfaceLanguageProvider, (previous, next) {
      final before = previous?.value;
      if (before != null && next.value != null && before != next.value) {
        rebuildForLanguage();
        if (ref.read(appRouteProvider) is EditorRoute) {
          unawaited(
            ref.read(editorControllerProvider.notifier).reloadForLanguage(),
          );
        }
      }
    });
    final loading =
        ref.watch(settingsProvider.select((settings) => settings.isLoading)) ||
        !ref.watch(interfaceLanguageProvider.select((l) => l.hasValue));
    // The route is read once the settings are loaded: they decide the first screen.
    final editing = !loading && ref.watch(appRouteProvider) is EditorRoute;
    return RgToasterHost(
      bottomInset: editing ? StatusBar.height : 0,
      child: AppNoticeHost(
        child: loading
            ? const ColoredBox(
                color: RgColors.bgWindow,
                child: SizedBox.expand(),
              )
            : BackupScheduleHost(
                child: UpdateHost(
                  child: AgentHost(child: _screens(context, ref)),
                ),
              ),
      ),
    );
  }

  Widget _screens(BuildContext context, WidgetRef ref) {
    final route = ref.watch(appRouteProvider);
    final panelOpen = ref.watch(
      settingsPanelProvider.select((panel) => panel.open),
    );
    final settings = ref.watch(shortcutMapProvider).of('settings');
    return CallbackShortcuts(
      bindings: {
        if (settings != null && route is! OnboardingRoute)
          settings.activator(apple: usesCommandKey): () =>
              ref.read(settingsPanelProvider.notifier).show(),
      },
      child: Stack(
        children: [
          Positioned.fill(child: _route(route)),
          if (panelOpen) const Positioned.fill(child: SettingsOverlay()),
        ],
      ),
    );
  }

  Widget _route(AppRoute route) => switch (route) {
    LibraryRoute() => ImportDropTarget(
      child: LibraryWindow(chrome: chrome, draggable: draggableTitleBar),
    ),
    EditorRoute() => EditorWindow(chrome: chrome, draggable: draggableTitleBar),
    ImportRoute() => ImportDropTarget(
      child: ImportWindow(chrome: chrome, draggable: draggableTitleBar),
    ),
    OnboardingRoute() => OnboardingWindow(
      chrome: chrome,
      draggable: draggableTitleBar,
    ),
  };
}
