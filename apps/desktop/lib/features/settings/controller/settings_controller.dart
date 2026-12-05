import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

/// The application settings: loaded once at start, written to the settings file on every change
/// and given to the library (`CoreLibrary.applySettings`) by [libraryProvider].
///
/// A damaged file loads as the defaults, and a toast says so once.
final settingsProvider =
    AsyncNotifierProvider<SettingsController, SettingsView>(
      SettingsController.new,
    );

/// The settings now, or the defaults of a fresh installation while they load.
final currentSettingsProvider = Provider<SettingsView>(
  (ref) =>
      ref.watch(settingsProvider).value ??
      ref.read(resumeCoreProvider).defaultSettings(),
);

/// The folder of the library: the one the settings choose, else the platform's.
final dataFolderProvider = FutureProvider<String>((ref) async {
  final chosen = await ref.watch(
    settingsProvider.selectAsync((settings) => settings.storage.dataFolder),
  );
  return chosen ?? ref.read(appConfigProvider).dataFolder;
});

/// The folder of the library as a plain value: the settings' folder once known, else the
/// platform's.
final activeDataFolderProvider = Provider<String>(
  (ref) =>
      ref.watch(dataFolderProvider).value ??
      ref.read(appConfigProvider).dataFolder,
);

/// The controller behind [settingsProvider].
class SettingsController extends AsyncNotifier<SettingsView> {
  Future<void> _saving = Future.value();

  @override
  Future<SettingsView> build() async {
    final core = ref.read(resumeCoreProvider);
    final path = ref.read(appConfigProvider).settingsPath;
    try {
      final loaded = await core.loadSettings(path);
      final damaged = loaded.damagedCopy;
      if (damaged != null) {
        Future.microtask(() {
          if (!ref.mounted) return;
          ref
              .read(appNoticesProvider.notifier)
              .postError(
                tr(
                  'The settings file was damaged, so the defaults are in use. '
                  'The damaged file was kept as {name}.',
                  {'name': p.basename(damaged)},
                ),
              );
        });
      }
      return loaded.settings;
    } on BridgeError catch (error) {
      Future.microtask(() {
        if (!ref.mounted) return;
        ref
            .read(appNoticesProvider.notifier)
            .postError(
              tr(
                'The settings could not be read, so the defaults are in use. '
                '{message}',
                {'message': error.message},
              ),
            );
      });
      return core.defaultSettings();
    }
  }

  /// Applies [change] to the settings, shows the result at once and writes the file.
  void change(SettingsView Function(SettingsView settings) change) {
    final current = state.value;
    if (current == null) return;
    final next = change(current);
    if (next == current) return;
    state = AsyncData(next);
    _save(next);
  }

  void _save(SettingsView settings) {
    final core = ref.read(resumeCoreProvider);
    final path = ref.read(appConfigProvider).settingsPath;
    // One write at a time and in order, so the file always ends as the last change left it.
    _saving = _saving.then((_) async {
      try {
        await core.saveSettings(path, settings);
      } on BridgeError catch (error) {
        if (ref.mounted) {
          ref
              .read(appNoticesProvider.notifier)
              .postError(
                tr('The settings could not be saved. {message}', {
                  'message': error.message,
                }),
              );
        }
      }
    });
  }

  /// Completes when every write started so far has finished.
  Future<void> get saved => _saving;
}
