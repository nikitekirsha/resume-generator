//! Application settings: one typed, versioned file that is not part of the store.
//!
//! The file holds the defaults for new resumes, editing aids, export defaults, import and
//! storage choices, the agent server, shortcut overrides and the onboarding flag. Reading never
//! fails because of what is in the file: a missing field takes its default, an unknown field is
//! ignored, a value of the wrong type or an unknown choice falls back to the default of that one
//! field. A file that is not a JSON object loads as the defaults and is renamed aside as
//! `<file stem>-damaged-<timestamp>.json`. Saves are atomic. The application keeps the file as
//! `.settings.json` in its support folder, which is also the default data folder: hidden files are
//! not resumes to the store and stay behind when the data folder moves.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use rg_model::{DateStyle, PageSize, Resume, ThemeRef};
use rg_store::Clock;
use rg_theme::builtin_by_id;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Result, SessionError};
use crate::export::ExportOptions;
use crate::names::DEFAULT_FILE_NAME_TEMPLATE;
use crate::time::file_stamp;

/// The format version this build writes.
pub const SETTINGS_VERSION: u32 = 1;

/// The id of the theme new resumes start with.
pub const DEFAULT_THEME_ID: &str = "standard";

/// How many backups are kept unless the user chooses otherwise.
pub const DEFAULT_KEEP_BACKUPS: u32 = 30;

/// The numbers of backups the user can keep.
pub const KEEP_BACKUP_CHOICES: [u32; 3] = [10, 30, 100];

/// Defaults for new resumes ("General").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Paper size of a new resume.
    pub paper_size: PageSize,
    /// Id of one of the built-in themes.
    pub theme_id: String,
    /// How dates print in a new resume.
    pub date_style: DateStyle,
    /// ISO 3166 region phone numbers are read in; `None` means the system's region, which the
    /// caller supplies (see [`Settings::phone_region`]).
    pub phone_region: Option<String>,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            paper_size: PageSize::A4,
            theme_id: DEFAULT_THEME_ID.to_owned(),
            date_style: DateStyle::ShortMonth,
            phone_region: None,
        }
    }
}

/// Aids while typing ("Editing").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditingSettings {
    /// Suggest values while typing.
    pub suggest_values: bool,
    /// Format phone numbers as they are typed.
    pub format_phone_numbers: bool,
    /// Show keyboard hints while editing a bullet.
    pub show_bullet_hints: bool,
}

impl Default for EditingSettings {
    fn default() -> Self {
        Self {
            suggest_values: true,
            format_phone_numbers: true,
            show_bullet_hints: true,
        }
    }
}

/// How a PDF is written and named ("Export").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// File name template; `{name}`, `{version}`, `{language}` and `{date}` are filled in.
    pub file_name_template: String,
    /// Embed structured data for screening tools.
    pub embed_structured_data: bool,
    /// Make links clickable.
    pub clickable_links: bool,
    /// The folder PDFs go to; `None` leaves the choice to the caller (ask, or Documents).
    pub pdf_folder: Option<String>,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            file_name_template: DEFAULT_FILE_NAME_TEMPLATE.to_owned(),
            embed_structured_data: true,
            clickable_links: true,
            pdf_folder: None,
        }
    }
}

/// What importing does besides reading ("Import").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportSettings {
    /// Keep the original file next to the resume.
    pub keep_original: bool,
}

/// How often an automatic backup is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupFrequency {
    /// Every day.
    #[default]
    Daily,
    /// Every week.
    Weekly,
}

/// Where the data lives and how it is backed up ("Storage").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageSettings {
    /// The data folder; `None` is the platform default, which the caller decides.
    pub data_folder: Option<String>,
    /// Back up automatically.
    pub back_up_automatically: bool,
    /// How often.
    pub frequency: BackupFrequency,
    /// How many backups to keep: one of [`KEEP_BACKUP_CHOICES`].
    pub keep_last: u32,
    /// The folder the backups go to; `None` until the user chooses one.
    pub backup_folder: Option<String>,
    /// When the last backup was made.
    pub last_backup: Option<Timestamp>,
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            data_folder: None,
            back_up_automatically: false,
            frequency: BackupFrequency::Daily,
            keep_last: DEFAULT_KEEP_BACKUPS,
            backup_folder: None,
            last_backup: None,
        }
    }
}

