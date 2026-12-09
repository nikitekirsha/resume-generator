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
    system_locale: String,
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
        let settings = Settings::load(&settings_file, &clock)?.settings;
        let root = folders.data_folder(settings.storage.data_folder.as_deref());
        let workspace = Workspace::open(root, clock)?;
        workspace.set_settings(&settings);
        Ok(Self {
            workspace: Arc::new(workspace),
            settings_file,
            home: folders.home().to_path_buf(),
            system_locale,
        })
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
    fn a_new_resume_is_written_in_the_systems_language() {
        let dir = tempfile::tempdir().unwrap();
        let data = AppData::open(&folders(dir.path()), "de_AT.UTF-8".to_owned()).unwrap();
        assert_eq!(data.resume_language().unwrap().as_str(), "de");
        assert_eq!(data.system_region().as_deref(), Some("AT"));
    }
}
