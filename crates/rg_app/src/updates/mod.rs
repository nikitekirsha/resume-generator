//! Updates: a check a day and on request, the download of a newer version with its checksum,
//! and installing it on restart. Settings → General shows where this stands; a newer version
//! also shows as a notice in the window.

mod github;
mod install;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, Global, IntoElement as _,
    ParentElement as _, Styled as _, Task,
};
use rg_i18n::{tr, trf};
use rg_update::{Checked, Platform, ReleaseSource, UpdateCheck, UpdateOffer, VerifiedPackage};

use crate::data::AppData;
pub use github::GithubReleases;
pub use install::{InstallError, Installed};

/// The running version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How often the download's progress is shown again.
const PROGRESS_TICK: Duration = Duration::from_millis(200);
/// The folder in the application's own folder that a download goes to; hidden, so that the
/// library and its backups leave it out when the application's folder is the data folder.
const DOWNLOAD_FOLDER: &str = ".update";

/// Where an update stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    /// No check since the application started.
    Idle,
    /// A check runs.
    Checking,
    /// The running version is the latest.
    UpToDate,
    /// The repository has no release yet.
    NoReleases,
    /// A newer version can be downloaded.
    Available(UpdateOffer),
    /// The newer version downloads; `received` bytes so far.
    Downloading {
        /// What downloads.
        offer: UpdateOffer,
        /// Bytes received.
        received: u64,
    },
    /// The newer version was downloaded and verified.
    Ready {
        /// What was downloaded.
        offer: UpdateOffer,
        /// The verified package.
        package: VerifiedPackage,
    },
    /// The package is being installed.
    Installing(UpdateOffer),
    /// The package was opened for the person to install; what they do next.
    InstallByHand(String),
    /// A step failed.
    Failed {
        /// What failed, as a title.
        summary: String,
        /// Why.
        reason: String,
        /// The newer version, when the failure came after finding it.
        offer: Option<UpdateOffer>,
    },
}

/// The application's updates.
pub struct Updates {
    state: UpdateState,
    source: Option<Arc<dyn ReleaseSource>>,
    platform: Option<Platform>,
    folder: PathBuf,
    /// The version whose notice was closed.
    dismissed: Option<String>,
    work: Task<()>,
}

struct UpdatesHandle(Entity<Updates>);

impl Global for UpdatesHandle {}

impl Updates {
    /// Sets up updates from the repository this build names, when it names one.
    pub fn init(cx: &mut App) {
        let source = GithubReleases::of_this_build()
            .map(|source| Arc::new(source) as Arc<dyn ReleaseSource>);
        let folder = cx.global::<AppData>().home().join(DOWNLOAD_FOLDER);
        // Nothing is pending at the start: a download of an earlier run is installed or no
        // longer wanted, and only takes space.
        remove_download(&folder);
        let updates = cx.new(|_| Self {
            state: UpdateState::Idle,
            source,
            platform: Platform::from_system(std::env::consts::OS),
            folder,
            dismissed: None,
            work: Task::ready(()),
        });
        cx.set_global(UpdatesHandle(updates));
    }

    /// The application's updates.
    pub fn of(cx: &App) -> Entity<Self> {
        cx.global::<UpdatesHandle>().0.clone()
    }

    /// Reads releases from `source` from now on, and downloads into `folder`.
    pub fn use_source(source: Arc<dyn ReleaseSource>, folder: PathBuf, cx: &mut App) {
        Self::of(cx).update(cx, |updates, cx| {
            updates.source = Some(source);
            updates.folder = folder;
            updates.state = UpdateState::Idle;
            cx.notify();
        });
    }

    /// Where the update stands.
    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    /// Whether this build checks for updates at all.
    pub fn checks(&self) -> bool {
        self.source.is_some() && self.platform.is_some()
    }

