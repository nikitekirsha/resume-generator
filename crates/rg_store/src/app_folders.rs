//! Where the application keeps its files outside a data folder.
//!
//! A release build lives in the platform's application-support folder ("Resume Generator"): the
//! default data folder, the hidden settings file and the agent server's connection file are
//! there, and automatic backups go to a sibling folder, because the backup of a folder must not
//! sit inside it. A development build uses `.devdata/` at the root of the repository it was built
//! in and never the real folder, so working on the application cannot touch a person's library.

use std::path::{Path, PathBuf};

/// The application's folder name inside the platform's application-support folder.
pub const APPLICATION_NAME: &str = "Resume Generator";

/// The folder development builds use at the repository root (ignored by git).
pub const DEVELOPMENT_FOLDER: &str = ".devdata";

/// The settings file inside [`AppFolders::home`]. It is hidden on purpose: the store ignores
/// hidden files and leaves them behind when the data folder moves.
pub const SETTINGS_FILE: &str = ".settings.json";

/// Which kind of build is running; the caller knows (`cfg!(debug_assertions)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// A packaged application: the platform's folders.
    Release,
    /// A build from a checkout: the repository's development folder.
    Development,
}

/// Why the folders cannot be named.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppFolderError {
    /// The platform's folder is derived from an environment variable that is not set.
    #[error("the environment variable {0} is not set")]
    Unset(&'static str),
}

/// Reads an environment variable by name.
pub type ReadVariable = Box<dyn Fn(&str) -> Option<String>>;

/// What the folders are derived from: the platform, its environment and where the process runs.
pub struct Environment {
    /// A value of `std::env::consts::OS`.
    pub system: String,
    /// Reads an environment variable.
    pub variable: ReadVariable,
    /// Where a development build looks for its repository, nearest first: the executable, the
    /// working directory.
    pub starts: Vec<PathBuf>,
    /// The system's temporary folder, for a development build outside a repository.
    pub temp: PathBuf,
}

impl Environment {
    /// The environment of this process.
    pub fn of_this_process() -> Self {
        Self {
            system: std::env::consts::OS.to_owned(),
            variable: Box::new(|name| std::env::var(name).ok()),
            starts: std::env::current_exe()
                .into_iter()
                .chain(std::env::current_dir())
                .collect(),
            temp: std::env::temp_dir(),
        }
    }

    fn set(&self, name: &'static str) -> Result<PathBuf, AppFolderError> {
        (self.variable)(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or(AppFolderError::Unset(name))
    }
}

/// The folders of one run of the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFolders {
    home: PathBuf,
    backups: PathBuf,
}

impl AppFolders {
    /// The folders of `build` in `environment`.
    pub fn resolve(build: Build, environment: &Environment) -> Result<Self, AppFolderError> {
        match build {
            Build::Release => {
                let home = application_support(environment)?;
                let backups = home
                    .parent()
                    .unwrap_or(&home)
                    .join(format!("{APPLICATION_NAME} Backups"));
                Ok(Self { home, backups })
            }
            Build::Development => {
                let home = environment
                    .starts
                    .iter()
                    .find_map(|start| repository_root(start))
                    .map_or_else(
                        || environment.temp.join("resume-generator-dev"),
                        |root| root.join(DEVELOPMENT_FOLDER),
                    );
                let backups = environment.temp.join("resume-generator-dev-backups");
                Ok(Self { home, backups })
            }
        }
    }

    /// The folders of this process for `build`.
    pub fn of_this_process(build: Build) -> Result<Self, AppFolderError> {
        Self::resolve(build, &Environment::of_this_process())
    }

    /// The application's own folder: the default data folder, the settings file and the agent
    /// server's connection file.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The settings file.
    pub fn settings_file(&self) -> PathBuf {
        self.home.join(SETTINGS_FILE)
    }

    /// Where automatic backups go unless the settings name another folder.
    pub fn backups(&self) -> &Path {
        &self.backups
    }

    /// The data folder: the one the settings chose, else [`AppFolders::home`].
    pub fn data_folder(&self, chosen: Option<&str>) -> PathBuf {
        chosen
            .filter(|folder| !folder.trim().is_empty())
            .map_or_else(|| self.home.clone(), PathBuf::from)
    }
}

