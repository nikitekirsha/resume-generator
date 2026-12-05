import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';

/// Changed copies of the settings the bridge mirrors. A nullable setting is cleared with its
/// `clear...` flag, because passing `null` means "keep".
extension SettingsEdit on SettingsView {
  /// This settings with the given parts replaced; [clearInterfaceLanguage] follows the system's
  /// language again.
  SettingsView copyWith({
    GeneralSettingsView? general,
    EditingSettingsView? editing,
    ExportSettingsView? export,
    ImportSettingsView? import,
    StorageSettingsView? storage,
    AgentSettingsView? agents,
    int? lastUpdateCheckUnixMs,
    Map<String, String>? keyboardOverrides,
    bool? onboardingCompleted,
    bool? interfaceTourShown,
    String? interfaceLanguage,
    bool clearInterfaceLanguage = false,
  }) => SettingsView(
    general: general ?? this.general,
    editing: editing ?? this.editing,
    export_: export ?? export_,
    import_: import ?? import_,
    storage: storage ?? this.storage,
    agents: agents ?? this.agents,
    lastUpdateCheckUnixMs: lastUpdateCheckUnixMs ?? this.lastUpdateCheckUnixMs,
    keyboardOverrides: keyboardOverrides ?? this.keyboardOverrides,
    onboardingCompleted: onboardingCompleted ?? this.onboardingCompleted,
    interfaceTourShown: interfaceTourShown ?? this.interfaceTourShown,
    interfaceLanguage: clearInterfaceLanguage
        ? null
        : interfaceLanguage ?? this.interfaceLanguage,
  );
}

/// Changed copies of [GeneralSettingsView].
extension GeneralSettingsEdit on GeneralSettingsView {
  /// These settings with the given values replaced; [clearPhoneRegion] chooses "from your
  /// system" again.
  GeneralSettingsView copyWith({
    PageSizeView? paperSize,
    String? themeId,
    DateStyleView? dateStyle,
    String? phoneRegion,
    bool clearPhoneRegion = false,
  }) => GeneralSettingsView(
    paperSize: paperSize ?? this.paperSize,
    themeId: themeId ?? this.themeId,
    dateStyle: dateStyle ?? this.dateStyle,
    phoneRegion: clearPhoneRegion ? null : phoneRegion ?? this.phoneRegion,
  );
}

/// Changed copies of [EditingSettingsView].
extension EditingSettingsEdit on EditingSettingsView {
  /// These settings with the given values replaced.
  EditingSettingsView copyWith({
    bool? suggestValues,
    bool? formatPhoneNumbers,
    bool? showBulletHints,
  }) => EditingSettingsView(
    suggestValues: suggestValues ?? this.suggestValues,
    formatPhoneNumbers: formatPhoneNumbers ?? this.formatPhoneNumbers,
    showBulletHints: showBulletHints ?? this.showBulletHints,
  );
}

/// Changed copies of [ExportSettingsView].
extension ExportSettingsEdit on ExportSettingsView {
  /// These settings with the given values replaced; [clearPdfFolder] goes back to the data
  /// folder's `exports`.
  ExportSettingsView copyWith({
    String? fileNameTemplate,
    bool? embedStructuredData,
    bool? clickableLinks,
    String? pdfFolder,
    bool clearPdfFolder = false,
  }) => ExportSettingsView(
    fileNameTemplate: fileNameTemplate ?? this.fileNameTemplate,
    embedStructuredData: embedStructuredData ?? this.embedStructuredData,
    clickableLinks: clickableLinks ?? this.clickableLinks,
    pdfFolder: clearPdfFolder ? null : pdfFolder ?? this.pdfFolder,
  );
}

/// Changed copies of [StorageSettingsView].
extension StorageSettingsEdit on StorageSettingsView {
  /// These settings with the given values replaced; [clearDataFolder] goes back to the
  /// platform's folder.
  StorageSettingsView copyWith({
    String? dataFolder,
    bool clearDataFolder = false,
    bool? backUpAutomatically,
    BackupFrequencyView? frequency,
    int? keepLast,
    String? backupFolder,
    int? lastBackupUnixMs,
  }) => StorageSettingsView(
    dataFolder: clearDataFolder ? null : dataFolder ?? this.dataFolder,
    backUpAutomatically: backUpAutomatically ?? this.backUpAutomatically,
    frequency: frequency ?? this.frequency,
    keepLast: keepLast ?? this.keepLast,
    backupFolder: backupFolder ?? this.backupFolder,
    lastBackupUnixMs: lastBackupUnixMs ?? this.lastBackupUnixMs,
  );
}

/// Changed copies of [AgentSettingsView].
extension AgentSettingsEdit on AgentSettingsView {
  /// These settings with the given values replaced.
  AgentSettingsView copyWith({bool? serverOn, AgentModeView? mode}) =>
      AgentSettingsView(
        serverOn: serverOn ?? this.serverOn,
        mode: mode ?? this.mode,
      );
}
