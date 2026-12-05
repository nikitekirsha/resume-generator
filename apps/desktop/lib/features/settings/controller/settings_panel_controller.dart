import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:rg_ui/rg_ui.dart';

/// The panes of the settings panel, in sidebar order.
enum SettingsPane {
  /// Defaults for new resumes, editing aids, the application's version.
  general,

  /// The local agent server, how to connect an agent and what agents may do.
  agents,

  /// File name, structured data, links, the PDF folder, importing.
  importExport,

  /// The data folder, backups, version history.
  storage,

  /// Every command's shortcut.
  keyboard;

  /// The name in the sidebar and as the pane's title.
  String get label => switch (this) {
    general => tr('General'),
    agents => tr('Agents'),
    importExport => tr('Import & export'),
    storage => tr('Storage'),
    keyboard => tr('Keyboard'),
  };
}

/// Whether the settings panel is showing and which pane it has open.
@immutable
final class SettingsPanelState {
  /// The state with the panel [open] on [pane].
  const SettingsPanelState({required this.open, required this.pane});

  /// Whether the panel is shown above the window.
  final bool open;

  /// The pane that is selected.
  final SettingsPane pane;
}

/// The settings panel: opened by ⌘, the palette and the library's gear.
final settingsPanelProvider =
    NotifierProvider<SettingsPanelController, SettingsPanelState>(
      SettingsPanelController.new,
    );

/// Controller behind [settingsPanelProvider].
class SettingsPanelController extends Notifier<SettingsPanelState> {
  @override
  SettingsPanelState build() =>
      const SettingsPanelState(open: false, pane: SettingsPane.general);

  /// Shows the panel; on [pane] when given, else on the one it had.
  void show([SettingsPane? pane]) =>
      state = SettingsPanelState(open: true, pane: pane ?? state.pane);

  /// Hides the panel.
  void close() => state = SettingsPanelState(open: false, pane: state.pane);

  /// Opens [pane].
  void select(SettingsPane pane) =>
      state = SettingsPanelState(open: state.open, pane: pane);
}
