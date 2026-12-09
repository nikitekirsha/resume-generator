//! Installing a verified package: in place when the running copy can be replaced, which then
//! takes a restart; otherwise the package is opened for the person to install.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rg_i18n::{tr, trf};

/// What installing did.
#[derive(Debug)]
pub enum Installed {
    /// The new version takes over once the application quits.
    OnQuit,
    /// The package was opened; these words say what the person does next.
    ByHand(String),
}

/// Why installing failed, worded for the person in the interface language.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InstallError(String);

impl From<std::io::Error> for InstallError {
    fn from(error: std::io::Error) -> Self {
        Self(trf(
            "The new version could not be put in place: {reason}",
            &[("reason", &error)],
        ))
    }
}

impl From<rg_update::UpdateError> for InstallError {
    fn from(error: rg_update::UpdateError) -> Self {
        Self(error.message())
    }
}

/// Installs the package at `package` the way this platform does.
pub fn install(package: &Path) -> Result<Installed, InstallError> {
    let executable = env::current_exe()?;
    if cfg!(target_os = "macos") {
        install_on_mac(package, &executable)
    } else if cfg!(target_os = "windows") {
        install_on_windows(package, &executable)
    } else {
        install_on_linux(package)
    }
}

/// Waits for the application to end, swaps the bundles, puts the old one back if that fails and
/// opens the new one. `$1` is the process id, `$2` the installed bundle, `$3` the new one.
const SWAP_SCRIPT: &str = r#"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
if mv "$2" "$2.old" && mv "$3" "$2"; then
  rm -rf "$2.old"
else
  [ -e "$2.old" ] && [ ! -e "$2" ] && mv "$2.old" "$2"
fi
xattr -dr com.apple.quarantine "$2" 2>/dev/null
open "$2"
"#;

fn install_on_mac(image: &Path, executable: &Path) -> Result<Installed, InstallError> {
    let bundle = executable
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"));
    let Some((bundle, folder)) = bundle.and_then(|bundle| Some((bundle, bundle.parent()?))) else {
        return open_image(image, None);
    };
    if !writable(folder) {
        return open_image(image, None);
    }
    let name = bundle.file_name().unwrap_or_default().to_string_lossy();
    let staging = folder.join(format!(".{name}.update"));
    if let Err(InstallError(reason)) = stage_bundle(image, &staging) {
        return open_image(image, Some(&reason));
    }
    Command::new("/bin/sh")
        .args(["-c", SWAP_SCRIPT, "sh"])
        .arg(std::process::id().to_string())
        .arg(bundle)
        .arg(&staging)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(Installed::OnQuit)
}

/// Copies the application out of the disk image `image` to `staging`.
fn stage_bundle(image: &Path, staging: &Path) -> Result<(), InstallError> {
    let mount = image.with_file_name("mounted");
    fs::create_dir_all(&mount)?;
    succeed(
        Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
            .arg(&mount)
            .arg(image),
    )?;
    let copied = (|| {
        let app = fs::read_dir(&mount)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|extension| extension == "app"))
            .ok_or_else(|| InstallError(tr("no application in it").into_owned()))?;
        if staging.exists() {
            fs::remove_dir_all(staging)?;
        }
        succeed(Command::new("ditto").arg(&app).arg(staging))
    })();
    let _ = Command::new("hdiutil").arg("detach").arg(&mount).output();
    copied
}

fn open_image(image: &Path, failure: Option<&str>) -> Result<Installed, InstallError> {
    succeed(Command::new("open").arg(image))?;
    Ok(Installed::ByHand(match failure {
        None => tr("The disk image was opened. Drag Resume Generator to Applications to update.")
            .into_owned(),
        Some(reason) => trf(
            "The update could not be installed automatically ({reason}). The disk image was opened. Drag Resume Generator to Applications.",
            &[("reason", &reason)],
        ),
    }))
}

fn install_on_windows(installer: &Path, executable: &Path) -> Result<Installed, InstallError> {
    let set_up = executable.with_file_name("unins000.exe").exists();
    if !set_up {
        Command::new("cmd")
            .args(["/c", "start", ""])
            .arg(installer)
            .spawn()?;
        return Ok(Installed::ByHand(
            tr("The installer was opened. This copy is portable and stays as it is; the installer sets up a separate, installed copy.")
                .into_owned(),
        ));
    }
    Command::new(installer)
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/RELAUNCH=1",
        ])
        .spawn()?;
    Ok(Installed::OnQuit)
}

fn install_on_linux(package: &Path) -> Result<Installed, InstallError> {
    make_executable(package)?;
    let folder = package
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    let running = env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|running| running.exists())
        .filter(|running| running.parent().is_some_and(writable));
    let Some(running) = running else {
        let _ = Command::new("xdg-open").arg(&folder).spawn();
        return Ok(Installed::ByHand(trf(
            "The new AppImage is ready in {folder}. Run it, then delete the old one.",
            &[("folder", &folder.display())],
        )));
    };
    let mut replacement = running.clone().into_os_string();
    replacement.push(".update");
    let replacement = PathBuf::from(replacement);
    fs::copy(package, &replacement)?;
    make_executable(&replacement)?;
    fs::rename(&replacement, &running)?;
    let mut relaunch = Command::new(&running);
    for variable in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
        relaunch.env_remove(variable);
    }
    relaunch.spawn()?;
    Ok(Installed::OnQuit)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), InstallError> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the signature of Unix, where setting the mode can fail
fn make_executable(_: &Path) -> Result<(), InstallError> {
    Ok(())
}

/// Whether a file can be created in `folder`.
fn writable(folder: &Path) -> bool {
    let probe = folder.join(".resume-generator-write-test");
    let writable = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    writable
}

/// Runs `command` and fails unless it exits with success.
fn succeed(command: &mut Command) -> Result<(), InstallError> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command.stdin(Stdio::null()).output()?.status;
    if status.success() {
        return Ok(());
    }
    Err(InstallError(trf(
        "{program} exited with {code}",
        &[
            ("program", &program),
            ("code", &status.code().unwrap_or(-1)),
        ],
    )))
}
