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
      title: tr('Storage'),
      children: [
        RgSettingsBox(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: RgSpacing.x3,
            children: [
              Text(
                tr('Where your resumes are saved'),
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
                stats == null
                    ? tr(
                        'Plain JSON files plus photos, readable without this app.',
                      )
                    : tr(
                        '{numbers}. Plain JSON files plus photos, readable without this app.',
                        {'numbers': storageNumbersText(stats)},
                      ),
                style: RgTextStyles.small.copyWith(
                  color: RgColors.textTertiary,
                ),
              ),
            ],
          ),
        ),
        RgSettingsCard(
          title: tr('Backups'),
          trailing: last == null
              ? null
              : RgBadge(
                  label: tr('Last backup {when}', {
                    'when': lastBackupText(
                      now,
                      DateTime.fromMillisecondsSinceEpoch(last),
                    ),
                  }),
                  kind: RgBadgeKind.success,
                ),
          children: [
            RgSettingsRow(
              title: tr('Back up automatically'),
              hint: tr('A copy of everything, as a ZIP, in the folder below.'),
              trailing: RgSwitch(
                value: storage.backUpAutomatically,
                onChanged: (on) =>
                    changeStorage((s) => s.copyWith(backUpAutomatically: on)),
              ),
            ),
            RgSettingsRow(
              title: tr('How often'),
              trailing: SettingsSelect<BackupFrequencyView>(
                label: tr('How often'),
                value: storage.frequency,
                options: [
                  RgSelectOption(
                    value: BackupFrequencyView.daily,
                    label: tr('Every day'),
                  ),
                  RgSelectOption(
                    value: BackupFrequencyView.weekly,
                    label: tr('Every week'),
                  ),
                ],
                onChanged: (value) =>
                    changeStorage((s) => s.copyWith(frequency: value)),
              ),
            ),
            RgSettingsRow(
              title: tr('Keep'),
              trailing: SettingsSelect<int>(
                label: tr('Keep'),
                value: storage.keepLast,
                options: [
                  for (final count in keepChoices)
                    RgSelectOption(
                      value: count,
                      label: tr('Last {count} backups', {'count': count}),
                    ),
                ],
                onChanged: (value) =>
                    changeStorage((s) => s.copyWith(keepLast: value)),
              ),
            ),
            RgSettingsActionRow(
              children: [
                RgButton(
                  label: tr('Back up now'),
                  icon: RgIcons.download,
                  onPressed: () => _backUp(context, ref),
                ),
                RgButton(
                  label: tr('Restore from backup...'),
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
                      tr('Version history'),
                      style: RgTextStyles.bannerTitle.copyWith(
                        color: RgColors.textPrimary,
                      ),
                    ),
                    Text(
                      tr(
                        'Snapshots before exports, agent edits and restores. Kept for 90 days.',
                      ),
                      style: RgTextStyles.small.copyWith(
                        color: RgColors.textTertiary,
                      ),
                    ),
                  ],
                ),
              ),
              RgButton(
                label: tr('Clear history...'),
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
      title: tr('Move your resumes to "{path}"?', {
        'path': displayPath(target),
      }),
      message: tr(
        'Your resumes, photos and version history are copied to the new folder and '
        'checked. Then the old copies are removed and Resume Generator opens from the '
        'new folder. Settings and backups stay where they are. If that folder already '
        'holds a library, nothing is copied and you can open it instead.',
      ),
      confirmLabel: tr('Move'),
    );
    if (!confirmed || !context.mounted) return;
    final actions = ref.read(storageActionsProvider);
    try {
      final outcome = await actions.moveDataFolder(target);
      if (outcome.moved) {
        toaster?.show(
          RgToastData(
            message: trn(
              outcome.files,
              'Moved {count} file to {path}',
              'Moved {count} files to {path}',
              {'path': displayPath(target)},
            ),
          ),
        );
        return;
      }
      if (!context.mounted) return;
      final open = await showRgConfirmDialog(
        context,
        title: tr('Open the library in that folder?'),
        message: trn(
          outcome.resumesInTarget,
          '"{path}" already holds a library with {count} resume. '
              'Nothing was copied. Open that library instead? Your current resumes stay where '
              'they are.',
          '"{path}" already holds a library with {count} resumes. '
              'Nothing was copied. Open that library instead? Your current resumes stay where '
              'they are.',
          {'path': displayPath(target)},
        ),
        confirmLabel: tr('Open it'),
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
          message: tr('Backup saved'),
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
      title: tr('Clear the version history?'),
      message: tr(
        'Every saved state of every resume is deleted: the snapshots made before '
        'exports, agent edits and restores. Your resumes are not changed. This cannot '
        'be undone.',
      ),
      confirmLabel: tr('Clear history'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed) return;
    try {
      final deleted = await ref.read(storageActionsProvider).clearHistory();
      toaster?.show(
        RgToastData(
          message: trn(
            deleted,
            'Cleared {count} history snapshot',
            'Cleared {count} history snapshots',
          ),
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
            RgButton(label: tr('Reveal'), onPressed: onReveal),
            RgButton(label: tr('Change...'), onPressed: onChange),
          ],
        ),
      ),
    );
  }
}