/// What an agent connected to the server may do. Stored only; the server comes later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    /// Every change waits for the user's approval.
    #[default]
    AskFirst,
    /// Changes are applied and can be undone.
    ApplyAutomatically,
    /// Agents can read but not change.
    ReadOnly,
}

/// The agent server ("Agents").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// Whether the server runs.
    pub server_on: bool,
    /// What agents may do.
    pub mode: AgentMode,
}

/// Update checks ("General").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// When the last check for a new version finished; automatic checks are made at most once
    /// a day from it.
    pub last_checked: Option<Timestamp>,
}

impl UpdateSettings {
    /// Whether an automatic check is due at `now`: none was made yet, or the last one is a day
    /// old.
    pub fn check_due(&self, now: Timestamp) -> bool {
        self.last_checked
            .is_none_or(|last| now.duration_since(last) >= jiff::SignedDuration::from_hours(24))
    }
}

/// Shortcut overrides ("Keyboard").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    /// Command id to key combination, written as modifiers and a key joined by `+`, in lower
    /// case: `cmd+shift+n`, `ctrl+alt+f1`, `escape`. Commands not listed keep their default.
    pub overrides: BTreeMap<String, String>,
}

/// Everything the Settings window and the onboarding set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Format version of the file; [`SETTINGS_VERSION`].
    pub settings_version: u32,
    /// Defaults for new resumes.
    pub general: GeneralSettings,
    /// Aids while typing.
    pub editing: EditingSettings,
    /// How a PDF is written and named.
    pub export: ExportSettings,
    /// What importing does.
    pub import: ImportSettings,
    /// Data folder and backups.
    pub storage: StorageSettings,
    /// The agent server.
    pub agents: AgentSettings,
    /// Update checks.
    pub updates: UpdateSettings,
    /// Shortcut overrides.
    pub keyboard: KeyboardSettings,
    /// Whether the first-run onboarding is done.
    pub onboarding_completed: bool,
    /// Whether the interface tour has been shown in the editor.
    pub interface_tour_shown: bool,
    /// The language of the interface, one of [`rg_i18n::LANGUAGES`]; `None` means the system's
    /// when the interface has it, else English.
    pub interface_language: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            general: GeneralSettings::default(),
            editing: EditingSettings::default(),
            export: ExportSettings::default(),
            import: ImportSettings::default(),
            storage: StorageSettings::default(),
            agents: AgentSettings::default(),
            updates: UpdateSettings::default(),
            keyboard: KeyboardSettings::default(),
            onboarding_completed: false,
            interface_tour_shown: false,
            interface_language: None,
        }
    }
}

/// What [`Settings::load`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSettings {
    /// The settings; the defaults for a missing or damaged file.
    pub settings: Settings,
    /// Where a damaged file was moved to, when it was.
    pub damaged_copy: Option<PathBuf>,
}

