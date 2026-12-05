import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_clock.dart';
import 'package:resume_generator/app/display_path.dart';
import 'package:resume_generator/features/library/controller/library_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_pickers.dart';
import 'package:resume_generator/features/settings/controller/storage_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/settings/model/storage_text.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_pane_scaffold.dart';
import 'settings_select.dart';

/// The numbers of backups the user can keep.
const List<int> keepChoices = [10, 30, 100];

/// The Storage pane: the data folder, backups and the version history.
class StoragePane extends ConsumerWidget {
  /// Creates the pane.
  const StoragePane({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(currentSettingsProvider);
    final storage = settings.storage;
    final controller = ref.read(settingsProvider.notifier);
    final stats = ref.watch(storageStatsProvider).value;
    final folder = ref.watch(activeDataFolderProvider);
    final now = ref.read(appClockProvider)();
    final last = storage.lastBackupUnixMs;

    void changeStorage(
      StorageSettingsView Function(StorageSettingsView) edit,
    ) => controller.change((all) => all.copyWith(storage: edit(all.storage)));

    return SettingsPaneScaffold(
      title: 'Storage',
      children: [
        RgSettingsBox(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: RgSpacing.x3,
            children: [
              Text(
                'Where your resumes are saved',
                style: RgTextStyles.bannerTitle.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
              _PathBox(
                path: displayPath(folder),
                onReveal: () => ref.read(fileRevealerProvider)(folder),
                onChange: () => _changeFolder(context, ref),
              ),
              Text(
                '${stats == null ? '' : '${storageNumbersText(stats)}. '}'
                'Plain JSON files plus photos, readable without this app.',
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
            ],
          ),
        ),
        RgSettingsCard(
          title: 'Backups',
          trailing: last == null
              ? null
              : RgBadge(
                  label:
                      'Last backup ${lastBackupText(now, DateTime.fromMillisecondsSinceEpoch(last))}',
                  kind: RgBadgeKind.success,
                ),
          children: [
            RgSettingsRow(
              title: 'Back up automatically',
              hint: 'A copy of everything, as a ZIP, in the folder below.',
              trailing: RgSwitch(
                value: storage.backUpAutomatically,
                onChanged: (on) =>
                    changeStorage((s) => s.copyWith(backUpAutomatically: on)),
              ),
            ),
            RgSettingsRow(
              title: 'How often',
              trailing: SettingsSelect<BackupFrequencyView>(
                label: 'How often',
                value: storage.frequency,
                options: const [
                  RgSelectOption(
                    value: BackupFrequencyView.daily,
                    label: 'Every day',
                  ),
                  RgSelectOption(
                    value: BackupFrequencyView.weekly,
                    label: 'Every week',
                  ),
                ],
                onChanged: (value) =>
                    changeStorage((s) => s.copyWith(frequency: value)),
              ),
            ),
            RgSettingsRow(
              title: 'Keep',
              trailing: SettingsSelect<int>(
                label: 'Keep',
                value: storage.keepLast,
                options: [
                  for (final count in keepChoices)
                    RgSelectOption(value: count, label: 'Last $count backups'),
                ],
                onChanged: (value) =>
                    changeStorage((s) => s.copyWith(keepLast: value)),
              ),
            ),
            RgSettingsActionRow(
              children: [
                RgButton(
                  label: 'Back up now',
                  icon: RgIcons.download,
                  onPressed: () => _backUp(context, ref),
                ),
                RgButton(
                  label: 'Restore from backup...',
                  icon: RgIcons.history,
                  onPressed: () => _restore(context, ref),
                ),
              ],
            ),
          ],
        ),
        RgSettingsBox(
          padding: const EdgeInsets.symmetric(
            horizontal: RgSpacing.x4,
            vertical: RgSpacing.x3,
          ),
          child: Row(
            spacing: RgSpacing.x4,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    Text(
                      'Version history',
                      style: RgTextStyles.bannerTitle.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      'Snapshots before exports, agent edits and restores. Kept for 90 days.',
                      style: RgTextStyles.small.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
              ),
              RgButton(
                label: 'Clear history...',
                kind: RgButtonKind.danger,
                onPressed: () => _clearHistory(context, ref),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Future<void> _changeFolder(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final current = ref.read(activeDataFolderProvider);
    final target = await ref
        .read(settingsPickerProvider)
        .chooseFolder(initialFolder: current);
    if (target == null || target == current || !context.mounted) return;
    final confirmed = await showRgConfirmDialog(
      context,
      title: 'Move your resumes to "${displayPath(target)}"?',
      message:
          'Your resumes, photos and version history are copied to the new folder and '
          'checked. Then the old copies are removed and Resume Generator opens from the '
          'new folder. Settings and backups stay where they are. If that folder already '
          'holds a library, nothing is copied and you can open it instead.',
      confirmLabel: 'Move',
    );
    if (!confirmed || !context.mounted) return;
    final actions = ref.read(storageActionsProvider);
    try {
      final outcome = await actions.moveDataFolder(target);
      if (outcome.moved) {
        toaster?.show(
          RgToastData(
            message:
                'Moved ${outcome.files} ${outcome.files == 1 ? 'file' : 'files'} to '
                '${displayPath(target)}',
          ),
        );
        return;
      }
      if (!context.mounted) return;
      final open = await showRgConfirmDialog(
        context,
        title: 'Open the library in that folder?',
        message:
            '"${displayPath(target)}" already holds a library with '
            '${outcome.resumesInTarget} ${outcome.resumesInTarget == 1 ? 'resume' : 'resumes'}. '
            'Nothing was copied. Open that library instead? Your current resumes stay where '
            'they are.',
        confirmLabel: 'Open it',
      );
      if (open) actions.useDataFolder(target);
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  Future<void> _backUp(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final reveal = ref.read(fileRevealerProvider);
    try {
      final report = await ref.read(storageActionsProvider).backUpNow();
      toaster?.show(
        RgToastData(
          message: 'Backup saved',
          actionLabel: revealLabel,
          onAction: () => reveal(report.path),
        ),
      );
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  Future<void> _restore(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final zip = await ref.read(settingsPickerProvider).chooseBackup();
    if (zip == null) return;
    try {
      final report = await ref.read(storageActionsProvider).restore(zip);
      await ref.read(libraryControllerProvider.notifier).reload();
      toaster?.show(RgToastData(message: restoreSummaryText(report)));
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  Future<void> _clearHistory(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    final confirmed = await showRgConfirmDialog(
      context,
      title: 'Clear the version history?',
      message:
          'Every saved state of every resume is deleted: the snapshots made before '
          'exports, agent edits and restores. Your resumes are not changed. This cannot '
          'be undone.',
      confirmLabel: 'Clear history',
      kind: RgConfirmKind.danger,
    );
    if (!confirmed) return;
    try {
      final deleted = await ref.read(storageActionsProvider).clearHistory();
      toaster?.show(
        RgToastData(
          message:
              'Cleared $deleted history ${deleted == 1 ? 'snapshot' : 'snapshots'}',
        ),
      );
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  static RgToastData _failure(BridgeError error) => RgToastData(
    message: error.message.isEmpty
        ? error.message
        : '${error.message[0].toUpperCase()}${error.message.substring(1)}',
    kind: RgToastKind.error,
  );
}

class _PathBox extends StatelessWidget {
  const _PathBox({
    required this.path,
    required this.onReveal,
    required this.onChange,
  });

  final String path;
  final VoidCallback onReveal;
  final VoidCallback onChange;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: RgColors.bgCanvas,
        border: Border.all(color: RgColors.borderSubtle),
        borderRadius: RgRadii.control,
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: RgSpacing.x3,
          vertical: RgSpacing.x2,
        ),
        child: Row(
          spacing: 10,
          children: [
            const RgIcon(RgIcons.folder, tone: RgIconTone.secondary),
            Expanded(
              child: Text(
                path,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.code.copyWith(color: RgColors.textPrimary),
              ),
            ),
            RgButton(label: 'Reveal', onPressed: onReveal),
            RgButton(label: 'Change...', onPressed: onChange),
          ],
        ),
      ),
    );
  }
}
