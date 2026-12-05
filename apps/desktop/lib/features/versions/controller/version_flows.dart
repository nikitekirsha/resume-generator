import 'package:flutter/widgets.dart';
import 'package:resume_generator/features/inspector/controller/fit_to_job.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/versions/view/last_version_dialog.dart';
import 'package:resume_generator/features/versions/view/new_version_dialog.dart';
import 'package:resume_generator/shell/name_dialog.dart';
import 'package:resume_generator/src/bridge/api/error.dart';
import 'package:rg_ui/rg_ui.dart';

import 'version_actions.dart';

/// The steps of creating, renaming, copying and deleting a version: the dialog, the call to the
/// core and what the window does after it. The version row's menu, the outline and the shortcuts
/// share them.
abstract final class VersionFlows {
  /// Asks how the new version starts, creates it and shows the Content tab to choose what it
  /// includes.
  static Future<void> create(BuildContext context, WidgetRef ref) async {
    final editor = ref.read(editorControllerProvider).value;
    final open = editor?.openVersion;
    if (open == null) return;
    final toaster = RgToaster.maybeOf(context);
    final request = await showNewVersionDialog(
      context,
      openVersionId: open.id,
      openVersionName: open.name,
    );
    if (request == null || !context.mounted) return;
    await _run(toaster, () async {
      await ref.read(editorControllerProvider.notifier).createVersion(request);
      ref.read(editorUiProvider.notifier).showTab(InspectorTab.content);
    });
  }

  /// Asks for a new name for the version and renames it.
  static Future<void> rename(
    BuildContext context,
    WidgetRef ref, {
    required String versionId,
    required String name,
  }) async {
    final toaster = RgToaster.maybeOf(context);
    final renamed = await showNameDialog(
      context,
      title: tr('Version settings'),
      label: tr('Version name'),
      name: name,
    );
    if (renamed == null || !context.mounted) return;
    await _run(
      toaster,
      () => ref
          .read(editorControllerProvider.notifier)
          .renameVersion(versionId, renamed),
    );
  }

  /// Copies the version and opens the copy.
  static Future<void> duplicate(
    BuildContext context,
    WidgetRef ref, {
    required String versionId,
  }) => _run(
    RgToaster.maybeOf(context),
    () =>
        ref.read(editorControllerProvider.notifier).duplicateVersion(versionId),
  );

  /// Opens the version and its keyword match in the Content tab, where "Fit to the job"
  /// shows what it would untick before it does.
  static Future<void> fitToJob(
    WidgetRef ref, {
    required String versionId,
  }) async {
    final controller = ref.read(editorControllerProvider.notifier);
    final open = ref.read(editorControllerProvider).value?.openVersion;
    if (open?.id != versionId) await controller.selectVersion(versionId);
    showKeywordMatch(ref);
  }

  /// Opens the version [offset] places after the open one (before it for a negative [offset]),
  /// wrapping around.
  static Future<void> openNeighbour(WidgetRef ref, int offset) async {
    final versions =
        ref.read(editorControllerProvider).value?.outline.versions ?? const [];
    final open = versions.indexWhere((version) => version.open);
    if (open < 0 || versions.length < 2) return;
    final next = versions[(open + offset) % versions.length];
    await ref.read(editorControllerProvider.notifier).selectVersion(next.id);
  }

  /// Asks, then deletes the version. The last one cannot go: the dialog says why.
  static Future<void> delete(
    BuildContext context,
    WidgetRef ref, {
    required String versionId,
    required String name,
  }) async {
    final editor = ref.read(editorControllerProvider).value;
    final toaster = RgToaster.maybeOf(context);
    if (editor == null) return;
    if (editor.outline.versions.length < 2) {
      await showLastVersionDialog(context);
      return;
    }
    final confirmed = await showRgConfirmDialog(
      context,
      title: tr('Delete "{name}"?', {'name': name}),
      message: tr(
        'The version goes away; the texts and the other versions stay. You can undo this with ⌘Z.',
      ),
      confirmLabel: tr('Delete'),
      kind: RgConfirmKind.danger,
    );
    if (!confirmed || !context.mounted) return;
    await _run(
      toaster,
      () =>
          ref.read(editorControllerProvider.notifier).removeVersion(versionId),
    );
  }

  static Future<void> _run(
    RgToaster? toaster,
    Future<void> Function() action,
  ) async {
    try {
      await action();
    } on BridgeError catch (error) {
      toaster?.show(
        RgToastData(message: _sentence(error.message), kind: RgToastKind.error),
      );
    }
  }

  static String _sentence(String text) =>
      text.isEmpty ? text : '${text[0].toUpperCase()}${text.substring(1)}';
}