impl Settings {
    /// Reads the settings at `path`. A missing file gives the defaults; a file that is not a JSON
    /// object gives the defaults too and is renamed to `<file stem>-damaged-<timestamp>.json`
    /// beside it. Single values the file gets wrong fall back to their defaults.
    pub fn load(path: &Path, clock: &dyn Clock) -> Result<LoadedSettings> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadedSettings {
                    settings: Self::default(),
                    damaged_copy: None,
                });
            }
            Err(source) => {
                return Err(SessionError::Io {
                    path: path.to_owned(),
                    source,
                });
            }
        };
        if let Ok(value @ Value::Object(_)) = serde_json::from_slice::<Value>(&bytes) {
            return Ok(LoadedSettings {
                settings: Self::from_value(&value),
                damaged_copy: None,
            });
        }
        let stem = path
            .file_stem()
            .map_or_else(|| "settings".into(), |stem| stem.to_string_lossy());
        let aside = path.with_file_name(format!("{stem}-damaged-{}.json", file_stamp(clock.now())));
        let damaged_copy = fs::rename(path, &aside).ok().map(|()| aside);
        Ok(LoadedSettings {
            settings: Self::default(),
            damaged_copy,
        })
    }

    /// Writes the settings atomically, creating the folder when needed.
    pub fn save(&self, path: &Path) -> Result<()> {
        let io = |source| SessionError::Io {
            path: path.to_owned(),
            source,
        };
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| io(io::Error::other("the settings path has no file name")))?;
        fs::create_dir_all(dir).map_err(io)?;
        let mut json = serde_json::to_string_pretty(&self.normalized())?;
        json.push('\n');
        rg_store::write_atomic(dir, name, json.as_bytes()).map_err(io)
    }

    /// Reads settings from parsed JSON, value by value: each field that is present and valid is
    /// taken, every other keeps its default.
    fn from_value(value: &Value) -> Self {
        let mut merged = serde_json::to_value(Self::default()).unwrap_or(Value::Null);
        let mut leaves = Vec::new();
        collect_leaves(value, &mut Vec::new(), &mut leaves);
        for (path, leaf) in leaves {
            let mut candidate = merged.clone();
            set_path(&mut candidate, &path, leaf);
            if serde_json::from_value::<Self>(candidate.clone()).is_ok() {
                merged = candidate;
            }
        }
        serde_json::from_value::<Self>(merged)
            .unwrap_or_default()
            .normalized()
    }

    /// The settings with values the application cannot use replaced: an unknown theme, a backup
    /// count that is not offered, an empty file name template, a malformed region, empty
    /// folders.
    pub fn normalized(&self) -> Self {
        let mut settings = self.clone();
        settings.settings_version = SETTINGS_VERSION;
        if builtin_by_id(&settings.general.theme_id).is_none() {
            DEFAULT_THEME_ID.clone_into(&mut settings.general.theme_id);
        }
        settings.general.phone_region = settings
            .general
            .phone_region
            .as_deref()
            .map(str::trim)
            .filter(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_alphabetic()))
            .map(str::to_ascii_uppercase);
        settings.interface_language = settings
            .interface_language
            .filter(|code| rg_i18n::LANGUAGES.contains(&code.as_str()));
        if settings.export.file_name_template.trim().is_empty() {
            DEFAULT_FILE_NAME_TEMPLATE.clone_into(&mut settings.export.file_name_template);
        }
        if !KEEP_BACKUP_CHOICES.contains(&settings.storage.keep_last) {
            settings.storage.keep_last = DEFAULT_KEEP_BACKUPS;
        }
        for folder in [
            &mut settings.export.pdf_folder,
            &mut settings.storage.data_folder,
            &mut settings.storage.backup_folder,
        ] {
            if folder.as_deref().is_some_and(|f| f.trim().is_empty()) {
                *folder = None;
            }
        }
        settings
    }

    /// How PDFs are written and named: the template, structured data and links.
    pub fn export_options(&self) -> ExportOptions {
        ExportOptions {
            clickable_links: self.export.clickable_links,
            embed_structured_data: self.export.embed_structured_data,
            file_name_template: self.export.file_name_template.clone(),
        }
    }

    /// The interface language: the one chosen, else the system's (`system_locale`, a tag such
    /// as `de-AT`) when the interface has it, else English.
    pub fn interface_language(&self, system_locale: &str) -> &'static str {
        rg_i18n::supported(self.interface_language.as_deref().unwrap_or(system_locale))
    }

    /// The region phone numbers are read in: the one chosen, or `system_region` (the caller's
    /// region, for example `DE`) when the choice is "from the system".
    pub fn phone_region(&self, system_region: &str) -> String {
        self.general
            .phone_region
            .clone()
            .unwrap_or_else(|| system_region.to_owned())
    }

    /// Gives every version of a new resume the paper size, theme and date style chosen here.
    /// The short month, the default style, is left unwritten.
    pub fn apply_new_resume_defaults(&self, resume: &mut Resume) {
        let general = &self.general;
        for version in &mut resume.versions {
            version.design.page = general.paper_size;
            version.design.theme = ThemeRef::Builtin(general.theme_id.clone());
            version.design.date_style =
                Some(general.date_style).filter(|style| *style != DateStyle::default());
        }
    }
}

/// Regions whose people mostly print resumes on US Letter paper.
const LETTER_REGIONS: [&str; 16] = [
    "US", "CA", "MX", "PH", "CL", "CO", "VE", "CR", "GT", "PA", "DO", "PR", "NI", "SV", "HN", "BO",
];

