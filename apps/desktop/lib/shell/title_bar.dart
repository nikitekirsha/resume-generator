import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_flows.dart';
import 'package:resume_generator/features/history/view/version_history_dialog.dart';
import 'package:resume_generator/features/languages/view/language_chip.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/tour/model/interface_tour_step.dart';
import 'package:resume_generator/features/tour/view/tour_target_marker.dart';
import 'package:rg_ui/rg_ui.dart';

import 'app_route.dart';
import 'commands/command_palette.dart';
import 'commands/export_pdf.dart';
import 'commands/shortcut_catalog.dart';
import 'window_chrome.dart';
import 'window_title_bar.dart';

/// The title bar of the editor window: outline toggle, back to the library, breadcrumb,
/// language, command bar, undo, redo, inspector toggle, settings and "Export PDF".
///
/// On macOS the system's traffic lights stay where the system puts them and the content starts
/// to their right. On Windows and Linux the window is frameless and the bar ends in caption
/// buttons. The bar moves the window when dragged and zooms it on a double click, except over
/// the controls.
class TitleBar extends ConsumerStatefulWidget {
  /// Creates the title bar for [chrome]; [draggable] lets the window be moved by it.
  const TitleBar({
    this.chrome = WindowChrome.macos,
    this.draggable = true,
    super.key,
  });

  /// Height of the title bar.
  static const double height = WindowTitleBar.height;

  /// Where the content starts on macOS, to the right of the traffic lights.
  static const double trafficLightsInset = WindowTitleBar.trafficLightsInset;

  /// Width of the command bar.
  static const double commandBarWidth = 320;

  /// Which platform draws the bar.
  final WindowChrome chrome;

  /// Whether dragging the bar moves the window.
  final bool draggable;

  @override
  ConsumerState<TitleBar> createState() => _TitleBarState();
}

class _TitleBarState extends ConsumerState<TitleBar> {
  final RgPopoverController _moreMenu = RgPopoverController();
  bool _exporting = false;

  @override
  void dispose() {
    _moreMenu.dispose();
    super.dispose();
  }

  Future<void> _export() async {
    setState(() => _exporting = true);
    await exportPdfWithToast(ref, context);
    if (mounted) setState(() => _exporting = false);
  }

  static String _undoText(String? label) => label == null || label.isEmpty
      ? tr('Undo')
      : tr('Undo {step}', {'step': _lowerFirst(label)});

  static String _redoText(String? label) => label == null || label.isEmpty
      ? tr('Redo')
      : tr('Redo {step}', {'step': _lowerFirst(label)});

  static String _lowerFirst(String text) =>
      '${text[0].toLowerCase()}${text.substring(1)}';

