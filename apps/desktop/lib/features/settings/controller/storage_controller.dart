import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/app_config.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/shell/app_notices.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/storage.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_controller.dart';

/// How often the application checks whether an automatic backup is due while it runs.
const Duration backupCheckInterval = Duration(hours: 1);

/// The numbers of the Storage pane. Invalidate it after anything that changes them.
final storageStatsProvider = FutureProvider.autoDispose<StorageStatsView>((
  ref,
) async {
  final library = await ref.watch(libraryProvider.future);
  return library.storageStats();
});

/// What the Storage pane does to the data: backups, restoring, clearing the history, moving the
/// data folder. Failures are thrown as [BridgeError] for the caller to show.
final storageActionsProvider = Provider<StorageActions>(StorageActions.new);

/// The steps behind [storageActionsProvider].
class StorageActions {
  /// Storage actions for the container of [_ref].
  StorageActions(this._ref);

  final Ref _ref;

  /// The folder backups go to: the one the settings name, else the default next to the data
  /// folder.
  String get backupFolder =>
      _ref.read(currentSettingsProvider).storage.backupFolder ??
      _ref.read(appConfigProvider).defaultBackupFolder;

  /// Writes a backup now and records the time as the last backup.
  Future<BackupView> backUpNow() async {
    final library = await _ref.read(libraryProvider.future);
    final report = await library.backUpNow(backupFolder);
    _ref
        .read(settingsProvider.notifier)
        .change(
          (settings) => settings.copyWith(
            storage: settings.storage.copyWith(
              lastBackupUnixMs: report.takenUnixMs,
            ),
          ),
        );
    return report;
  }

  /// Restores the backup at [zip] and refreshes the numbers.
  Future<RestoreView> restore(String zip) async {
    final library = await _ref.read(libraryProvider.future);
    final report = await library.restoreFromBackup(zip);
    _ref.invalidate(storageStatsProvider);
    return report;
  }

  /// Deletes the history of every resume; returns how many snapshots were deleted.
  Future<int> clearHistory() async {
    final library = await _ref.read(libraryProvider.future);
    final deleted = await library.clearHistory();
    _ref.invalidate(storageStatsProvider);
    return deleted;
  }

  /// Moves the data folder to [folder]. The library is shown first, because an open resume
  /// would be saved into the old place. After a move the library reopens from the new folder;
  /// when [folder] already holds a library nothing is moved and the outcome says how many
  /// resumes it has (see [useDataFolder]).
  Future<MoveOutcomeView> moveDataFolder(String folder) async {
    await _ref.read(navigationProvider).showLibrary();
    final library = await _ref.read(libraryProvider.future);
    final outcome = await library.moveDataFolder(folder);
    if (outcome.moved) useDataFolder(folder);
    return outcome;
  }

  /// Makes [folder] the data folder; the library reopens from it.
  void useDataFolder(String folder) {
    final platform = _ref.read(appConfigProvider).dataFolder;
    _ref
        .read(settingsProvider.notifier)
        .change(
          (settings) => settings.copyWith(
            storage: folder == platform
                ? settings.storage.copyWith(clearDataFolder: true)
                : settings.storage.copyWith(dataFolder: folder),
          ),
        );
    _ref.invalidate(storageStatsProvider);
  }
}

/// Makes the automatic backups: once the settings are loaded, whenever the switch is turned on
/// and then every [backupCheckInterval] while the application runs, when the core says one is
/// due. A failure is an error toast, never a crash.
class BackupScheduleHost extends ConsumerStatefulWidget {
  /// Wraps [child].
  const BackupScheduleHost({required this.child, super.key});

  /// The window content.
  final Widget child;

  @override
  ConsumerState<BackupScheduleHost> createState() => _BackupScheduleHostState();
}

class _BackupScheduleHostState extends ConsumerState<BackupScheduleHost> {
  Timer? _timer;
  bool _checking = false;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(backupCheckInterval, (_) => _check());
    Future.microtask(_check);
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<void> _check() async {
    if (_checking || !mounted) return;
    final settings = ref.read(settingsProvider).value;
    if (settings == null || !settings.storage.backUpAutomatically) return;
    final now = ref.read(appClockProvider)().millisecondsSinceEpoch;
    if (!ref.read(resumeCoreProvider).isBackupDue(settings, now)) return;
    _checking = true;
    try {
      await ref.read(storageActionsProvider).backUpNow();
    } on BridgeError catch (error) {
      if (mounted) {
        ref
            .read(appNoticesProvider.notifier)
            .postError(
              tr('The automatic backup failed. {message}', {
                'message': error.message,
              }),
            );
      }
    } finally {
      _checking = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(settingsProvider, (previous, next) {
      final was = previous?.value?.storage.backUpAutomatically ?? false;
      final is_ = next.value?.storage.backUpAutomatically ?? false;
      if (is_ && !was) _check();
    });
    return widget.child;
  }
}
