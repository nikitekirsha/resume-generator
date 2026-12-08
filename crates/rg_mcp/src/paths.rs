//! Where the app keeps its files and where its stdio bridge is: the same rules as
//! `apps/desktop/lib/app/data_folder.dart`.

use std::path::{Path, PathBuf};

/// The application's folder name inside the platform's application-support folder.
pub const APPLICATION_NAME: &str = "Resume Generator";

/// The name of the folder development builds use at the repository root.
pub const DEVELOPMENT_FOLDER: &str = ".devdata";

/// The name of the stdio bridge's executable without the platform's extension.
pub const BRIDGE_NAME: &str = "resume-generator";

/// The platform's application-support folder of the app. `system` is a value of
/// `std::env::consts::OS`; `variable` reads the environment. `None` when the folder's base is
/// not set.
pub fn support_folder(system: &str, variable: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    let folder = match system {
        "macos" => PathBuf::from(set("HOME")?)
            .join("Library")
            .join("Application Support"),
        "windows" => PathBuf::from(set("APPDATA")?),
        _ => match set("XDG_DATA_HOME") {
            Some(home) => PathBuf::from(home),
            None => PathBuf::from(set("HOME")?).join(".local").join("share"),
        },
    };
    Some(folder.join(APPLICATION_NAME))
}

/// The support folder of this process's platform and environment.
pub fn default_support_folder() -> Option<PathBuf> {
    support_folder(std::env::consts::OS, &|name| std::env::var(name).ok())
}

/// The command an agent runs to reach the app: shown in Settings and written into the agent's
/// configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeCommand {
    /// The absolute path of the `resume-generator` executable.
    pub program: PathBuf,
    /// Its arguments: `mcp`, and in development `--folder <folder>`.
    pub args: Vec<String>,
    /// Whether the executable exists. A development build has none until
    /// `cargo build -p rg_mcp` has run.
    pub exists: bool,
}