  @override
  Widget build(BuildContext context) {
    final editor = ref.watch(editorControllerProvider).value;
    final ui = ref.watch(editorUiProvider);
    final uiController = ref.read(editorUiProvider.notifier);
    final shortcuts = ref.watch(shortcutMapProvider);
    final controller = ref.read(editorControllerProvider.notifier);
    final content = Row(
      spacing: RgSpacing.x2,
      children: [
        RgTooltip(
          message: ui.outlineOpen
              ? tr('Hide the outline')
              : tr('Show the outline'),
          shortcut: shortcuts.combo('toggle-outline'),
          child: RgIconButton(
            icon: RgIcons.panelLeft,
            label: ui.outlineOpen
                ? tr('Hide the outline')
                : tr('Show the outline'),
            onPressed: uiController.toggleOutline,
          ),
        ),
        if (editor != null) ...[
          RgTooltip(
            message: tr('Back to the library'),
            shortcut: shortcuts.combo('go-to-library'),
            child: RgIconButton(
              icon: RgIcons.back,
              label: tr('Back to the library'),
              onPressed: () => ref.read(navigationProvider).showLibrary(),
            ),
          ),
          _Breadcrumb(
            editor: editor,
            shortcut: shortcuts.combo('go-to-library'),
            onBack: () => ref.read(navigationProvider).showLibrary(),
          ),
          TourTargetMarker(
            target: TourTarget.language,
            child: LanguageChip(editor: editor),
          ),
        ],
        const Spacer(),
        TourTargetMarker(
          target: TourTarget.search,
          child: SizedBox(
            width: TitleBar.commandBarWidth,
            child: RgTooltip(
              message: tr('Search commands, resumes and sections'),
              shortcut: shortcuts.combo('search'),
              child: RgSearchField.trigger(
                placeholder: tr('Search or run a command'),
                shortcut: shortcuts.combo('search'),
                onPressed: () => showCommandPalette(context, ref),
              ),
            ),
          ),
        ),
        const Spacer(),
        RgTooltip(
          message: _undoText(editor?.undoLabel),
          shortcut: shortcuts.combo('undo'),
          child: RgIconButton(
            icon: RgIcons.undo,
            label: _undoText(editor?.undoLabel),
            onPressed: editor?.undoLabel == null ? null : controller.undo,
          ),
        ),
        RgTooltip(
          message: _redoText(editor?.redoLabel),
          shortcut: shortcuts.combo('redo'),
          child: RgIconButton(
            icon: RgIcons.redo,
            label: _redoText(editor?.redoLabel),
            onPressed: editor?.redoLabel == null ? null : controller.redo,
          ),
        ),
        RgTooltip(
          message: ui.inspectorOpen
              ? tr('Hide the inspector')
              : tr('Show the inspector'),
          shortcut: shortcuts.combo('toggle-inspector'),
          child: RgIconButton(
            icon: RgIcons.panelRight,
            label: ui.inspectorOpen
                ? tr('Hide the inspector')
                : tr('Show the inspector'),
            selected: ui.inspectorOpen,
            onPressed: uiController.toggleInspector,
          ),
        ),
        RgTooltip(
          message: tr('Settings'),
          shortcut: shortcuts.combo('settings'),
          child: RgIconButton(
            icon: RgIcons.gear,
            label: tr('Settings'),
            onPressed: () => ref.read(settingsPanelProvider.notifier).show(),
          ),
        ),
        RgPopover(
          controller: _moreMenu,
          framed: false,
          gap: RgSelect.menuGap,
          builder: (context) => RgMenu(
            onClose: _moreMenu.hide,
            children: [
              RgMenuItem(
                label: tr('Version history...'),
                icon: RgIcons.history,
                onPressed: () {
                  _moreMenu.hide();
                  showVersionHistoryDialog(this.context);
                },
              ),
              RgMenuItem(
                label: tr('Fill a form...'),
                icon: RgIcons.clipboard,
                shortcut: shortcuts.combo('fill-form'),
                onPressed: () {
                  _moreMenu.hide();
                  FillFormFlows.open(this.context, ref);
                },
              ),
            ],
          ),
          child: RgTooltip(
            message: tr('More actions'),
            child: RgIconButton(
              icon: RgIcons.more,
              label: tr('More actions'),
              onPressed: editor == null ? null : _moreMenu.toggle,
            ),
          ),
        ),
        TourTargetMarker(
          target: TourTarget.export,
          child: RgButton(
            label: tr('Export PDF'),
            icon: RgIcons.download,
            kind: RgButtonKind.primary,
            onPressed: editor == null || _exporting ? null : _export,
          ),
        ),
      ],
    );
    return WindowTitleBar(
      chrome: widget.chrome,
      draggable: widget.draggable,
      content: content,
    );
  }
}

class _Breadcrumb extends StatelessWidget {
  const _Breadcrumb({
    required this.editor,
    required this.onBack,
    required this.shortcut,
  });

  final EditorState editor;

  /// The hint for the shortcut of "Go to library".
  final RgKeyCombo? shortcut;

  /// Goes back to the library.
  final VoidCallback onBack;

  @override
  Widget build(BuildContext context) {
    final version = editor.openVersion;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: Row(
        spacing: 6,
        children: [
          RgTooltip(
            message: tr('Back to the library'),
            shortcut: shortcut,
            child: RgPressable(
              onPressed: onBack,
              semanticLabel: tr('Back to the library from {name}', {
                'name': editor.resumeName,
              }),
              builder: (context, interaction) => Text(
                editor.resumeName,
                style: RgTextStyles.bodyStrong.copyWith(
                  color: RgColors.textPrimary,
                  decoration: interaction.hovered
                      ? TextDecoration.underline
                      : TextDecoration.none,
                  decorationColor: RgColors.textTertiary,
                ),
              ),
            ),
          ),
          if (version != null) ...[
            Text(
              '/',
              style: RgTextStyles.body.copyWith(color: RgColors.textDisabled),
            ),
            Text(
              version.name,
              style: RgTextStyles.body.copyWith(color: RgColors.textSecondary),
            ),
          ],
        ],
      ),
    );
  }
}