/// The platform's application-support folder of the application.
fn application_support(environment: &Environment) -> Result<PathBuf, AppFolderError> {
    let base = match environment.system.as_str() {
        "macos" => environment
            .set("HOME")?
            .join("Library")
            .join("Application Support"),
        "windows" => environment.set("APPDATA")?,
        _ => match environment.set("XDG_DATA_HOME") {
            Ok(data) => data,
            Err(_) => environment.set("HOME")?.join(".local").join("share"),
        },
    };
    Ok(base.join(APPLICATION_NAME))
}

/// The repository root at or above `start`: the folder with the workspace manifest and the
/// application's crate.
fn repository_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| {
            dir.join("Cargo.toml").is_file()
                && dir
                    .join("crates")
                    .join("rg_app")
                    .join("Cargo.toml")
                    .is_file()
        })
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(system: &str, pairs: &'static [(&str, &str)], starts: &[&Path]) -> Environment {
        Environment {
            system: system.to_owned(),
            variable: Box::new(move |name| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
            }),
            starts: starts.iter().map(|start| start.to_path_buf()).collect(),
            temp: PathBuf::from("/tmp"),
        }
    }

    fn release(system: &str, pairs: &'static [(&str, &str)]) -> Result<AppFolders, AppFolderError> {
        AppFolders::resolve(Build::Release, &environment(system, pairs, &[]))
    }

    #[test]
    fn a_release_build_lives_in_the_platforms_support_folder() {
        let mac = release("macos", &[("HOME", "/Users/a")]).unwrap();
        assert_eq!(
            mac.home(),
            Path::new("/Users/a/Library/Application Support/Resume Generator")
        );
        assert_eq!(
            mac.settings_file(),
            Path::new("/Users/a/Library/Application Support/Resume Generator/.settings.json")
        );
        assert_eq!(
            release("windows", &[("APPDATA", "C:\\Roaming")])
                .unwrap()
                .home(),
            PathBuf::from("C:\\Roaming").join("Resume Generator")
        );
        assert_eq!(
            release("linux", &[("HOME", "/home/a")]).unwrap().home(),
            Path::new("/home/a/.local/share/Resume Generator")
        );
        assert_eq!(
            release("linux", &[("HOME", "/home/a"), ("XDG_DATA_HOME", "/data")])
                .unwrap()
                .home(),
            Path::new("/data/Resume Generator")
        );
    }

    #[test]
    fn a_release_build_without_its_variable_names_it() {
        assert_eq!(release("macos", &[]), Err(AppFolderError::Unset("HOME")));
        assert_eq!(
            release("windows", &[("HOME", "/a")]),
            Err(AppFolderError::Unset("APPDATA"))
        );
    }

    #[test]
    fn backups_go_beside_the_support_folder_not_into_it() {
        let folders = release("macos", &[("HOME", "/Users/a")]).unwrap();
        assert_eq!(
            folders.backups(),
            Path::new("/Users/a/Library/Application Support/Resume Generator Backups")
        );
    }

    #[test]
    fn a_development_build_uses_the_repositorys_development_folder() {
        let repo = tempfile::tempdir().unwrap();
        for file in ["Cargo.toml", "crates/rg_app/Cargo.toml"] {
            let path = repo.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
        let executable = repo.path().join("target/debug/resume-generator");
        let folders = AppFolders::resolve(
            Build::Development,
            &environment("macos", &[("HOME", "/Users/a")], &[&executable]),
        )
        .unwrap();
        assert_eq!(folders.home(), repo.path().join(".devdata"));
        assert_eq!(
            folders.settings_file(),
            repo.path().join(".devdata/.settings.json")
        );
        assert_eq!(
            folders.backups(),
            Path::new("/tmp/resume-generator-dev-backups")
        );
    }

    #[test]
    fn a_development_build_outside_a_repository_stays_in_the_temporary_folder() {
        let elsewhere = tempfile::tempdir().unwrap();
        let folders = AppFolders::resolve(
            Build::Development,
            &environment("macos", &[("HOME", "/Users/a")], &[elsewhere.path()]),
        )
        .unwrap();
        assert_eq!(folders.home(), Path::new("/tmp/resume-generator-dev"));
    }

    #[test]
    fn the_data_folder_is_the_chosen_one_or_home() {
        let folders = release("macos", &[("HOME", "/Users/a")]).unwrap();
        assert_eq!(folders.data_folder(None), folders.home());
        assert_eq!(folders.data_folder(Some("  ")), folders.home());
        assert_eq!(
            folders.data_folder(Some("/Volumes/cv")),
            Path::new("/Volumes/cv")
        );
    }
}
