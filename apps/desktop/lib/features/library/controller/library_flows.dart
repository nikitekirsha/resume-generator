import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/import/controller/import_controller.dart';
import 'package:resume_generator/features/settings/controller/export_folder.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/shell/app_route.dart';
import 'package:resume_generator/shell/file_revealer.dart';
import 'package:resume_generator/shell/name_dialog.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:resume_generator/src/bridge/api/library.dart';
import 'package:rg_ui/rg_ui.dart';

import '../model/library_item.dart';
import 'library_controller.dart';

/// What the library does with a card: open, copy, export, archive, delete. The card's menu, its
/// keyboard shortcuts and the command palette share these steps.
abstract final class LibraryFlows {
  /// A new blank resume ("Untitled resume" with the settings' defaults), opened in the editor
  /// with the caret in the name.
  static Future<void> newResume(BuildContext context, WidgetRef ref) async {
    final toaster = RgToaster.maybeOf(context);
    try {
      final id = await ref
          .read(libraryControllerProvider.notifier)
          .createBlank();
      await ref.read(navigationProvider).openResume(id, focusName: true);
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  /// Opens [entry]: a resume in the editor, a pending import in its review. A file that cannot
  /// be opened says why.
  static Future<void> open(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    switch (kindOf(entry)) {
      case LibraryItemKind.resume:
        if (id != null) {
          await ref.read(navigationProvider).openResume(id);
        }
      case LibraryItemKind.pendingImport:
        if (id != null) {
          await ref.read(importFlowProvider.notifier).openPending(id);
        }
      case LibraryItemKind.damaged:
        RgToaster.maybeOf(context)?.show(
          RgToastData(
            message: tr(
              "This resume can't be opened. Its file is damaged, so the editor can't "
              'show it.',
            ),
            kind: RgToastKind.error,
          ),
        );
      case LibraryItemKind.damagedImport:
        RgToaster.maybeOf(context)?.show(
          RgToastData(
            message: tr(
              "This import can't be reviewed: {problem}. Discard it from its menu.",
              {'problem': entry.problem ?? tr('its files are damaged')},
            ),
            kind: RgToastKind.error,
          ),
        );
    }
  }

  /// Copies a resume as "<title> copy".
  static Future<void> duplicate(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (kindOf(entry) != LibraryItemKind.resume || id == null) return;
    await _guard(
      context,
      () => ref.read(libraryControllerProvider.notifier).duplicate(id),
    );
  }

  /// Asks for a new name for a resume and renames it.
  static Future<void> rename(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (kindOf(entry) != LibraryItemKind.resume || id == null) return;
    final name = await showNameDialog(
      context,
      title: tr('Rename resume'),
      label: tr('Resume name'),
      name: entry.name,
    );
    if (name == null || !context.mounted) return;
    await _guard(
      context,
      () => ref.read(libraryControllerProvider.notifier).rename(id, name),
    );
  }

  /// Archives a resume, or brings it back to "All resumes".
  static Future<void> toggleArchived(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (kindOf(entry) != LibraryItemKind.resume || id == null) return;
    await _guard(
      context,
      () => ref
          .read(libraryControllerProvider.notifier)
          .setArchived(id, archived: !entry.archived),
    );
  }

  /// Asks, then moves a resume to the trash, where it stays 30 days.
  static Future<void> moveToTrash(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (id == null || kindOf(entry) == LibraryItemKind.pendingImport) return;
    final versions = entry.versions.length;
    final confirmed = await showRgConfirmDialog(
      context,
      title: tr('Delete "{name}"?', {'name': entry.name}),
      message: versions == 0
          ? tr(
              'The resume is moved to the Trash and can be put back from the '
              'Trash for 30 days.',
            )
          : trn(
              versions,
              'The resume and its {count} version is moved to the Trash and can '
                  'be put back from the Trash for 30 days.',
              'The resume and its {count} versions are moved to the Trash and '
                  'can be put back from the Trash for 30 days.',
            ),
      confirmLabel: tr('Move to Trash'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed || !context.mounted) return;
    await _guard(
      context,
      () => ref.read(libraryControllerProvider.notifier).moveToTrash(id),
    );
  }

  /// Asks, then throws a pending import away.
  static Future<void> discardImport(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (id == null || !entry.pendingImport) return;
    final confirmed = await showRgConfirmDialog(
      context,
      title: tr('Discard "{name}"?', {'name': entry.name}),
      message: tr(
        'The import is thrown away. The original file is not touched.',
      ),
      confirmLabel: tr('Discard'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed || !context.mounted) return;
    await _guard(
      context,
      () => ref.read(libraryControllerProvider.notifier).discardImport(id),
    );
  }

  /// Writes the PDF of a resume into the exports folder and says where it went.
  static Future<void> exportPdf(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (kindOf(entry) != LibraryItemKind.resume || id == null) return;
    final toaster = RgToaster.maybeOf(context);
    final reveal = ref.read(fileRevealerProvider);
    try {
      final library = await ref.read(libraryProvider.future);
      final file = await library.exportPdf(id, ref.read(pdfFolderProvider));
      toaster?.show(
        RgToastData(
          message: tr('Downloaded: {file}', {'file': file.fileName}),
          actionLabel: revealLabel,
          onAction: () => reveal(file.path),
        ),
      );
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  /// Writes a JSON copy of a resume into the exports folder and says where it went.
  static Future<void> exportJson(
    BuildContext context,
    WidgetRef ref,
    LibraryEntry entry,
  ) async {
    final id = entry.id;
    if (kindOf(entry) != LibraryItemKind.resume || id == null) return;
    final toaster = RgToaster.maybeOf(context);
    final reveal = ref.read(fileRevealerProvider);
    try {
      final library = await ref.read(libraryProvider.future);
      final file = await library.exportJson(id, _exportsFolder(ref));
      toaster?.show(
        RgToastData(
          message: tr('Downloaded: {file}', {'file': file.fileName}),
          actionLabel: revealLabel,
          onAction: () => reveal(file.path),
        ),
      );
    } on BridgeError catch (error) {
      toaster?.show(_failure(error));
    }
  }

  /// Shows the file of a resume in the file manager.
  static Future<void> reveal(WidgetRef ref, LibraryEntry entry) async {
    if (entry.file.isEmpty) return;
    final folder = ref.read(activeDataFolderProvider);
    await ref.read(fileRevealerProvider)(p.join(folder, entry.file));
  }

  static String _exportsFolder(WidgetRef ref) =>
      p.join(ref.read(activeDataFolderProvider), exportsFolderName);

  static Future<void> _guard(
    BuildContext context,
    Future<void> Function() action,
  ) async {
    final toaster = RgToaster.maybeOf(context);
    try {
      await action();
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
