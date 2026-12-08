//! The command an agent runs to reach the app: the app's own executable with `mcp`.

use std::path::{Path, PathBuf};

/// The subcommand of the app's executable that runs the stdio bridge.
pub const SUBCOMMAND: &str = "mcp";

/// The name agents register the bridge under.
pub const SERVER_NAME: &str = "resume-generator";

/// The command line shown in Settings and written into an agent's configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeCommand {
    /// The absolute path of the program to run.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
}

impl BridgeCommand {
    /// The bridge of the app running as `executable`. An app started from an `AppImage` runs from
    /// a mount point that changes with every run, so agents run the `AppImage` itself, whose
    /// `AppRun` hands the arguments to the executable inside.
    pub fn new(executable: &Path, appimage: Option<&Path>) -> Self {
        Self {
            program: appimage.unwrap_or(executable).to_path_buf(),
            args: vec![SUBCOMMAND.to_owned()],
        }
    }

    /// The bridge of this process: its executable, or the `AppImage` it was started from.
    pub fn of_this_process() -> std::io::Result<Self> {
        let appimage = std::env::var_os("APPIMAGE")
            .filter(|image| !image.is_empty())
            .map(PathBuf::from);
        Ok(Self::new(&std::env::current_exe()?, appimage.as_deref()))
    }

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

    /// The command that adds the bridge to Claude Code.
    pub fn claude_code_setup(&self) -> String {
        format!("claude mcp add {SERVER_NAME} -- {}", self.line())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bridge_is_the_apps_own_executable_with_mcp() {
        let app = Path::new("/Applications/Resume Generator.app/Contents/MacOS/resume-generator");
        let command = BridgeCommand::new(app, None);
        assert_eq!(command.program, app);
        assert_eq!(command.args, vec!["mcp"]);
    }

    #[test]
    fn an_appimage_is_run_instead_of_its_mounted_executable() {
        let image = Path::new("/home/a/Resume Generator.AppImage");
        let command = BridgeCommand::new(Path::new("/tmp/.mount_x/usr/bin/app"), Some(image));
        assert_eq!(command.program, image);
        assert_eq!(command.line(), format!("\"{}\" mcp", image.display()));
    }

    #[test]
    fn a_command_line_quotes_what_has_spaces() {
        let command = BridgeCommand::new(Path::new("/Applications/Resume Generator.app/rg"), None);
        assert_eq!(
            command.line(),
            "\"/Applications/Resume Generator.app/rg\" mcp"
        );
        let plain = BridgeCommand::new(Path::new("/usr/bin/resume-generator"), None);
        assert_eq!(plain.line(), "/usr/bin/resume-generator mcp");
    }

    #[test]
    fn claude_code_adds_the_bridge_under_the_apps_name() {
        let command = BridgeCommand::new(Path::new("/usr/bin/resume-generator"), None);
        assert_eq!(
            command.claude_code_setup(),
            "claude mcp add resume-generator -- /usr/bin/resume-generator mcp"
        );
    }
}