    fn busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing(_)
        )
    }

    /// Checks when the last check is a day old or there was none.
    pub fn check_if_due(&mut self, cx: &mut Context<Self>) {
        let data = cx.global::<AppData>();
        let due = data.settings().updates.check_due(data.workspace().now());
        if due && self.state == UpdateState::Idle {
            self.check_now(cx);
        }
    }

    /// Asks for the latest release.
    pub fn check_now(&mut self, cx: &mut Context<Self>) {
        let (Some(source), Some(platform)) = (self.source.clone(), self.platform) else {
            return;
        };
        if self.busy() {
            return;
        }
        self.state = UpdateState::Checking;
        cx.notify();
        let checked = cx
            .background_spawn(async move { rg_update::check_source(&*source, VERSION, platform) });
        self.work = cx.spawn(async move |this, cx| {
            let checked = checked.await;
            let _ = this.update(cx, |updates, cx| updates.checked(checked, cx));
        });
    }

    fn checked(
        &mut self,
        checked: Result<Checked, rg_update::UpdateError>,
        cx: &mut Context<Self>,
    ) {
        self.state = match checked {
            Ok(checked) => {
                let data = cx.global::<AppData>();
                let now = data.workspace().now();
                // A check that cannot be recorded is made again at the next start.
                let _ = data.change_settings(|settings| settings.updates.last_checked = Some(now));
                match checked {
                    Checked::NoReleases => UpdateState::NoReleases,
                    Checked::Release(UpdateCheck::UpToDate { .. }) => UpdateState::UpToDate,
                    Checked::Release(UpdateCheck::Available(offer)) => {
                        UpdateState::Available(offer)
                    }
                }
            }
            Err(error) => UpdateState::Failed {
                summary: tr("Couldn't check for updates").into_owned(),
                reason: error.message(),
                offer: None,
            },
        };
        cx.notify();
    }

    /// Downloads and verifies the newer version found.
    pub fn download(&mut self, cx: &mut Context<Self>) {
        let offer = match &self.state {
            UpdateState::Available(offer)
            | UpdateState::Failed {
                offer: Some(offer), ..
            } => offer.clone(),
            _ => return,
        };
        let Some(source) = self.source.clone() else {
            return;
        };
        self.state = UpdateState::Downloading {
            offer: offer.clone(),
            received: 0,
        };
        cx.notify();
        let received = Arc::new(AtomicU64::new(0));
        let folder = self.folder.clone();
        let downloaded = cx.background_spawn({
            let (offer, received) = (offer.clone(), Arc::clone(&received));
            async move {
                // An earlier download is never reused: the folder is made anew and the package
                // verified from scratch.
                rg_update::download_offer(&*source, &offer, &folder, &mut |bytes| {
                    received.store(bytes, Ordering::Relaxed);
                })
            }
        });
        self.work = cx.spawn(async move |this, cx| {
            let progress = {
                let received = Arc::clone(&received);
                let this = this.clone();
                let cx = cx.clone();
                async move {
                    loop {
                        cx.background_executor().timer(PROGRESS_TICK).await;
                        let bytes = received.load(Ordering::Relaxed);
                        let shown = this.update(&mut cx.clone(), |updates, cx| {
                            if let UpdateState::Downloading { received, .. } = &mut updates.state {
                                *received = bytes;
                                cx.notify();
                            }
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                }
            };
            let progress = cx.foreground_executor().spawn(progress);
            let downloaded = downloaded.await;
            drop(progress);
            let _ = this.update(cx, |updates, cx| updates.downloaded(offer, downloaded, cx));
        });
    }

    fn downloaded(
        &mut self,
        offer: UpdateOffer,
        downloaded: Result<VerifiedPackage, rg_update::UpdateError>,
        cx: &mut Context<Self>,
    ) {
        self.state = match downloaded {
            Ok(package) => UpdateState::Ready { offer, package },
            Err(error) => {
                let version = offer.version.clone();
                let (summary, reason) = match &error {
                    rg_update::UpdateError::Mismatch(_) | rg_update::UpdateError::NotListed(_) => (
                        trf(
                            "Version {version} was not installed",
                            &[("version", &version)],
                        ),
                        trf(
                            "{reason} The download was deleted.",
                            &[("reason", &error.message())],
                        ),
                    ),
                    rg_update::UpdateError::Io { .. } => (
                        trf("Couldn't save version {version}", &[("version", &version)]),
                        error.message(),
                    ),
                    _ => (
                        trf(
                            "Couldn't download version {version}",
                            &[("version", &version)],
                        ),
                        error.message(),
                    ),
                };
                UpdateState::Failed {
                    summary,
                    reason,
                    offer: Some(offer),
                }
            }
        };
        cx.notify();
    }

    /// Installs the downloaded version and quits, so that it starts in place of this one.
    pub fn install_and_restart(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Ready { offer, package } = &self.state else {
            return;
        };
        let (offer, package) = (offer.clone(), package.clone());
        self.state = UpdateState::Installing(offer.clone());
        cx.notify();
        let installed = cx.background_spawn(async move {
            // The package waited in its folder since the download: it is installed only as it
            // was verified.
            package.verify_again()?;
            install::install(&package.path)
        });
        self.work = cx.spawn(async move |this, cx| {
            let installed = installed.await;
            let _ = this.update(cx, |updates, cx| match installed {
                Ok(Installed::OnQuit) => {
                    // The Windows installer runs from the download as the application quits;
                    // the next start removes it there.
                    if !cfg!(target_os = "windows") {
                        remove_download(&updates.folder);
                    }
                    cx.quit();
                }
                Ok(Installed::ByHand(instructions)) => {
                    updates.state = UpdateState::InstallByHand(instructions);
                    cx.notify();
                }
                Err(error) => {
                    updates.state = UpdateState::Failed {
                        summary: trf(
                            "Couldn't install version {version}",
                            &[("version", &offer.version)],
                        ),
                        reason: error.to_string(),
                        offer: Some(offer),
                    };
                    cx.notify();
                }
            });
        });
    }

    /// Does what the button of the Updates card offers.
    pub fn act(&mut self, cx: &mut Context<Self>) {
        match self.state {
            UpdateState::Available(_) | UpdateState::Failed { offer: Some(_), .. } => {
                self.download(cx);
            }
            UpdateState::Ready { .. } => self.install_and_restart(cx),
            _ => self.check_now(cx),
        }
    }

    /// The version a notice tells about in the window: one found or downloaded whose notice
    /// was not closed.
    fn noticed(&self) -> Option<&UpdateOffer> {
        let (UpdateState::Available(offer) | UpdateState::Ready { offer, .. }) = &self.state else {
            return None;
        };
        (self.dismissed.as_ref() != Some(&offer.version)).then_some(offer)
    }
}

/// The line under "Resume Generator 0.5.2" in Settings: when the last check ran, or where the
/// update stands.
pub fn state_text(state: &UpdateState, cx: &App) -> String {
    let data = cx.global::<AppData>();
    let now = data.workspace().now();
    let zone = jiff::tz::TimeZone::system();
    let when = data
        .settings()
        .updates
        .last_checked
        .map(|checked| rg_session::checked_when(checked, now, &zone));
    match (state, when) {
        (UpdateState::Idle, None) => tr("Not checked yet.").into_owned(),
        (UpdateState::Idle, Some(when)) => trf("Last checked {when}.", &[("when", &when)]),
        (UpdateState::Checking, _) => tr("Checking for updates...").into_owned(),
        (UpdateState::UpToDate, when) => trf(
            "You are up to date. Checked {when}.",
            &[("when", &when.unwrap_or_default())],
        ),
        (UpdateState::NoReleases, when) => trf(
            "No releases found. Checked {when}.",
            &[("when", &when.unwrap_or_default())],
        ),
        (UpdateState::Available(offer), _) => trf(
            "Version {version} is available",
            &[("version", &offer.version)],
        ),
        (UpdateState::Downloading { offer, received }, _) => match percent(*received, offer) {
            Some(percent) => trf(
                "Downloading version {version}... {percent}%",
                &[("version", &offer.version), ("percent", &percent)],
            ),
            None => trf(
                "Downloading version {version}...",
                &[("version", &offer.version)],
            ),
        },
        (UpdateState::Ready { offer, .. }, _) => trf(
            "Version {version} is ready to install.",
            &[("version", &offer.version)],
        ),
        (UpdateState::Installing(offer), _) => trf(
            "Installing version {version}...",
            &[("version", &offer.version)],
        ),
        (UpdateState::InstallByHand(instructions), _) => instructions.clone(),
        (
            UpdateState::Failed {
                summary, reason, ..
            },
            _,
        ) => format!("{summary}. {reason}"),
    }
}

/// Removes the download folder, unless the running application is in it: the new Linux image
/// the person was told to run from there.
fn remove_download(folder: &Path) {
    let running = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    if running.is_some_and(|running| running.starts_with(folder)) {
        return;
    }
    // A folder that cannot be removed now is removed at a later start, or replaced by the next
    // download.
    let _ = std::fs::remove_dir_all(folder);
}

/// How much of the package arrived, when its size is known.
fn percent(received: u64, offer: &UpdateOffer) -> Option<u64> {
    let total = offer.package.size;
    (total > 0).then(|| (received.min(total) * 100) / total)
}

/// The Updates card's button: what it says and whether it is the primary action; `None` while
/// a step runs.
pub fn action_label(state: &UpdateState) -> Option<(String, bool)> {
    match state {
        UpdateState::Idle
        | UpdateState::UpToDate
        | UpdateState::NoReleases
        | UpdateState::InstallByHand(_) => Some((tr("Check now").into_owned(), false)),
        UpdateState::Available(_) => Some((tr("Download").into_owned(), true)),
        UpdateState::Ready { .. } => Some((tr("Restart to update").into_owned(), true)),
        UpdateState::Failed { .. } => Some((tr("Try again").into_owned(), false)),
        UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing(_) => {
            None
        }
    }
}

/// The notice of a newer version under the window's title bar, until it is closed: download it,
/// or restart into it once it is downloaded.
pub fn notice(cx: &App) -> Option<AnyElement> {
    let updates = Updates::of(cx);
    let read = updates.read(cx);
    let offer = read.noticed()?;
    let ready = matches!(read.state, UpdateState::Ready { .. });
    let version = offer.version.clone();
    let (text, label) = if ready {
        (
            trf("Version {version} is ready.", &[("version", &version)]),
            tr("Restart to update"),
        )
    } else {
        (
            trf("Version {version} is available.", &[("version", &version)]),
            tr("Download"),
        )
    };
    let act = Button::new("update-notice-action")
        .outline()
        .small()
        .label(label)
        .on_click({
            let updates = updates.clone();
            move |_, _, cx| updates.update(cx, Updates::act)
        });
    let close = Button::new("update-notice-close")
        .ghost()
        .small()
        .icon(IconName::X)
        .tooltip(tr("Close"))
        .on_click(move |_, _, cx| {
            updates.update(cx, |updates, cx| {
                updates.dismissed = Some(version.clone());
                cx.notify();
            });
        });
    Some(
        h_flex()
            .w_full()
            .relative()
            .child(Alert::info("update-notice", text).small().banner())
            .child(
                h_flex()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_3()
                    .items_center()
                    .gap_1()
                    .child(act)
                    .child(close),
            )
            .into_any_element(),
    )
}