impl BridgeCommand {
    /// The command line as one string, quoting what has spaces.
    pub fn line(&self) -> String {
        let quote = |text: &str| {
            if text.contains(' ') {
                format!("\"{text}\"")
            } else {
                text.to_owned()
            }
        };
        std::iter::once(quote(&self.program.display().to_string()))
            .chain(self.args.iter().map(|arg| quote(arg)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The bridge command of an app running from the `AppImage` at `appimage`. An `AppImage`'s
/// executables live in a mount point that changes with every run, so agents run the `AppImage`
/// itself: its `AppRun` hands `mcp` to the bridge.
pub fn appimage_command(appimage: &Path) -> BridgeCommand {
    BridgeCommand {
        program: appimage.to_owned(),
        args: vec!["mcp".to_owned()],
        exists: appimage.is_file(),
    }
}

fn executable_name() -> String {
    if cfg!(windows) {
        format!("{BRIDGE_NAME}.exe")
    } else {
        BRIDGE_NAME.to_owned()
    }
}

/// The bridge command for the app whose executable is `app_executable`. The bridge sits next to
/// the app's executable when it is packaged. A development build (`development` with the
/// folder that holds its data) has the cargo target instead: the repository above the
/// executable or `search_from` holds `core/target/debug/`. Without either there is no
/// command (`None`).
pub fn bridge_command(
    app_executable: &Path,
    development: Option<&Path>,
    search_from: &Path,
) -> Option<BridgeCommand> {
    let name = executable_name();
    let beside = app_executable.parent().map(|dir| dir.join(&name));
    if let Some(program) = beside.filter(|path| path.is_file()) {
        return Some(BridgeCommand {
            program,
            args: development_args(development),
            exists: true,
        });
    }
    let folder = development?;
    let root = [app_executable, search_from]
        .into_iter()
        .find_map(repository_root)?;
    let program = root.join("core").join("target").join("debug").join(name);
    Some(BridgeCommand {
        exists: program.is_file(),
        program,
        args: development_args(Some(folder)),
    })
}

fn development_args(folder: Option<&Path>) -> Vec<String> {
    let mut args = vec!["mcp".to_owned()];
    if let Some(folder) = folder {
        args.push("--folder".to_owned());
        args.push(folder.display().to_string());
    }
    args
}

/// The repository root at or above `start`: the folder with `core/Cargo.toml` and
/// `apps/desktop/pubspec.yaml`.
fn repository_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find_map(|dir| {
        (dir.join("core").join("Cargo.toml").is_file()
            && dir
                .join("apps")
                .join("desktop")
                .join("pubspec.yaml")
                .is_file())
        .then(|| dir.to_path_buf())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn the_support_folder_follows_the_platform() {
        assert_eq!(
            support_folder("macos", &env(&[("HOME", "/Users/a")])),
            Some(PathBuf::from(
                "/Users/a/Library/Application Support/Resume Generator"
            ))
        );
        assert_eq!(
            support_folder("windows", &env(&[("APPDATA", "C:\\Roaming")])),
            Some(PathBuf::from("C:\\Roaming").join("Resume Generator"))
        );
        assert_eq!(
            support_folder("linux", &env(&[("HOME", "/home/a")])),
            Some(PathBuf::from("/home/a/.local/share/Resume Generator"))
        );
        assert_eq!(
            support_folder(
                "linux",
                &env(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "/data")])
            ),
            Some(PathBuf::from("/data/Resume Generator"))
        );
        assert_eq!(support_folder("macos", &env(&[])), None);
    }

    #[test]
    fn a_packaged_bridge_sits_next_to_the_app_executable() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("resume_generator");
        let bridge = dir.path().join(executable_name());
        std::fs::write(&bridge, b"").unwrap();
        let command = bridge_command(&app, None, dir.path()).unwrap();
        assert_eq!(command.program, bridge);
        assert_eq!(command.args, vec!["mcp"]);
        assert!(command.exists);
    }

    #[test]
    fn a_bridge_in_a_macos_bundle_is_found_from_the_app_executable() {
        let dir = tempfile::tempdir().unwrap();
        let macos = dir
            .path()
            .join("Resume Generator.app")
            .join("Contents")
            .join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("Resume Generator"), b"").unwrap();
        std::fs::write(macos.join(executable_name()), b"").unwrap();
        let command = bridge_command(&macos.join("Resume Generator"), None, dir.path()).unwrap();
        assert_eq!(command.program, macos.join(executable_name()));
        assert_eq!(command.args, vec!["mcp"]);
        assert!(command.exists);
        assert_eq!(
            command.line(),
            format!("\"{}\" mcp", macos.join(executable_name()).display())
        );
    }

    #[test]
    fn an_appimage_is_the_command_itself() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("Resume Generator.AppImage");
        assert!(!appimage_command(&image).exists);
        std::fs::write(&image, b"").unwrap();
        let command = appimage_command(&image);
        assert!(command.exists);
        assert_eq!(command.args, vec!["mcp"]);
        assert_eq!(command.line(), format!("\"{}\" mcp", image.display()));
    }

    #[test]
    fn a_packaged_app_without_its_bridge_has_no_command() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Resume Generator.app/Contents/MacOS/app");
        assert_eq!(bridge_command(&app, None, dir.path()), None);
    }

    #[test]
    fn a_development_build_points_at_the_cargo_target_and_names_its_folder() {
        let repo = tempfile::tempdir().unwrap();
        for file in ["core/Cargo.toml", "apps/desktop/pubspec.yaml"] {
            let path = repo.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
        let app = repo.path().join("apps/desktop/build/macos/Debug/app");
        let data = repo.path().join(".devdata");
        let command = bridge_command(&app, Some(&data), repo.path()).unwrap();
        assert_eq!(
            command.program,
            repo.path()
                .join("core/target/debug")
                .join(executable_name())
        );
        assert!(!command.exists);
        assert_eq!(
            command.args,
            vec![
                "mcp".to_owned(),
                "--folder".to_owned(),
                data.display().to_string()
            ]
        );
    }

    #[test]
    fn without_a_bridge_or_a_repository_there_is_no_command() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            bridge_command(&dir.path().join("app"), None, dir.path()),
            None
        );
        assert_eq!(
            bridge_command(&dir.path().join("app"), Some(dir.path()), dir.path()),
            None
        );
    }

    #[test]
    fn a_command_line_quotes_what_has_spaces() {
        let command = BridgeCommand {
            program: PathBuf::from("/Applications/Resume Generator.app/rg"),
            args: vec!["mcp".to_owned()],
            exists: true,
        };
        assert_eq!(
            command.line(),
            "\"/Applications/Resume Generator.app/rg\" mcp"
        );
    }
}
