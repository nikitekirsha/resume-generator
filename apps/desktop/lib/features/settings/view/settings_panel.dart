import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:rg_ui/rg_ui.dart';

import 'agents_pane.dart';
import 'general_pane.dart';
import 'import_export_pane.dart';
import 'keyboard_pane.dart';
import 'storage_pane.dart';

/// The settings as the design draws them in their own window, shown as a panel inside the main
/// window: a title bar with a close button, a sidebar of panes and the open pane.
class SettingsPanel extends ConsumerWidget {
  /// Creates the panel.
  const SettingsPanel({super.key});

  /// Width of the window in the design.
  static const double width = 1000;

  /// Height of the window in the design (title bar and body).
  static const double height = 760;

  /// Height of the title bar.
  static const double titleBarHeight = 40;

  /// Width of the sidebar.
  static const double sidebarWidth = 200;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final pane = ref.watch(settingsPanelProvider.select((state) => state.pane));
    final controller = ref.read(settingsPanelProvider.notifier);
    return Semantics(
      container: true,
      scopesRoute: true,
      namesRoute: true,
      explicitChildNodes: true,
      label: 'Settings',
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: RgColors.bgWindow,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.dialog,
          boxShadow: RgShadows.dialog,
        ),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(RgRadii.dialogValue - 1),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _TitleBar(onClose: controller.close),
              Expanded(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    _Sidebar(selected: pane, onSelect: controller.select),
                    Expanded(child: _paneOf(pane)),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _paneOf(SettingsPane pane) => switch (pane) {
    SettingsPane.general => const GeneralPane(),
    SettingsPane.agents => const AgentsPane(),
    SettingsPane.importExport => const ImportExportPane(),
    SettingsPane.storage => const StoragePane(),
    SettingsPane.keyboard => const KeyboardPane(),
  };
}

class _TitleBar extends StatelessWidget {
  const _TitleBar({required this.onClose});

  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    return Container(
      height: SettingsPanel.titleBarHeight,
      padding: const EdgeInsets.symmetric(horizontal: RgSpacing.x3),
      decoration: const BoxDecoration(
        border: Border(bottom: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Row(
        children: [
          const SizedBox(width: RgSpacing.control),
          Expanded(
            child: Text(
              'Settings',
              textAlign: TextAlign.center,
              style: RgTextStyles.bodyStrong.copyWith(
                color: RgColors.textSecondary,
              ),
            ),
          ),
          RgIconButton(
            icon: RgIcons.close,
            label: 'Close settings',
            onPressed: onClose,
          ),
        ],
      ),
    );
  }
}

class _Sidebar extends StatelessWidget {
  const _Sidebar({required this.selected, required this.onSelect});

  final SettingsPane selected;
  final ValueChanged<SettingsPane> onSelect;

  static const Map<SettingsPane, RgIcons> _icons = {
    SettingsPane.general: RgIcons.gear,
    SettingsPane.agents: RgIcons.terminal,
    SettingsPane.importExport: RgIcons.upload,
    SettingsPane.storage: RgIcons.folder,
    SettingsPane.keyboard: RgIcons.command,
  };

  @override
  Widget build(BuildContext context) {
    return Container(
      width: SettingsPanel.sidebarWidth,
      padding: const EdgeInsets.symmetric(
        horizontal: RgSpacing.x2,
        vertical: RgSpacing.x3,
      ),
      decoration: const BoxDecoration(
        color: RgColors.bgSidebar,
        border: Border(right: BorderSide(color: RgColors.borderSubtle)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 2,
        children: [
          for (final pane in SettingsPane.values)
            RgOutlineRow(
              icon: _icons[pane]!,
              label: pane.label,
              selected: pane == selected,
              onPressed: () => onSelect(pane),
              onToggleVisibility: null,
            ),
        ],
      ),
    );
  }
}
