//! The installation of an update: its download, its installation and the
//! return to the previous version, followed by the interface through the
//! state of the `Updater` (`docs/roadmaps/UPDATE.md`, decisions 2 and 6).
//!
//! The steps, each a phase of `InstallPhase`: `download` (written into the
//! update folder, its digest checked), `install` (copy of the database, the
//! executable replaced, the old one kept), then the restart of Prisme, which
//! `restart.rs` does once the web server has let go of its port. A
//! revert goes the other way (`revert`).
//!
//! An installation never starts by itself on a busy Prisme: statements
//! running, transactions open and exports running (`Activity`) are waited
//! for, or confirmed by the user (`force`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;

use serde::Serialize;
use ts_rs::TS;

use super::activity::Busy;
use super::platform::{self, InstallBlock};
use super::restart::RestartPlan;
use super::version::Version;
use super::{Updater, download, files};
use crate::api::AppState;

/// Time between two looks at the work in progress, while an automatic
/// installation waits for it to end.
const CALM_POLL: Duration = Duration::from_secs(10);

/// Time between two looks at a download, while an automatic installation
/// waits for it.
const DOWNLOAD_POLL: Duration = Duration::from_secs(1);

/// Where the installation of an update stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum InstallPhase {
    /// Nothing started.
    #[default]
    Idle,
    /// The executable is arriving.
    Downloading,
    /// The executable is downloaded and checked: it can be installed.
    Ready,
    /// The files are being replaced.
    Installing,
    /// The new executable is in place, Prisme restarts.
    Restarting,
    /// The last step failed (`InstallInfo::error`).
    Failed,
}

/// State of the installation, kept by the `Updater`.
#[derive(Default)]
pub(crate) struct Install {
    /// Where it stands.
    pub phase: InstallPhase,
    /// The version it concerns.
    pub version: Option<Version>,
    /// Bytes downloaded.
    pub received: u64,
    /// Bytes to download.
    pub total: u64,
    /// Why the last step failed, in English.
    pub error: String,
    /// The executable downloaded, once it is checked.
    pub file: Option<PathBuf>,
    /// Is an automatic installation waiting for the work in progress to end?
    pub waiting: bool,
}

/// The installation, as the interface reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct InstallInfo {
    /// Where it stands.
    pub phase: InstallPhase,
    /// The version it concerns (`0.21.0`), empty if none.
    pub version: String,
    /// Bytes downloaded.
    pub received: u64,
    /// Bytes to download.
    pub total: u64,
    /// Why the last step failed, in English, empty otherwise.
    pub error: String,
    /// Is an automatic installation waiting for the work in progress to end?
    pub waiting: bool,
    /// The work in progress an installation would cut.
    pub busy: Busy,
    /// Why this Prisme cannot install an update by itself, `None` if it can.
    pub block: Option<InstallBlock>,
    /// Can the version before the last installation be put back?
    pub can_revert: bool,
}

impl Updater {
    /// The installation, with the `exports` the registry counts.
    pub(crate) fn install_info(&self, exports: u32) -> InstallInfo {
        let install = self
            .install
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        InstallInfo {
            phase: install.phase,
            version: install
                .version
                .map(|version| version.to_string())
                .unwrap_or_default(),
            received: install.received,
            total: install.total,
            error: install.error.clone(),
            waiting: install.waiting,
            busy: self.activity.busy(exports),
            block: self.block(),
            can_revert: self.can_revert(),
        }
    }

    /// Why this Prisme cannot install an update, looked up once.
    pub(crate) fn block(&self) -> Option<InstallBlock> {
        *self.block.get_or_init(platform::install_block)
    }

    /// Can the version before the last installation be put back? It needs
    /// that executable and the copy of the database made with it, and an
    /// installation that is allowed.
    fn can_revert(&self) -> bool {
        self.block().is_none()
            && platform::executable()
                .is_ok_and(|executable| files::can_revert(&executable, &self.folder))
    }

    /// Records a change of the installation.
    fn set_install(&self, change: impl FnOnce(&mut Install)) {
        let mut install = self
            .install
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        change(&mut install);
    }

    /// Records the failure of a step.
    fn fail(&self, error: &str) {
        tracing::error!("update: {error}");
        self.set_install(|install| {
            install.phase = InstallPhase::Failed;
            install.error = error.to_string();
            install.waiting = false;
        });
    }
}

