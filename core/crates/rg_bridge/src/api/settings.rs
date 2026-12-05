//! The application settings as Dart reads and writes them.

use std::collections::HashMap;
use std::path::Path;

use jiff::Timestamp;
use rg_model::DateStyle;
use rg_session::{
    AgentMode, AgentSettings, BackupFrequency, EditingSettings, ExportSettings, GeneralSettings,
    ImportSettings, KeyboardSettings, Settings, StorageSettings, SystemClock, UpdateSettings,
    backup_due, paper_size_for_region,
};

use super::error::BridgeError;
use super::inspector::PageSizeView;

/// How dates print in a new resume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateStyleView {
    /// "Mar 2021".
    ShortMonth,
    /// "March 2021".
    LongMonth,
    /// "03/2021".
    SlashNumeric,
    /// "2021-03".
    IsoNumeric,
}

impl From<DateStyle> for DateStyleView {
    fn from(style: DateStyle) -> Self {
        match style {
            DateStyle::ShortMonth => Self::ShortMonth,
            DateStyle::LongMonth => Self::LongMonth,
            DateStyle::SlashNumeric => Self::SlashNumeric,
            DateStyle::IsoNumeric => Self::IsoNumeric,
        }
    }
}

impl From<DateStyleView> for DateStyle {
    fn from(style: DateStyleView) -> Self {
        match style {
            DateStyleView::ShortMonth => Self::ShortMonth,
            DateStyleView::LongMonth => Self::LongMonth,
            DateStyleView::SlashNumeric => Self::SlashNumeric,
            DateStyleView::IsoNumeric => Self::IsoNumeric,
        }
    }
}

/// How often an automatic backup is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupFrequencyView {
    /// Every day.
    Daily,
    /// Every week.
    Weekly,
}

/// What an agent connected to the server may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentModeView {
    /// Every change waits for approval.
    AskFirst,
    /// Changes are applied and can be undone.
    ApplyAutomatically,
    /// Agents can read but not change.
    ReadOnly,
}

/// Defaults for new resumes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralSettingsView {
    /// Paper size.
    pub paper_size: PageSizeView,
    /// Id of a built-in theme.
    pub theme_id: String,
    /// How dates print.
    pub date_style: DateStyleView,
    /// Region phone numbers are read in; `None` means the system's.
    pub phone_region: Option<String>,
}

/// Aids while typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditingSettingsView {
    /// Suggest values while typing.
    pub suggest_values: bool,
    /// Format phone numbers as they are typed.
    pub format_phone_numbers: bool,
    /// Show keyboard hints while editing a bullet.
    pub show_bullet_hints: bool,
}

/// How a PDF is written and named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSettingsView {
    /// File name template with `{name}`, `{version}`, `{language}` and `{date}`.
    pub file_name_template: String,
    /// Embed structured data.
    pub embed_structured_data: bool,
    /// Make links clickable.
    pub clickable_links: bool,
    /// The folder PDFs go to; `None` leaves the choice to the app.
    pub pdf_folder: Option<String>,
}

/// What importing does besides reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSettingsView {
    /// Keep the original file next to the resume.
    pub keep_original: bool,
}

/// Data folder and backups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageSettingsView {
    /// The data folder; `None` is the platform default.
    pub data_folder: Option<String>,
    /// Back up automatically.
    pub back_up_automatically: bool,
    /// How often.
    pub frequency: BackupFrequencyView,
    /// How many backups to keep: 10, 30 or 100.
    pub keep_last: u32,
    /// The folder backups go to.
    pub backup_folder: Option<String>,
    /// When the last backup was made, in milliseconds since 1970.
    pub last_backup_unix_ms: Option<i64>,
}

/// The settings of the agent server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSettingsView {
    /// Whether the server runs.
    pub server_on: bool,
    /// What agents may do.
    pub mode: AgentModeView,
}

/// Every setting of the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsView {
    /// Defaults for new resumes.
    pub general: GeneralSettingsView,
    /// Aids while typing.
    pub editing: EditingSettingsView,
    /// How a PDF is written and named.
    pub export: ExportSettingsView,
    /// What importing does.
    pub import: ImportSettingsView,
    /// Data folder and backups.
    pub storage: StorageSettingsView,
    /// The agent server.
    pub agents: AgentSettingsView,
    /// When the last check for a new version finished, in milliseconds since 1970.
    pub last_update_check_unix_ms: Option<i64>,
    /// Shortcut overrides: command id to key combination (`cmd+shift+n`).
    pub keyboard_overrides: HashMap<String, String>,
    /// Whether the first-run onboarding is done.
    pub onboarding_completed: bool,
    /// Whether the interface tour has been shown in the editor.
    pub interface_tour_shown: bool,
    /// The language of the interface (`pt-BR`); `None` means the system's.
    pub interface_language: Option<String>,
}

