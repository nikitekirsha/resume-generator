import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/inspector/view/screening_score.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import 'commands/shortcut_catalog.dart';

/// The status bar under the editor: save status, pages and words, zoom and screening score.
class StatusBar extends ConsumerWidget {
  /// Creates the status bar.
  const StatusBar({super.key});

  /// Height of the status bar.
  static const double height = 26;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(
      editorControllerProvider.select((editor) => editor.value?.status),
    );
    return Container(
      height: height,
      padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x3),
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(top: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: status == null
          ? null
          : Row(
              spacing: _gap,
              children: [
                _SaveStatus(status: status.save),
                Text(
                  _pagesAndWords(status),
                  style: RgTextStyles.meta.copyWith(
                    color: RgColors.textTertiary,
                  ),
                ),
                const Spacer(),
                const _ZoomControls(),
                RgBadge(
                  label: tr('Screening {score}', {
                    'score': status.screeningScore,
                  }),
                  kind: ScreeningScore.badge(status.screeningScore),
                ),
              ],
            ),
    );
  }

  static const double _gap = 14;

  static String _pagesAndWords(StatusBarView status) {
    final pages = trn(status.pages, '{count} page', '{count} pages');
    final words = trn(status.words, '{count} word', '{count} words');
    return '$pages · $words';
  }
}

class _SaveStatus extends StatelessWidget {
  const _SaveStatus({required this.status});

  final SaveStatusView status;

  static const double _dotSize = 6;
  static const double _dotGap = 6;

  @override
  Widget build(BuildContext context) {
    // Dot color and text color as the states board draws them.
    final (label, dot, text) = switch (status.state) {
      SaveState.saved => (
        tr('Saved on this Mac'),
        RgColors.statusSuccess,
        RgColors.textTertiary,
      ),
      SaveState.saving => (
        tr('Saving...'),
        RgColors.accentDefault,
        RgColors.textTertiary,
      ),
      SaveState.unsaved => (
        tr('Unsaved changes'),
        RgColors.statusWarning,
        RgColors.textSecondary,
      ),
      SaveState.couldNotSave => (
        tr('Could not save'),
        RgColors.statusDanger,
        RgColors.statusDanger,
      ),
      SaveState.changedElsewhere => (
        tr('Changed in another window'),
        RgColors.statusWarning,
        RgColors.statusWarning,
      ),
    };
    return Semantics(
      liveRegion: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: _dotGap,
        children: [
          DecoratedBox(
            decoration: BoxDecoration(color: dot, shape: BoxShape.circle),
            child: const SizedBox.square(dimension: _dotSize),
          ),
          Text(label, style: RgTextStyles.meta.copyWith(color: text)),
        ],
      ),
    );
  }
}

class _ZoomControls extends ConsumerWidget {
  const _ZoomControls();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ui = ref.watch(editorUiProvider);
    final controller = ref.read(editorUiProvider.notifier);
    final shortcuts = ref.watch(shortcutMapProvider);
    final percent = (ui.effectiveZoom * 100).round();
    Widget action(
      String label,
      String tooltip,
      VoidCallback onPressed, {
      RgKeyCombo? shortcut,
      bool active = false,
    }) => RgTooltip(
      message: tooltip,
      shortcut: shortcut,
      child: RgPressable(
        onPressed: onPressed,
        semanticLabel: tooltip,
        mouseCursor: SystemMouseCursors.click,
        builder: (context, interaction) => Padding(
          padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x1),
          child: Text(
            label,
            style: RgTextStyles.meta.copyWith(
              color: active || interaction.hovered
                  ? RgColors.textPrimary
                  : RgColors.textSecondary,
            ),
          ),
        ),
      ),
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        action(
          '−',
          tr('Zoom out'),
          controller.zoomOut,
          shortcut: shortcuts.combo('zoom-out'),
        ),
        SizedBox(
          width: 44,
          child: Text(
            '$percent%',
            textAlign: TextAlign.center,
            style: RgTextStyles.meta.copyWith(color: RgColors.textSecondary),
          ),
        ),
        action(
          '+',
          tr('Zoom in'),
          controller.zoomIn,
          shortcut: shortcuts.combo('zoom-in'),
        ),
        action(
          tr('Fit'),
          tr('Fit the page width'),
          controller.fit,
          shortcut: shortcuts.combo('zoom-fit'),
          active: ui.fitWidth,
        ),
      ],
    );
  }
}