/// Starts the download of the newest version, if one can be installed and
/// none is under way or ready. Returns at once, the download goes on in a
/// task of its own.
pub(crate) fn start_download(state: &AppState) {
    let updates = Arc::clone(&state.updates);
    let Some(release) = updates.installable() else {
        return;
    };
    let (Some(executable), Some(checksums)) = (release.executable(), release.checksums()) else {
        return;
    };
    let (executable, checksums) = (executable.clone(), checksums.clone());
    let version = release.version;
    let mut started = false;
    updates.set_install(|install| {
        let busy = matches!(
            install.phase,
            InstallPhase::Downloading | InstallPhase::Installing | InstallPhase::Restarting
        );
        let ready = install.phase == InstallPhase::Ready && install.version == Some(version);
        if !busy && !ready {
            *install = Install {
                phase: InstallPhase::Downloading,
                version: Some(version),
                total: executable.size,
                ..Install::default()
            };
            started = true;
        }
    });
    if !started {
        return;
    }
    tokio::spawn(async move {
        let folder = download::folder_of(&updates.folder, version);
        let progress = Arc::clone(&updates);
        let outcome = download::download(&executable, &checksums, &folder, move |received, _| {
            progress.set_install(|install| install.received = received);
        })
        .await;
        match outcome {
            Ok(file) => updates.set_install(|install| {
                install.phase = InstallPhase::Ready;
                install.file = Some(file);
            }),
            Err(error) => updates.fail(&error.to_string()),
        }
    });
}

/// Installs the version downloaded, if one is ready. A Prisme that is busy
/// waits for the user to confirm (`force`). Returns at once, the files are
/// replaced in a task of its own.
pub(crate) fn start_install(state: &AppState, force: bool) {
    let updates = Arc::clone(&state.updates);
    if !force
        && !updates
            .activity
            .busy(state.exports.running_count())
            .is_idle()
    {
        return;
    }
    let mut file = None;
    updates.set_install(|install| {
        if install.phase == InstallPhase::Ready {
            file = install.file.clone();
            install.phase = InstallPhase::Installing;
            install.waiting = false;
        }
    });
    let Some(file) = file else {
        return;
    };
    let database = state.database();
    tokio::spawn(async move {
        let folder = updates.folder.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let executable =
                platform::executable().map_err(files::io_error("locating the executable"))?;
            replace(&database, &folder, &executable, &file)?;
            Ok::<_, files::FilesError>(executable)
        })
        .await;
        match outcome {
            Ok(Ok(executable)) => {
                updates.set_install(|install| install.phase = InstallPhase::Restarting);
                updates.request_restart(RestartPlan::after_install(executable));
            }
            Ok(Err(error)) => updates.fail(&error.to_string()),
            Err(error) => updates.fail(&error.to_string()),
        }
    });
}

/// Copies the internal database, then puts the executable `file` in place of
/// `executable`, the running one.
fn replace(
    database: &Mutex<Connection>,
    updates: &Path,
    executable: &Path,
    file: &Path,
) -> Result<(), files::FilesError> {
    {
        let database = database.lock().unwrap_or_else(|error| error.into_inner());
        files::backup_database(&database, &files::previous_folder(updates))?;
    }
    files::install_executable(executable, file)
}

/// Puts the version before the last installation back and restarts Prisme
/// on it. Does nothing where it cannot be done (`InstallInfo::can_revert`).
pub(crate) fn start_revert(state: &AppState) {
    let updates = &state.updates;
    if !updates.can_revert() {
        return;
    }
    let mut started = false;
    updates.set_install(|install| {
        let busy = matches!(
            install.phase,
            InstallPhase::Downloading | InstallPhase::Installing | InstallPhase::Restarting
        );
        if !busy {
            *install = Install {
                phase: InstallPhase::Installing,
                ..Install::default()
            };
            started = true;
        }
    });
    if !started {
        return;
    }
    let outcome = platform::executable()
        .map_err(files::io_error("locating the executable"))
        .and_then(|executable| files::revert_executable(&executable).map(|()| executable));
    match outcome {
        Ok(executable) => {
            updates.set_install(|install| install.phase = InstallPhase::Restarting);
            updates.request_restart(RestartPlan::after_revert(executable));
        }
        Err(error) => updates.fail(&error.to_string()),
    }
}

/// Waits for the work in progress to end, then installs the version
/// downloaded: the automatic installation. Only one waits at a time.
pub(crate) async fn install_when_calm(state: AppState) {
    let mut first = false;
    state.updates.set_install(|install| {
        let coming = matches!(
            install.phase,
            InstallPhase::Downloading | InstallPhase::Ready
        );
        if coming && !install.waiting {
            install.waiting = true;
            first = true;
        }
    });
    if !first {
        return;
    }
    loop {
        let (phase, waiting) = {
            let install = state
                .updates
                .install
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            (install.phase, install.waiting)
        };
        if !waiting {
            return;
        }
        match phase {
            InstallPhase::Downloading => tokio::time::sleep(DOWNLOAD_POLL).await,
            InstallPhase::Ready => {
                let busy = state.updates.activity.busy(state.exports.running_count());
                if busy.is_idle() {
                    start_install(&state, false);
                    return;
                }
                tokio::time::sleep(CALM_POLL).await;
            }
            // Failed, or already installing: nothing left to wait for.
            _ => {
                state.updates.set_install(|install| install.waiting = false);
                return;
            }
        }
    }
}

