import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/language_names.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/editor/controller/editor_state.dart';
import 'package:resume_generator/features/editor/controller/editor_ui.dart';
import 'package:rg_ui/rg_ui.dart';
import 'package:window_manager/window_manager.dart';

import 'caption_buttons.dart';
import 'file_revealer.dart';
import 'window_chrome.dart';

/// The title bar of the editor window: outline toggle, breadcrumb, language, command bar, undo,
/// redo, inspector toggle and "Export PDF".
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

  /// Height from the design (`Title bar`).
  static const double height = 44;

  /// Where the content starts on macOS: the native traffic lights end before it (the design's
  /// 14 px padding, three lights, and the gaps after them).
  static const double trafficLightsInset = 88;

  /// Left padding where there are no traffic lights.
  static const double framelessInset = RgSpacing.x3;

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
  final RgPopoverController _languageMenu = RgPopoverController();
  bool _exporting = false;

  @override
  void dispose() {
    _languageMenu.dispose();
    super.dispose();
  }

  Future<void> _export() async {
    final toaster = RgToaster.maybeOf(context);
    final reveal = ref.read(fileRevealerProvider);
    setState(() => _exporting = true);
    final outcome = await ref
        .read(editorControllerProvider.notifier)
        .exportPdf();
    if (!mounted) return;
    setState(() => _exporting = false);
    switch (outcome) {
      case ExportDone(:final fileName, :final path):
        toaster?.show(
          RgToastData(
            message: 'Downloaded: $fileName',
            actionLabel: 'Show in Finder',
            onAction: () => reveal(path),
          ),
        );
      case ExportBlocked(:final message):
        toaster?.show(
          RgToastData(message: _sentence(message), kind: RgToastKind.error),
        );
    }
  }

  static String _sentence(String text) =>
      text.isEmpty ? text : '${text[0].toUpperCase()}${text.substring(1)}';

  static String _stepName(String? label) => label == null || label.isEmpty
      ? ''
      : ' ${label[0].toLowerCase()}${label.substring(1)}';

  @override
  Widget build(BuildContext context) {
    final editor = ref.watch(editorControllerProvider).value;
    final ui = ref.watch(editorUiProvider);
    final uiController = ref.read(editorUiProvider.notifier);
    final controller = ref.read(editorControllerProvider.notifier);
    final macos = widget.chrome == WindowChrome.macos;
    final content = Row(
      spacing: RgSpacing.x2,
      children: [
        RgTooltip(
          message: ui.outlineOpen ? 'Hide the outline' : 'Show the outline',
          shortcut: const RgKeyCombo('\\', command: true),
          child: RgIconButton(
            icon: RgIcons.panelLeft,
            label: ui.outlineOpen ? 'Hide the outline' : 'Show the outline',
            onPressed: uiController.toggleOutline,
          ),
        ),
        if (editor != null) ...[
          _Breadcrumb(editor: editor),
          _LanguageChip(editor: editor, menu: _languageMenu),
        ],
        const Spacer(),
        SizedBox(
          width: TitleBar.commandBarWidth,
          child: RgTooltip(
            message: 'Search or run a command',
            shortcut: const RgKeyCombo('K', command: true),
            child: RgSearchField.trigger(
              placeholder: 'Search or run a command',
              shortcut: const RgKeyCombo('K', command: true),
              onPressed: () {},
            ),
          ),
        ),
        const Spacer(),
        RgTooltip(
          message: 'Undo${_stepName(editor?.undoLabel)}',
          shortcut: const RgKeyCombo('z', command: true),
          child: RgIconButton(
            icon: RgIcons.undo,
            label: 'Undo${_stepName(editor?.undoLabel)}',
            onPressed: editor?.undoLabel == null ? null : controller.undo,
          ),
        ),
        RgTooltip(
          message: 'Redo${_stepName(editor?.redoLabel)}',
          shortcut: const RgKeyCombo('z', command: true, shift: true),
          child: RgIconButton(
            icon: RgIcons.redo,
            label: 'Redo${_stepName(editor?.redoLabel)}',
            onPressed: editor?.redoLabel == null ? null : controller.redo,
          ),
        ),
        RgTooltip(
          message: ui.inspectorOpen
              ? 'Hide the inspector'
              : 'Show the inspector',
          shortcut: const RgKeyCombo('\\', command: true, option: true),
          child: RgIconButton(
            icon: RgIcons.panelRight,
            label: ui.inspectorOpen
                ? 'Hide the inspector'
                : 'Show the inspector',
            selected: ui.inspectorOpen,
            onPressed: uiController.toggleInspector,
          ),
        ),
        RgButton(
          label: 'Export PDF',
          icon: RgIcons.download,
          kind: RgButtonKind.primary,
          onPressed: editor == null || _exporting ? null : _export,
        ),
      ],
    );
    return Container(
      height: TitleBar.height,
      decoration: const BoxDecoration(
        color: RgColors.bgWindow,
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Stack(
        children: [
          // Behind the controls, so only the space between them moves the window.
          Positioned.fill(
            child: widget.draggable
                // Not const: the package's constructor does not compile as one.
                // ignore: prefer_const_constructors
                ? DragToMoveArea(child: const SizedBox.expand())
                : const SizedBox.expand(),
          ),
          Positioned.fill(
            child: Padding(
              padding: EdgeInsets.only(
                left: macos
                    ? TitleBar.trafficLightsInset
                    : TitleBar.framelessInset,
                right: widget.chrome == WindowChrome.frameless
                    ? 0
                    : RgSpacing.x3,
              ),
              child: Row(
                children: [
                  Expanded(child: content),
                  if (widget.chrome == WindowChrome.frameless) ...[
                    const SizedBox(width: RgSpacing.x3),
                    const CaptionButtons(),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Breadcrumb extends StatelessWidget {
  const _Breadcrumb({required this.editor});

  final EditorState editor;

  @override
  Widget build(BuildContext context) {
    final version = editor.openVersion;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: Row(
        spacing: 6,
        children: [
          Text(
            editor.resumeName,
            style: RgTextStyles.bodyStrong.copyWith(
              color: RgColors.textPrimary,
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

class _LanguageChip extends ConsumerWidget {
  const _LanguageChip({required this.editor, required this.menu});

  final EditorState editor;
  final RgPopoverController menu;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final languages = editor.views.languages;
    return RgPopover(
      controller: menu,
      framed: false,
      gap: RgSelect.menuGap,
      builder: (context) => RgMenu(
        onClose: menu.hide,
        children: [
          for (final tag in languages.all)
            RgMenuItem(
              label: LanguageNames.of(tag),
              icon: tag == languages.current ? RgIcons.check : null,
              reserveIconSpace: true,
              autofocus: tag == languages.current,
              onPressed: () {
                menu.hide();
                ref.read(editorControllerProvider.notifier).selectLanguage(tag);
              },
            ),
        ],
      ),
      child: RgTooltip(
        message: 'Language: ${LanguageNames.of(languages.current)}',
        child: RgLanguageChip(
          code: LanguageNames.code(languages.current),
          onPressed: menu.toggle,
        ),
      ),
    );
  }
}