/// What loading the settings file found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSettingsView {
    /// The settings; the defaults for a missing or damaged file.
    pub settings: SettingsView,
    /// Where a damaged file was moved to, if it was.
    pub damaged_copy: Option<String>,
}

impl From<Settings> for SettingsView {
    fn from(settings: Settings) -> Self {
        let Settings {
            general,
            editing,
            export,
            import,
            storage,
            agents,
            updates,
            keyboard,
            onboarding_completed,
            interface_tour_shown,
            interface_language,
            ..
        } = settings;
        Self {
            general: GeneralSettingsView {
                paper_size: general.paper_size.into(),
                theme_id: general.theme_id,
                date_style: general.date_style.into(),
                phone_region: general.phone_region,
            },
            editing: EditingSettingsView {
                suggest_values: editing.suggest_values,
                format_phone_numbers: editing.format_phone_numbers,
                show_bullet_hints: editing.show_bullet_hints,
            },
            export: ExportSettingsView {
                file_name_template: export.file_name_template,
                embed_structured_data: export.embed_structured_data,
                clickable_links: export.clickable_links,
                pdf_folder: export.pdf_folder,
            },
            import: ImportSettingsView {
                keep_original: import.keep_original,
            },
            storage: StorageSettingsView {
                data_folder: storage.data_folder,
                back_up_automatically: storage.back_up_automatically,
                frequency: match storage.frequency {
                    BackupFrequency::Daily => BackupFrequencyView::Daily,
                    BackupFrequency::Weekly => BackupFrequencyView::Weekly,
                },
                keep_last: storage.keep_last,
                backup_folder: storage.backup_folder,
                last_backup_unix_ms: storage.last_backup.map(Timestamp::as_millisecond),
            },
            agents: AgentSettingsView {
                server_on: agents.server_on,
                mode: match agents.mode {
                    AgentMode::AskFirst => AgentModeView::AskFirst,
                    AgentMode::ApplyAutomatically => AgentModeView::ApplyAutomatically,
                    AgentMode::ReadOnly => AgentModeView::ReadOnly,
                },
            },
            last_update_check_unix_ms: updates.last_checked.map(Timestamp::as_millisecond),
            keyboard_overrides: keyboard.overrides.into_iter().collect(),
            onboarding_completed,
            interface_tour_shown,
            interface_language,
        }
    }
}

impl From<SettingsView> for Settings {
    fn from(view: SettingsView) -> Self {
        Self {
            general: GeneralSettings {
                paper_size: view.general.paper_size.into(),
                theme_id: view.general.theme_id,
                date_style: view.general.date_style.into(),
                phone_region: view.general.phone_region,
            },
            editing: EditingSettings {
                suggest_values: view.editing.suggest_values,
                format_phone_numbers: view.editing.format_phone_numbers,
                show_bullet_hints: view.editing.show_bullet_hints,
            },
            export: ExportSettings {
                file_name_template: view.export.file_name_template,
                embed_structured_data: view.export.embed_structured_data,
                clickable_links: view.export.clickable_links,
                pdf_folder: view.export.pdf_folder,
            },
            import: ImportSettings {
                keep_original: view.import.keep_original,
            },
            storage: StorageSettings {
                data_folder: view.storage.data_folder,
                back_up_automatically: view.storage.back_up_automatically,
                frequency: match view.storage.frequency {
                    BackupFrequencyView::Daily => BackupFrequency::Daily,
                    BackupFrequencyView::Weekly => BackupFrequency::Weekly,
                },
                keep_last: view.storage.keep_last,
                backup_folder: view.storage.backup_folder,
                last_backup: view
                    .storage
                    .last_backup_unix_ms
                    .and_then(|ms| Timestamp::from_millisecond(ms).ok()),
            },
            agents: AgentSettings {
                server_on: view.agents.server_on,
                mode: match view.agents.mode {
                    AgentModeView::AskFirst => AgentMode::AskFirst,
                    AgentModeView::ApplyAutomatically => AgentMode::ApplyAutomatically,
                    AgentModeView::ReadOnly => AgentMode::ReadOnly,
                },
            },
            updates: UpdateSettings {
                last_checked: view
                    .last_update_check_unix_ms
                    .and_then(|ms| Timestamp::from_millisecond(ms).ok()),
            },
            keyboard: KeyboardSettings {
                overrides: view.keyboard_overrides.into_iter().collect(),
            },
            onboarding_completed: view.onboarding_completed,
            interface_tour_shown: view.interface_tour_shown,
            interface_language: view.interface_language,
            ..Self::default()
        }
        .normalized()
    }
}

/// The settings of a fresh installation.
#[flutter_rust_bridge::frb(sync)]
pub fn default_settings() -> SettingsView {
    Settings::default().into()
}