impl Updater {
    /// Asks `main` to restart Prisme with `plan`, once the web server has let
    /// go of its port.
    pub(crate) fn request_restart(&self, plan: RestartPlan) {
        *self
            .restart_plan
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(plan);
        self.restart.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::routing::get;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::api::{AppState, Folders};
    use crate::master_key::MasterKey;
    use crate::store;
    use crate::updater::github::{self, Asset, PLATFORM, Release};

    /// Content of the fake executable that is downloaded.
    const CONTENT: &[u8] = b"the next Prisme";

    /// A state whose update folder is `folder`.
    fn state_in(folder: &Path) -> AppState {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        AppState::new(db, MasterKey::generate(), user_id, Folders::of(folder))
    }

    /// Serves `CONTENT` and its digests (`digest` as the digest of the file)
    /// and returns the release of version 99.0.0 that attaches them, `None`
    /// where Prisme cannot install an update (no executable for the platform,
    /// container, read-only folder).
    async fn publish(state: &AppState, digest: &str) -> Option<Release> {
        let platform = PLATFORM?;
        state.updates.block().is_none().then_some(())?;
        let name = format!("prisme-v99.0.0-{platform}");
        let sums = format!("{digest}  {name}\n");
        let app = Router::new()
            .route("/exe", get(|| async { CONTENT }))
            .route("/sums", get(move || async move { sums }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        let release = Release {
            version: Version::parse("99.0.0").unwrap(),
            published_at: String::new(),
            notes: String::new(),
            assets: vec![
                Asset {
                    name,
                    size: CONTENT.len() as u64,
                    url: format!("http://{address}/exe"),
                },
                Asset {
                    name: github::CHECKSUMS_NAME.to_string(),
                    size: 0,
                    url: format!("http://{address}/sums"),
                },
            ],
        };
        state.updates.record(Ok(vec![release.clone()]));
        Some(release)
    }

    /// Waits until the phase of the installation is `phase`.
    async fn wait_for(state: &AppState, phase: InstallPhase) {
        for _ in 0..100 {
            if state.updates.install_info(0).phase == phase {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the installation never reached {phase:?}");
    }

    #[tokio::test]
    async fn downloads_the_newer_version_and_keeps_it_ready() {
        let folder = tempfile::tempdir().unwrap();
        let state = state_in(folder.path());
        let digest = files_digest();
        let Some(_) = publish(&state, &digest).await else {
            return;
        };
        start_download(&state);
        assert_eq!(
            state.updates.install_info(0).phase,
            InstallPhase::Downloading
        );
        wait_for(&state, InstallPhase::Ready).await;
        let info = state.updates.install_info(0);
        assert_eq!(info.version, "99.0.0");
        assert_eq!(info.received, CONTENT.len() as u64);
        let file = state.updates.install.lock().unwrap().file.clone().unwrap();
        assert_eq!(std::fs::read(file).unwrap(), CONTENT);
        // A second request changes nothing.
        start_download(&state);
        assert_eq!(state.updates.install_info(0).phase, InstallPhase::Ready);
    }

    /// SHA-256 of `CONTENT`, in hexadecimal.
    fn files_digest() -> String {
        Sha256::digest(CONTENT)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[tokio::test]
    async fn fails_the_download_of_a_file_that_does_not_match_its_digest() {
        let folder = tempfile::tempdir().unwrap();
        let state = state_in(folder.path());
        let Some(_) = publish(&state, &"0".repeat(64)).await else {
            return;
        };
        start_download(&state);
        wait_for(&state, InstallPhase::Failed).await;
        let info = state.updates.install_info(0);
        assert!(info.error.contains("digest"), "{}", info.error);
        assert!(state.updates.install.lock().unwrap().file.is_none());
    }

    #[tokio::test]
    async fn waits_for_the_work_in_progress_unless_told_to_go_on() {
        let folder = tempfile::tempdir().unwrap();
        let state = state_in(folder.path());
        let digest = files_digest();
        let Some(_) = publish(&state, &digest).await else {
            return;
        };
        start_download(&state);
        wait_for(&state, InstallPhase::Ready).await;
        // A statement is running: the installation does not start by itself.
        let running = state.updates.activity.statement();
        assert_eq!(state.updates.install_info(0).busy.statements, 1);
        start_install(&state, false);
        assert_eq!(state.updates.install_info(0).phase, InstallPhase::Ready);
        drop(running);
    }

    #[test]
    fn copies_the_database_then_replaces_the_executable() {
        let folder = tempfile::tempdir().unwrap();
        let executable = folder.path().join("prisme");
        std::fs::write(&executable, "old").unwrap();
        let file = folder.path().join("downloaded");
        std::fs::write(&file, "new").unwrap();
        let updates = folder.path().join("updates");
        let database = Mutex::new(store::open_in_memory());
        replace(&database, &updates, &executable, &file).unwrap();
        assert_eq!(std::fs::read_to_string(&executable).unwrap(), "new");
        assert!(files::can_revert(&executable, &updates));
    }

    #[test]
    fn tells_the_phases_in_snake_case_to_the_interface() {
        let json = serde_json::to_string(&InstallPhase::Downloading).unwrap();
        assert_eq!(json, "\"downloading\"");
    }
}