/// The paper size a person in `region` (an ISO 3166 code, case ignored) most likely wants: US
/// Letter in North and parts of Central and South America and the Philippines, A4 elsewhere
/// and when the region is unknown.
pub fn paper_size_for_region(region: Option<&str>) -> PageSize {
    match region {
        Some(code) if LETTER_REGIONS.iter().any(|r| r.eq_ignore_ascii_case(code)) => {
            PageSize::UsLetter
        }
        _ => PageSize::A4,
    }
}

/// A region phone numbers can be read in, named in the interface language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRegion {
    /// ISO 3166 code, for example `DE`.
    pub code: &'static str,
    /// Its name in the interface language.
    pub name: String,
    /// The name with the calling code, as a list of regions shows it: "Germany (+49)".
    pub label: String,
    /// The code with the calling code, as a narrow select shows the chosen region: "DE +49".
    pub short: String,
}

/// Every region phone numbers can be read in, named and sorted in the interface language.
pub fn phone_region_choices() -> Vec<NamedRegion> {
    let mut regions: Vec<NamedRegion> = rg_model::phone_regions()
        .into_iter()
        .map(|region| {
            let name = rg_i18n::region_name(region.code).unwrap_or(region.name);
            NamedRegion {
                code: region.code,
                name: name.to_owned(),
                label: format!("{name} (+{})", region.calling_code),
                short: format!("{} +{}", region.code, region.calling_code),
            }
        })
        .collect();
    regions.sort_by_cached_key(|region| region.name.to_lowercase());
    regions
}

/// The region of a locale tag (`en-US` is `US`, `pt_BR.UTF-8` is `BR`); `None` without one.
pub fn region_of_locale(locale: &str) -> Option<String> {
    locale
        .split(['.', '@'])
        .next()?
        .split(['-', '_'])
        .skip(1)
        .find(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// The scalar and array values of a JSON tree with the keys leading to them.
fn collect_leaves(value: &Value, path: &mut Vec<String>, out: &mut Vec<(Vec<String>, Value)>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                path.push(key.clone());
                collect_leaves(child, path, out);
                path.pop();
            }
        }
        leaf if !path.is_empty() => out.push((path.clone(), leaf.clone())),
        _ => {}
    }
}

