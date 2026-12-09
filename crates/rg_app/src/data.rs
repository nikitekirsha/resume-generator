//! What every screen works on: the data folder, the settings and the system's language.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::Global;
use rg_model::LangTag;
use rg_session::{SessionError, Settings, SystemClock, Workspace, region_of_locale};
use rg_store::{AppFolderError, AppFolders, Clock};

/// Why the application cannot start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The platform's folders are not known.
    #[error(transparent)]
    Folders(#[from] AppFolderError),
    /// The settings or the data folder cannot be read.
    #[error(transparent)]
    Data(#[from] SessionError),
}

/// The open data folder with the settings it was opened with.
pub struct AppData {
    workspace: Arc<Workspace>,
    settings_file: PathBuf,
    home: PathBuf,
    backups: PathBuf,
    system_locale: String,
    /// Where the settings file went when it could not be read and the settings started over.
    damaged_settings: Option<PathBuf>,
}

impl Global for AppData {}

impl AppData {
    /// Reads the settings from the application's home folder and opens the data folder they
    /// choose. `system_locale` is the system's locale tag, such as `de-AT`.
    pub fn open(folders: &AppFolders, system_locale: String) -> Result<Self, StartError> {
        Self::open_with_clock(folders, system_locale, SystemClock)
    }

    /// [`AppData::open`] with the time taken from `clock`, which tests move by hand.
    pub fn open_with_clock(
        folders: &AppFolders,
        system_locale: String,
        clock: impl Clock,
    ) -> Result<Self, StartError> {
        let settings_file = folders.settings_file();
        let loaded = Settings::load(&settings_file, &clock)?;
        let settings = loaded.settings;
        let root = folders.data_folder(settings.storage.data_folder.as_deref());
        let workspace = Workspace::open(root, clock)?;
        workspace.set_settings(&settings);
        Ok(Self {
            workspace: Arc::new(workspace),
            settings_file,
            home: folders.home().to_path_buf(),
            backups: folders.backups().to_path_buf(),
            system_locale,
            damaged_settings: loaded.damaged_copy,
        })
    }

    /// Opens the library in `folder` and keeps it as the data folder from now on: after the
    /// data folder moved there (`moved`, which keeps agents' proposals waiting for review), or
    /// to use the library found there.
    pub fn use_data_folder(&mut self, folder: &Path, moved: bool) -> Result<(), SessionError> {
        let workspace = if moved {
            self.workspace.open_moved(folder)?
        } else {
            self.workspace.open_another(folder)?
        };
        self.workspace = Arc::new(workspace);
        let folder = folder.display().to_string();
        self.change_settings(|settings| settings.storage.data_folder = Some(folder))
    }

    /// The folder backups go to: the one chosen in the settings, else the application's own.
    pub fn backup_folder(&self) -> PathBuf {
        self.settings()
            .storage
            .backup_folder
            .map_or_else(|| self.backups.clone(), PathBuf::from)
    }

    /// Where the settings file was put aside when it could not be read at the start, so the
    /// settings started over.
    pub fn damaged_settings(&self) -> Option<&Path> {
        self.damaged_settings.as_deref()
    }

    /// The data folder.
    pub fn workspace(&self) -> &Arc<Workspace> {
        &self.workspace
    }

    /// The application's own folder, where the agent server leaves its connection file.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The current settings.
    pub fn settings(&self) -> Settings {
        self.workspace.settings()
    }

    /// Changes the settings and saves them.
    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), SessionError> {
        let mut settings = self.workspace.settings();
        change(&mut settings);
        self.workspace.set_settings(&settings);
        settings.save(&self.settings_file)
    }

    /// The interface language: the one chosen in the settings, else the system's when the
    /// interface has it, else English.
    pub fn interface_language(&self) -> &'static str {
        self.settings().interface_language(&self.system_locale)
    }

    /// The language a new resume is written in: the system's, else English.
    pub fn resume_language(&self) -> Result<LangTag, SessionError> {
        let primary = self
            .system_locale
            .split(['-', '_', '.'])
            .next()
            .unwrap_or_default();
        Ok(LangTag::parse(primary).or_else(|_| LangTag::parse("en"))?)
    }

    /// The system's locale, as it names itself (`de-DE`).
    pub fn system_locale(&self) -> &str {
        &self.system_locale
    }

    /// The system's region (`DE`), when its locale names one.
    pub fn system_region(&self) -> Option<String> {
        region_of_locale(&self.system_locale)
    }
}

#[cfg(test)]
mod tests {
    use rg_store::{Build, Environment};

    use super::*;

    fn folders(home: &Path) -> AppFolders {
        let home = home.to_path_buf();
        let environment = Environment {
            system: "linux".to_owned(),
            variable: Box::new(move |name| {
                (name == "XDG_DATA_HOME").then(|| home.display().to_string())
            }),
            starts: Vec::new(),
            temp: std::env::temp_dir(),
        };
        AppFolders::resolve(Build::Release, &environment).unwrap()
    }

    #[test]
    fn changed_settings_are_saved_for_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let folders = folders(dir.path());
        let data = AppData::open(&folders, "en-US".to_owned()).unwrap();
        data.change_settings(|settings| settings.onboarding_completed = true)
            .unwrap();

        let reopened = AppData::open(&folders, "en-US".to_owned()).unwrap();
        assert!(reopened.settings().onboarding_completed);
    }

    #[test]
    fn a_library_used_from_another_folder_opens_there_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let folders = folders(dir.path());
        let mut data = AppData::open(&folders, "en-US".to_owned()).unwrap();
        let other = dir.path().join("Elsewhere");
        data.use_data_folder(&other, false).unwrap();
        assert_eq!(data.workspace().root(), other.as_path());

        let reopened = AppData::open(&folders, "en-US".to_owned()).unwrap();
        assert_eq!(reopened.workspace().root(), other.as_path());
    }

    #[test]
    fn a_new_resume_is_written_in_the_systems_language() {
        let dir = tempfile::tempdir().unwrap();
        let data = AppData::open(&folders(dir.path()), "de_AT.UTF-8".to_owned()).unwrap();
        assert_eq!(data.resume_language().unwrap().as_str(), "de");
        assert_eq!(data.system_region().as_deref(), Some("AT"));
    }
}
