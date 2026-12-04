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

  /// Height from the design (`Status bar`).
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
                  label: 'Screening ${status.screeningScore}',
                  kind: ScreeningScore.badge(status.screeningScore),
                ),
              ],
            ),
    );
  }

  static const double _gap = 14;

  static String _pagesAndWords(StatusBarView status) {
    final pages = status.pages == 1 ? 'page' : 'pages';
    final words = status.words == 1 ? 'word' : 'words';
    return '${status.pages} $pages · ${status.words} $words';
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
        'Saved on this Mac',
        RgColors.statusSuccess,
        RgColors.textTertiary,
      ),
      SaveState.saving => (
        'Saving…',
        RgColors.accentDefault,
        RgColors.textTertiary,
      ),
      SaveState.unsaved => (
        'Unsaved changes',
        RgColors.statusWarning,
        RgColors.textSecondary,
      ),
      SaveState.couldNotSave => (
        'Could not save',
        RgColors.statusDanger,
        RgColors.statusDanger,
      ),
      SaveState.changedElsewhere => (
        'Changed in another window',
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
          'Zoom out',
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
          'Zoom in',
          controller.zoomIn,
          shortcut: shortcuts.combo('zoom-in'),
        ),
        action(
          'Fit',
          'Fit the page width',
          controller.fit,
          shortcut: shortcuts.combo('zoom-fit'),
          active: ui.fitWidth,
        ),
      ],
    );
  }
}
