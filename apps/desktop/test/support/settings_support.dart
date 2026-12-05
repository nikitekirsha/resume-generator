import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_panel_controller.dart';
import 'package:resume_generator/features/settings/controller/settings_pickers.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';

import 'pump_app.dart';

/// Presses [key] with ⌘ and the given modifiers held, as a person would.
Future<void> pressCommand(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool shift = false,
  bool alt = false,
}) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
  if (shift) await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  if (alt) await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
  await tester.sendKeyEvent(key);
  if (alt) await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  if (shift) await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
  await tester.pump(const Duration(milliseconds: 100));
}

/// Lets a dialog or a menu finish its fade.
Future<void> afterTransition(WidgetTester tester) async {
  await tester.pump(const Duration(milliseconds: 400));
  await tester.pump(const Duration(milliseconds: 400));
}

/// Opens the settings panel on [pane] and waits for it.
Future<void> openSettingsPane(
  WidgetTester tester,
  ProviderContainer container,
  SettingsPane pane,
) async {
  container.read(settingsPanelProvider.notifier).show(pane);
  await settle(tester);
}

/// The settings as the app holds them now.
SettingsView settingsOf(ProviderContainer container) =>
    container.read(currentSettingsProvider);

/// Answers the settings' folder and backup panels without a system dialog.
final class FakeSettingsPicker implements SettingsPicker {
  /// The folder [chooseFolder] returns; `null` is a cancelled panel.
  String? folder;

  /// The backup [chooseBackup] returns; `null` is a cancelled panel.
  String? backup;

  /// The folders the panel was opened at.
  final List<String?> openedAt = [];

  @override
  Future<String?> chooseFolder({String? initialFolder}) async {
    openedAt.add(initialFolder);
    return folder;
  }

  @override
  Future<String?> chooseBackup() async => backup;
}

/// Changed copies of the settings for tests.
extension SettingsTestEdit on SettingsView {
  /// These settings with PDFs saved to [folder].
  SettingsView copyWithPdfFolder(String folder) => SettingsView(
    general: general,
    editing: editing,
    export_: ExportSettingsView(
      fileNameTemplate: export_.fileNameTemplate,
      embedStructuredData: export_.embedStructuredData,
      clickableLinks: export_.clickableLinks,
      pdfFolder: folder,
    ),
    import_: import_,
    storage: storage,
    agents: agents,
    lastUpdateCheckUnixMs: lastUpdateCheckUnixMs,
    keyboardOverrides: keyboardOverrides,
    onboardingCompleted: onboardingCompleted,
    interfaceTourShown: interfaceTourShown,
  );

  /// These settings with the shortcut [overrides].
  SettingsView copyWithOverrides(Map<String, String> overrides) => SettingsView(
    general: general,
    editing: editing,
    export_: export_,
    import_: import_,
    storage: storage,
    agents: agents,
    lastUpdateCheckUnixMs: lastUpdateCheckUnixMs,
    keyboardOverrides: overrides,
    onboardingCompleted: onboardingCompleted,
    interfaceTourShown: interfaceTourShown,
  );
}