/// Reads the settings file at `path`. A missing file gives the defaults; a damaged one gives the
/// defaults too and is renamed aside (`damaged_copy` says where). Values the file gets wrong
/// fall back one by one.
pub fn load_settings(path: String) -> Result<LoadedSettingsView, BridgeError> {
    let loaded = Settings::load(Path::new(&path), &SystemClock)?;
    Ok(LoadedSettingsView {
        settings: loaded.settings.into(),
        damaged_copy: loaded.damaged_copy.map(|p| p.display().to_string()),
    })
}

/// Writes the settings to `path`, atomically.
pub fn save_settings(path: String, settings: SettingsView) -> Result<(), BridgeError> {
    Settings::from(settings).save(Path::new(&path))?;
    Ok(())
}

/// Whether an automatic backup is due at `now_unix_ms` (milliseconds since 1970).
#[flutter_rust_bridge::frb(sync)]
pub fn is_backup_due(settings: SettingsView, now_unix_ms: i64) -> bool {
    Timestamp::from_millisecond(now_unix_ms)
        .is_ok_and(|now| backup_due(&Settings::from(settings), now))
}

/// A region phone numbers can be read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneRegionView {
    /// ISO 3166 code, for example `DE`.
    pub code: String,
    /// English name.
    pub name: String,
    /// International calling code without the plus sign.
    pub calling_code: u16,
}

/// Sets the language of the texts the core writes (findings, undo steps, errors): the chosen
/// language, or the system's; one the interface does not have is English. Returns the language
/// in use.
#[flutter_rust_bridge::frb(sync)]
pub fn set_interface_language(tag: String) -> String {
    rg_i18n::set_language(&tag);
    rg_i18n::language().to_owned()
}

/// Every region phone numbers can be read in, named and sorted in the interface language.
#[flutter_rust_bridge::frb(sync)]
pub fn phone_regions() -> Vec<PhoneRegionView> {
    let mut regions: Vec<PhoneRegionView> = rg_model::phone_regions()
        .into_iter()
        .map(|region| PhoneRegionView {
            code: region.code.to_owned(),
            name: rg_i18n::region_name(region.code)
                .unwrap_or(region.name)
                .to_owned(),
            calling_code: region.calling_code,
        })
        .collect();
    regions.sort_by_cached_key(|region| region.name.to_lowercase());
    regions
}

/// The paper size to start with for a person in `region` (an ISO 3166 code; `None` when the
/// region is not known): US Letter in the Americas that use it and the Philippines, else A4.
#[flutter_rust_bridge::frb(sync)]
pub fn paper_size_for(region: Option<String>) -> PageSizeView {
    paper_size_for_region(region.as_deref()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_convert_both_ways_without_change() {
        let view = default_settings();
        assert_eq!(Settings::from(view.clone()), Settings::default());
        assert_eq!(SettingsView::from(Settings::default()), view);
    }

    #[test]
    fn settings_saved_from_a_view_load_back_as_the_same_view() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("settings.json").display().to_string();
        let mut view = default_settings();
        view.general.paper_size = PageSizeView::UsLetter;
        view.general.date_style = DateStyleView::IsoNumeric;
        view.storage.frequency = BackupFrequencyView::Weekly;
        view.storage.last_backup_unix_ms = Some(1_700_000_000_000);
        view.agents.mode = AgentModeView::ReadOnly;
        view.last_update_check_unix_ms = Some(1_700_000_000_000);
        view.keyboard_overrides
            .insert("file.new".to_owned(), "cmd+shift+n".to_owned());
        save_settings(path.clone(), view.clone()).expect("saves");
        let loaded = load_settings(path).expect("loads");
        assert_eq!(loaded.settings, view);
        assert_eq!(loaded.damaged_copy, None);
    }

    #[test]
    fn a_damaged_file_loads_as_defaults_and_names_the_copy() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("settings.json");
        std::fs::write(&path, "nonsense").expect("writes");
        let loaded = load_settings(path.display().to_string()).expect("loads");
        assert_eq!(loaded.settings, default_settings());
        let copy = loaded.damaged_copy.expect("a copy");
        assert!(copy.contains("settings-damaged-"), "{copy}");
    }

    #[test]
    fn regions_list_the_calling_code_and_the_paper_follows_the_region() {
        let regions = phone_regions();
        let germany = regions.iter().find(|r| r.code == "DE").expect("Germany");
        assert_eq!(
            (germany.name.as_str(), germany.calling_code),
            ("Germany", 49)
        );
        assert_eq!(
            paper_size_for(Some("US".to_owned())),
            PageSizeView::UsLetter
        );
        assert_eq!(paper_size_for(Some("DE".to_owned())), PageSizeView::A4);
        assert_eq!(paper_size_for(None), PageSizeView::A4);
    }

    #[test]
    fn backup_is_due_follows_the_schedule() {
        let mut view = default_settings();
        view.storage.back_up_automatically = true;
        let day = 86_400_000;
        assert!(is_backup_due(view.clone(), day));
        view.storage.last_backup_unix_ms = Some(day);
        assert!(!is_backup_due(view.clone(), day + 1000));
        assert!(is_backup_due(view, 2 * day));
    }
}