fn set_path(node: &mut Value, path: &[String], leaf: Value) {
    let Some((key, rest)) = path.split_first() else {
        *node = leaf;
        return;
    };
    if !node.is_object() {
        *node = Value::Object(Map::new());
    }
    if let Value::Object(map) = node {
        set_path(map.entry(key.clone()).or_insert(Value::Null), rest, leaf);
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rg_store::TestClock;

    use super::*;

    #[test]
    fn an_update_check_is_due_a_day_after_the_last_one() {
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let never = UpdateSettings::default();
        assert!(never.check_due(at("2026-12-01T12:00:00Z")));
        let checked = UpdateSettings {
            last_checked: Some(at("2026-12-01T12:00:00Z")),
        };
        assert!(!checked.check_due(at("2026-12-02T11:59:59Z")));
        assert!(checked.check_due(at("2026-12-02T12:00:00Z")));
    }
    use crate::names::{NameValues, expand};

    fn clock() -> TestClock {
        TestClock::new("2026-11-21T14:36:05Z".parse().unwrap())
    }

    #[test]
    fn the_interface_speaks_the_chosen_language_else_the_systems_else_english() {
        let mut settings = Settings::default();
        assert_eq!(settings.interface_language("de-AT"), "de");
        assert_eq!(settings.interface_language("pt_PT"), "pt-BR");
        assert_eq!(settings.interface_language("ko-KR"), "en");
        settings.interface_language = Some("ja".to_owned());
        assert_eq!(settings.interface_language("de-AT"), "ja");
    }

    #[test]
    fn a_locale_names_its_region_when_it_has_one() {
        assert_eq!(region_of_locale("en-US").as_deref(), Some("US"));
        assert_eq!(region_of_locale("pt_BR.UTF-8").as_deref(), Some("BR"));
        assert_eq!(region_of_locale("zh-Hans-CN").as_deref(), Some("CN"));
        assert_eq!(region_of_locale("de"), None);
    }

    #[test]
    fn the_phone_regions_are_sorted_by_name_and_named_long_and_short() {
        let regions = phone_region_choices();
        assert!(regions.len() > 200);
        assert!(
            regions
                .windows(2)
                .all(|pair| pair[0].name.to_lowercase() <= pair[1].name.to_lowercase())
        );
        let germany = regions.iter().find(|region| region.code == "DE").unwrap();
        assert_eq!(germany.label, "Germany (+49)");
        assert_eq!(germany.short, "DE +49");
    }

    #[test]
    fn the_paper_follows_the_region_and_defaults_to_a4() {
        for code in ["US", "ca", "MX", "PH"] {
            assert_eq!(
                paper_size_for_region(Some(code)),
                PageSize::UsLetter,
                "{code}"
            );
        }
        for code in ["DE", "GB", "JP"] {
            assert_eq!(paper_size_for_region(Some(code)), PageSize::A4, "{code}");
        }
        assert_eq!(paper_size_for_region(None), PageSize::A4);
    }

    fn load_text(text: &str) -> (tempfile::TempDir, PathBuf, LoadedSettings) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, text).unwrap();
        let loaded = Settings::load(&path, &clock()).unwrap();
        (dir, path, loaded)
    }

    #[test]
    fn the_defaults_are_the_ones_of_the_design() {
        let settings = Settings::default();
        assert_eq!(settings.settings_version, 1);
        assert_eq!(settings.general.paper_size, PageSize::A4);
        assert_eq!(settings.general.theme_id, "standard");
        assert_eq!(settings.general.date_style, DateStyle::ShortMonth);
        assert_eq!(settings.general.phone_region, None);
        assert!(settings.editing.suggest_values);
        assert!(settings.editing.format_phone_numbers);
        assert!(settings.editing.show_bullet_hints);
        assert_eq!(settings.export.file_name_template, "{name} - {version}.pdf");
        assert!(settings.export.embed_structured_data && settings.export.clickable_links);
        assert_eq!(settings.export.pdf_folder, None);
        assert!(!settings.import.keep_original);
        assert_eq!(settings.storage.data_folder, None);
        assert!(!settings.storage.back_up_automatically);
        assert_eq!(settings.storage.frequency, BackupFrequency::Daily);
        assert_eq!(settings.storage.keep_last, 30);
        assert_eq!(settings.storage.backup_folder, None);
        assert_eq!(settings.storage.last_backup, None);
        assert!(!settings.agents.server_on);
        assert_eq!(settings.agents.mode, AgentMode::AskFirst);
        assert_eq!(settings.updates.last_checked, None);
        assert!(settings.keyboard.overrides.is_empty());
        assert!(!settings.onboarding_completed);
        assert!(!settings.interface_tour_shown);
    }

    #[test]
    fn a_missing_file_loads_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = Settings::load(&dir.path().join("settings.json"), &clock()).unwrap();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.damaged_copy, None);
    }

    #[test]
    fn settings_survive_a_save_and_a_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Application Support").join("settings.json");
        let mut settings = Settings::default();
        settings.general.paper_size = PageSize::UsLetter;
        settings.general.theme_id = "graphite".to_owned();
        settings.general.date_style = DateStyle::IsoNumeric;
        settings.general.phone_region = Some("DE".to_owned());
        settings.editing.show_bullet_hints = false;
        settings.export.file_name_template = "{name}-{language}.pdf".to_owned();
        settings.export.pdf_folder = Some("/tmp/pdf".to_owned());
        settings.import.keep_original = true;
        settings.storage.back_up_automatically = true;
        settings.storage.frequency = BackupFrequency::Weekly;
        settings.storage.keep_last = 100;
        settings.storage.backup_folder = Some("/tmp/backups".to_owned());
        settings.storage.last_backup = Some("2026-11-20T08:00:00Z".parse().unwrap());
        settings.agents.server_on = true;
        settings.agents.mode = AgentMode::ReadOnly;
        settings.updates.last_checked = Some("2026-11-22T09:12:00Z".parse().unwrap());
        settings
            .keyboard
            .overrides
            .insert("file.new".to_owned(), "cmd+shift+n".to_owned());
        settings.onboarding_completed = true;
        settings.interface_tour_shown = true;
        settings.interface_language = Some("pt-BR".to_owned());

        settings.save(&path).unwrap();
        let loaded = Settings::load(&path, &clock()).unwrap();

        assert_eq!(loaded.settings, settings);
        assert_eq!(loaded.damaged_copy, None);
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"settings_version\": 1"), "{json}");
    }

    #[test]
    fn a_file_with_missing_and_unknown_fields_loads_what_it_has() {
        let (_dir, _path, loaded) = load_text(
            r#"{
                "settings_version": 1,
                "general": {"paper_size": "us_letter", "from_the_future": [1, 2]},
                "from_the_future": {"deep": true},
                "export": {"clickable_links": false}
            }"#,
        );
        let mut expected = Settings::default();
        expected.general.paper_size = PageSize::UsLetter;
        expected.export.clickable_links = false;
        assert_eq!(loaded.settings, expected);
        assert_eq!(loaded.damaged_copy, None);
    }

    #[test]
    fn a_wrong_value_falls_back_for_that_field_only() {
        let (_dir, _path, loaded) = load_text(
            r#"{
                "general": {"paper_size": "a5", "date_style": "iso_numeric", "theme_id": "nope",
                            "phone_region": "Germany"},
                "editing": {"suggest_values": "yes", "show_bullet_hints": false},
                "storage": {"keep_last": 7, "frequency": "weekly"},
                "keyboard": {"overrides": {"a": "cmd+a", "b": 5}}
            }"#,
        );
        let settings = loaded.settings;
        assert_eq!(settings.general.paper_size, PageSize::A4);
        assert_eq!(settings.general.date_style, DateStyle::IsoNumeric);
        assert_eq!(settings.general.theme_id, "standard");
        assert_eq!(settings.general.phone_region, None);
        assert!(settings.editing.suggest_values);
        assert!(!settings.editing.show_bullet_hints);
        assert_eq!(settings.storage.keep_last, 30);
        assert_eq!(settings.storage.frequency, BackupFrequency::Weekly);
        assert_eq!(
            settings.keyboard.overrides,
            BTreeMap::from([("a".to_owned(), "cmd+a".to_owned())])
        );
    }

    #[test]
    fn a_damaged_file_loads_the_defaults_and_is_renamed_aside() {
        let (dir, path, loaded) = load_text("{ this is not json");
        assert_eq!(loaded.settings, Settings::default());
        let aside = dir.path().join("settings-damaged-20261121T143605Z.json");
        assert_eq!(loaded.damaged_copy, Some(aside.clone()));
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(aside).unwrap(), "{ this is not json");
    }

    #[test]
    fn a_file_that_is_json_but_not_an_object_is_damaged_too() {
        let (_dir, _path, loaded) = load_text("[1, 2]");
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.damaged_copy.is_some());
    }

    #[test]
    fn export_options_come_from_the_export_settings() {
        let mut settings = Settings::default();
        assert_eq!(settings.export_options(), ExportOptions::default());
        settings.export.clickable_links = false;
        settings.export.embed_structured_data = false;
        settings.export.file_name_template = "{name}.pdf".to_owned();
        assert_eq!(
            settings.export_options(),
            ExportOptions {
                clickable_links: false,
                embed_structured_data: false,
                file_name_template: "{name}.pdf".to_owned(),
            }
        );
    }

    #[test]
    fn the_template_placeholders_fill_in_for_every_value() {
        let values = NameValues {
            name: "Alex Morgan",
            version: "Senior",
            language: "de",
            date: "2026-11-21",
        };
        assert_eq!(
            expand("{name} {version} {language} {date}.pdf", &values),
            "Alex Morgan Senior de 2026-11-21.pdf"
        );
        assert_eq!(
            expand(&Settings::default().export.file_name_template, &values),
            "Alex Morgan - Senior.pdf"
        );
    }

    #[test]
    fn an_empty_template_is_the_default_template() {
        let mut settings = Settings::default();
        settings.export.file_name_template = "  ".to_owned();
        assert_eq!(
            settings.normalized().export.file_name_template,
            DEFAULT_FILE_NAME_TEMPLATE
        );
    }

    #[test]
    fn the_phone_region_is_the_chosen_one_or_the_systems() {
        let mut settings = Settings::default();
        assert_eq!(settings.phone_region("US"), "US");
        settings.general.phone_region = Some("de".to_owned());
        assert_eq!(settings.normalized().phone_region("US"), "DE");
    }
}
