//! Update of Prisme: knows whether a version newer than the executable is
//! published, and tells the interface (`docs/roadmaps/UPDATE.md`).
//!
//! `github` reads the releases, `version` compares them. The `Updater` of the
//! state keeps the result of the last check in memory: `GET /api/update`
//! only reads it, and `POST /api/update/check` makes a check. A failed
//! check (no network, rate limit) keeps the previous result and its error is
//! reported, never raised: the update is never needed to work.

mod activity;
mod download;
mod files;
mod github;
mod install;
mod notes;
mod platform;
mod restart;
mod settings;
mod version;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use github::Release;
use install::{Install, InstallInfo};
use platform::InstallBlock;
use restart::RestartPlan;
pub(crate) use settings::UpdateSettingsError;
use settings::{UpdateSettings, load as load_settings, update as save_settings};
use version::Version;

/// Delay between two checks while Prisme runs: a check at the start, then one a day.
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Delay before trying again after a check that failed (no network, limit of
/// GitHub): a machine that finds its network again learns of an update within
/// the hour, not the next day.
const RETRY_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub(crate) use activity::Activity;
pub(crate) use files::{FOLDER as FOLDER_NAME, Restoration, clean_leftovers, restore_if_newer};
pub(crate) use platform::executable;

/// Result of the last check.
#[derive(Default)]
struct Check {
    /// When it ended, in seconds since 1970; 0 while there has been none.
    checked_at: u64,
    /// Releases it read, the most recent version first.
    releases: Vec<Release>,
    /// Why the last attempt failed, empty if it succeeded.
    error: String,
}

/// The updates of Prisme: the address of the API read, whether the checks
/// are allowed, and the result of the last one.
pub(crate) struct Updater {
    /// Address of the API of GitHub (`github::API_URL`, a local server in the tests).
    api_url: String,
    /// May Prisme reach GitHub? Off under `--no-update-check`.
    enabled: AtomicBool,
    /// Result of the last check.
    last: Mutex<Check>,
    /// What Prisme is doing that an installation must not cut.
    pub activity: Activity,
    /// Folder of the update, in the data folder: the downloads, and the copy
    /// of what the last installation replaced (`files.rs`).
    folder: PathBuf,
    /// State of the installation (`install.rs`).
    install: Mutex<Install>,
    /// Why this Prisme cannot install an update, looked up on first use.
    block: OnceLock<Option<InstallBlock>>,
    /// Address Prisme listens on, to watch the new version start.
    listen: Mutex<Option<SocketAddr>>,
    /// Wakes `main` when Prisme must restart.
    restart: Notify,
    /// What to restart, when `restart` has woken `main`.
    restart_plan: Mutex<Option<RestartPlan>>,
}

impl Default for Updater {
    /// An updater of the real API, checks allowed, its folder in the
    /// temporary folder, where nothing is written unless an update is
    /// downloaded: for the tests.
    fn default() -> Self {
        Self::with_api(
            github::API_URL,
            std::env::temp_dir().join("prisme-tests-without-files"),
        )
    }
}

impl Updater {
    /// An updater of the real API whose files go into `folder`.
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self::with_api(github::API_URL, folder)
    }

    /// An updater that reads the API at `api_url`, its files going into `folder`.
    fn with_api(api_url: &str, folder: PathBuf) -> Self {
        Self {
            api_url: api_url.to_string(),
            enabled: AtomicBool::new(true),
            last: Mutex::default(),
            activity: Activity::default(),
            folder,
            install: Mutex::default(),
            block: OnceLock::new(),
            listen: Mutex::new(None),
            restart: Notify::new(),
            restart_plan: Mutex::new(None),
        }
    }

    /// Tells the address Prisme listens on.
    pub(crate) fn set_listen(&self, listen: SocketAddr) {
        *self
            .listen
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(listen);
    }

    /// Waits until something asks for a restart (`install.rs`).
    pub(crate) async fn restart_requested(&self) {
        self.restart.notified().await;
    }

    /// Restarts Prisme as asked, once its web server has let go of its port.
    /// Never returns when a restart was asked; returns otherwise.
    pub(crate) async fn restart_if_asked(&self) {
        let plan = self
            .restart_plan
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        let listen = *self
            .listen
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let (Some(plan), Some(listen)) = (plan, listen) {
            restart::run(plan, listen).await;
        }
    }

    /// The newest release, if it is newer than this executable and this
    /// Prisme can install it: its executable and the digests that check it
    /// are attached, and nothing blocks the installation.
    fn installable(&self) -> Option<Release> {
        if self.block().is_some() {
            return None;
        }
        let last = self.last.lock().unwrap_or_else(|error| error.into_inner());
        newest_after(&last.releases, Version::current())
            .filter(|release| release.executable().is_some() && release.checksums().is_some())
            .cloned()
    }

    /// Forbids every check for this launch (`--no-update-check`): no request
    /// is sent, whatever the settings of the user.
    pub(crate) fn disable(&self) {
        self.enabled.store(false, Ordering::Relaxed);
    }

    /// Reads the releases and keeps them. Without effect when the checks are
    /// forbidden. A failure keeps the previous releases and records its
    /// reason. Tells whether it went well: `true` too when the checks are
    /// forbidden, there being nothing to try again.
    pub(crate) async fn check(&self) -> bool {
        if !self.enabled.load(Ordering::Relaxed) {
            return true;
        }
        self.record(github::fetch_releases(&self.api_url).await)
    }

    /// Keeps the outcome of a check: its releases, or the reason it failed
    /// with the previous releases kept. Tells whether it succeeded.
    fn record(&self, outcome: Result<Vec<Release>, github::GithubError>) -> bool {
        let succeeded = outcome.is_ok();
        let mut last = self.last.lock().unwrap_or_else(|error| error.into_inner());
        match outcome {
            Ok(releases) => {
                last.releases = releases;
                last.error.clear();
            }
            Err(error) => {
                tracing::warn!("update check failed: {error}");
                last.error = error.to_string();
            }
        }
        last.checked_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        succeeded
    }

    /// State of the updates, as the interface reads it.
    pub(crate) fn info(&self, exports: u32) -> UpdateInfo {
        let install = self.install_info(exports);
        let last = self.last.lock().unwrap_or_else(|error| error.into_inner());
        UpdateInfo {
            install,
            enabled: self.enabled.load(Ordering::Relaxed),
            current: Version::current().to_string(),
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            checked_at: last.checked_at,
            error: last.error.clone(),
            available: newest_after(&last.releases, Version::current()).map(|release| {
                Available::of(release, newer_than(&last.releases, Version::current()))
            }),
        }
    }

    /// The history of Prisme: the versions published after this executable
    /// (read at the last check), then those of the embedded changelog, up to
    /// this one and older, the most recent first.
    pub(crate) fn versions(&self) -> Vec<VersionEntry> {
        let current = Version::current();
        let last = self.last.lock().unwrap_or_else(|error| error.into_inner());
        let newer = newer_than(&last.releases, current)
            .iter()
            .map(|release| VersionEntry {
                version: release.version.to_string(),
                date: release.published_at.chars().take(10).collect(),
                notes_html: notes::render(&release.notes),
                status: VersionStatus::Newer,
            });
        let known = notes::changelog()
            .iter()
            .filter(|entry| entry.version <= current)
            .map(|entry| VersionEntry {
                version: entry.version.to_string(),
                date: entry.date.clone(),
                notes_html: notes::render(&entry.notes),
                status: if entry.version == current {
                    VersionStatus::Installed
                } else {
                    VersionStatus::Older
                },
            });
        newer.chain(known).collect()
    }
}

/// The newest of `releases` (most recent version first) that is newer than
/// `current`.
fn newest_after(releases: &[Release], current: Version) -> Option<&Release> {
    releases.first().filter(|release| release.version > current)
}

/// The releases of `releases` (most recent version first) newer than `current`.
fn newer_than(releases: &[Release], current: Version) -> &[Release] {
    let end = releases
        .iter()
        .position(|release| release.version <= current)
        .unwrap_or(releases.len());
    &releases[..end]
}

/// State of the updates.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub(crate) struct UpdateInfo {
    /// May Prisme check for updates? `false` under `--no-update-check`.
    pub enabled: bool,
    /// Version of this executable (`0.20.0`).
    pub current: String,
    /// Operating system and architecture of this executable
    /// (`windows-x86_64`), for the reports of a problem.
    pub platform: String,
    /// End of the last check, in seconds since 1970; 0 if there has been none.
    pub checked_at: u64,
    /// Why the last check failed, empty if it succeeded or has not run.
    pub error: String,
    /// The version that can replace this one, if a newer one is published.
    pub available: Option<Available>,
    /// The installation of that version, or the return to the previous one.
    pub install: InstallInfo,
}

impl UpdateInfo {
    /// The state for a user: the version they ignore is marked as such.
    fn for_user(mut self, settings: &UpdateSettings) -> Self {
        if let Some(available) = &mut self.available {
            available.ignored = available.version == settings.ignored_version;
        }
        self
    }
}

/// A newer version of Prisme.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub(crate) struct Available {
    /// Its version (`0.21.0`).
    pub version: String,
    /// Date of its publication (`2026-12-18T09:00:00Z`).
    pub published_at: String,
    /// Size of the executable of this platform, in bytes; 0 if it has none.
    pub size: u64,
    /// Can Prisme install it? It needs the executable of this platform and the
    /// file of the digests that checks it.
    pub installable: bool,
    /// Has the user chosen to ignore this version?
    pub ignored: bool,
    /// Notes of its release, as HTML (`notes::render`).
    pub notes_html: String,
    /// The breaking changes announced by the versions newer than this
    /// executable, this one included, the most recent first.
    pub breaking: Vec<BreakingChange>,
}

/// A breaking change announced by the notes of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct BreakingChange {
    /// Version that brings it (`0.21.0`).
    pub version: String,
    /// What changes, as the notes write it.
    pub text: String,
}

/// Where a version stands relative to this executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub(crate) enum VersionStatus {
    /// Published, newer than this executable.
    Newer,
    /// The version of this executable.
    Installed,
    /// Older than this executable.
    Older,
}

/// A version of the history of Prisme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct VersionEntry {
    /// Its version (`0.20.0`).
    pub version: String,
    /// Its date (`2026-12-18`).
    pub date: String,
    /// Its notes, as HTML (`notes::render`).
    pub notes_html: String,
    /// Where it stands relative to this executable.
    pub status: VersionStatus,
}

impl Available {
    /// The description of `release`.
    fn of(release: &Release, newer: &[Release]) -> Self {
        let executable = release.executable();
        Self {
            version: release.version.to_string(),
            published_at: release.published_at.clone(),
            size: executable.map_or(0, |asset| asset.size),
            installable: executable.is_some() && release.checksums().is_some(),
            ignored: false,
            notes_html: notes::render(&release.notes),
            breaking: newer
                .iter()
                .flat_map(|release| {
                    notes::breaking_changes(&release.notes)
                        .into_iter()
                        .map(|text| BreakingChange {
                            version: release.version.to_string(),
                            text,
                        })
                })
                .collect(),
        }
    }
}

/// What to do with the newer version a check found, according to the settings
/// of the user: nothing when they only want to be warned or ignore that
/// version; its download otherwise, then, in automatic mode, its installation
/// as soon as nothing is running.
pub(crate) async fn follow_up(state: AppState) {
    let user_id = state.local_user_id;
    let Ok(settings) = state.with_db(move |db, _| load_settings(db, user_id)).await else {
        return;
    };
    let info = state
        .updates
        .info(state.exports.running_count())
        .for_user(&settings);
    let Some(available) = info.available else {
        return;
    };
    if settings.mode == settings::InstallMode::Warn || available.ignored || !available.installable {
        return;
    }
    install::start_download(&state);
    if settings.mode == settings::InstallMode::Auto {
        install::install_when_calm(state).await;
    }
}

/// Body of `POST /api/update/install`.
#[derive(Debug, Deserialize)]
struct InstallRequest {
    /// Install although statements, transactions or exports are running.
    force: bool,
}

/// Routes of the updates.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/update", get(get_update))
        .route("/api/update/check", post(check_update))
        .route("/api/update/download", post(download_update))
        .route("/api/update/install", post(install_update))
        .route("/api/update/revert", post(revert_update))
        .route("/api/update/versions", get(get_versions))
        .route("/api/update/settings", get(get_settings).put(put_settings))
}

/// `GET /api/update`: state of the updates, from the last check.
async fn get_update(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateInfo>, ApiError> {
    let settings = state
        .with_db(move |db, _| load_settings(db, user.id))
        .await?;
    let exports = state.exports.running_count();
    Ok(Json(state.updates.info(exports).for_user(&settings)))
}

/// `POST /api/update/check`: checks for a newer version now, returns the state.
async fn check_update(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateInfo>, ApiError> {
    state.updates.check().await;
    tokio::spawn(follow_up(state.clone()));
    get_update(State(state), user).await
}

/// `POST /api/update/download`: starts the download of the newer version,
/// whatever the mode of installation, returns the state.
async fn download_update(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateInfo>, ApiError> {
    install::start_download(&state);
    get_update(State(state), user).await
}

/// `POST /api/update/install`: installs the version downloaded, returns the
/// state. A busy Prisme waits for `force`.
async fn install_update(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(request): Json<InstallRequest>,
) -> Result<Json<UpdateInfo>, ApiError> {
    install::start_install(&state, request.force);
    get_update(State(state), user).await
}

/// `POST /api/update/revert`: goes back to the version before the last
/// installation, returns the state.
async fn revert_update(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateInfo>, ApiError> {
    install::start_revert(&state);
    get_update(State(state), user).await
}

/// `GET /api/update/versions`: history of the versions, the newer ones
/// published first, then the changelog embedded in the executable.
async fn get_versions(State(state): State<AppState>) -> Json<Vec<VersionEntry>> {
    Json(state.updates.versions())
}

/// `GET /api/update/settings`: settings of the update of the current user.
async fn get_settings(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateSettings>, ApiError> {
    let settings = state
        .with_db(move |db, _| load_settings(db, user.id))
        .await?;
    Ok(Json(settings))
}

/// `PUT /api/update/settings`: saves the settings of the update of the
/// current user, returns them. Turning the check on makes one now.
async fn put_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(settings): Json<UpdateSettings>,
) -> Result<Json<UpdateSettings>, ApiError> {
    let saved = settings.clone();
    let before = state
        .with_db(move |db, _| {
            let before = load_settings(db, user.id)?;
            save_settings(db, user.id, &settings)?;
            Ok::<_, UpdateSettingsError>(before)
        })
        .await?;
    if saved.check && !before.check {
        let state = state.clone();
        tokio::spawn(async move {
            state.updates.check().await;
            follow_up(state).await;
        });
    } else if saved.mode != before.mode || saved.ignored_version != before.ignored_version {
        tokio::spawn(follow_up(state.clone()));
    }
    Ok(Json(saved))
}

/// Checks for a newer version now, then once a day, as long as the user wants
/// it (the settings are read again before each check); after a failure, it
/// tries again within the hour (`RETRY_INTERVAL`).
pub(crate) async fn check_regularly(state: AppState) {
    loop {
        let user_id = state.local_user_id;
        let wanted = state
            .with_db(move |db, _| load_settings(db, user_id))
            .await
            .is_ok_and(|settings| settings.check);
        let succeeded = !wanted || state.updates.check().await;
        if wanted && succeeded {
            tokio::spawn(follow_up(state.clone()));
        }
        tokio::time::sleep(delay_after(succeeded)).await;
    }
}

/// Time to wait before the next check, after one that `succeeded` or not.
fn delay_after(succeeded: bool) -> Duration {
    if succeeded {
        CHECK_INTERVAL
    } else {
        RETRY_INTERVAL
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::github::fixtures::{ANSWER, serve};
    use super::*;

    #[tokio::test]
    async fn knows_nothing_before_a_check() {
        let info = Updater::default().info(0);
        assert_eq!(info.checked_at, 0);
        assert!(info.enabled && info.available.is_none() && info.error.is_empty());
    }

    #[tokio::test]
    async fn offers_a_version_newer_than_the_executable() {
        let updater = Updater::with_api(&serve(StatusCode::OK, ANSWER).await, PathBuf::new());
        updater.check().await;
        let info = updater.info(0);
        // The fixture publishes 0.20.0 and 0.19.0: whether one is newer than
        // the executable depends on the version of the workspace.
        let newer = Version::parse("0.20.0").unwrap() > Version::current();
        assert_eq!(info.available.is_some(), newer);
        assert!(info.checked_at > 0 && info.error.is_empty());
    }

    #[test]
    fn picks_only_a_release_newer_than_the_current_version() {
        let release = |version: &str| Release {
            version: Version::parse(version).unwrap(),
            published_at: String::new(),
            notes: String::new(),
            assets: Vec::new(),
        };
        let releases = [release("0.21.0"), release("0.20.0")];
        let current = Version::parse("0.20.0").unwrap();
        assert_eq!(
            newest_after(&releases, current).map(|release| release.version.to_string()),
            Some("0.21.0".to_string())
        );
        assert!(newest_after(&releases[1..], current).is_none());
        assert!(newest_after(&[], current).is_none());
    }

    #[test]
    fn tries_again_within_the_hour_after_a_failure_only() {
        assert_eq!(delay_after(true), Duration::from_secs(24 * 60 * 60));
        assert_eq!(delay_after(false), Duration::from_secs(60 * 60));
        let updater = Updater::default();
        assert!(updater.record(github::parse_releases(ANSWER.as_bytes())));
        assert!(!updater.record(Err(github::GithubError::Status(StatusCode::FORBIDDEN))));
    }

    #[test]
    fn keeps_the_previous_releases_when_a_check_fails() {
        let updater = Updater::default();
        updater.record(github::parse_releases(ANSWER.as_bytes()));
        let kept = updater.info(0).available;
        updater.record(Err(github::GithubError::Status(StatusCode::FORBIDDEN)));
        let info = updater.info(0);
        assert_eq!(info.available, kept);
        assert_eq!(info.error, "GitHub answered 403 Forbidden");
        updater.record(github::parse_releases(ANSWER.as_bytes()));
        assert!(updater.info(0).error.is_empty());
    }

    /// A release newer than any real one, with `notes`.
    fn future_release(version: &str, notes: &str) -> Release {
        Release {
            version: Version::parse(version).unwrap(),
            published_at: "2099-01-02T03:04:05Z".to_string(),
            notes: notes.to_string(),
            assets: Vec::new(),
        }
    }

    #[test]
    fn gathers_the_breaking_changes_of_every_newer_version() {
        let updater = Updater::default();
        updater.record(Ok(vec![
            future_release("99.1.0", "### New\n\n- Breaking: B."),
            future_release("99.0.0", "- Breaking: A.\n- Fix."),
            future_release("0.0.1", "- Breaking: older, not counted."),
        ]));
        let available = updater.info(0).available.unwrap();
        assert_eq!(available.version, "99.1.0");
        assert!(available.notes_html.contains("<h3>New</h3>"));
        let texts: Vec<(&str, &str)> = available
            .breaking
            .iter()
            .map(|change| (change.version.as_str(), change.text.as_str()))
            .collect();
        assert_eq!(texts, [("99.1.0", "B."), ("99.0.0", "A.")]);
        assert!(!available.installable);
    }

    #[test]
    fn lists_the_newer_versions_then_the_embedded_changelog() {
        let updater = Updater::default();
        updater.record(Ok(vec![future_release("99.0.0", "- Added.")]));
        let versions = updater.versions();
        assert_eq!(versions[0].version, "99.0.0");
        assert_eq!(versions[0].date, "2099-01-02");
        assert_eq!(versions[0].status, VersionStatus::Newer);
        let installed: Vec<_> = versions
            .iter()
            .filter(|entry| entry.status == VersionStatus::Installed)
            .collect();
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].version, Version::current().to_string());
        assert!(installed[0].notes_html.contains("<h3>"));
        // Without a check, only the changelog: nothing is newer.
        assert!(
            Updater::default()
                .versions()
                .iter()
                .all(|entry| entry.status != VersionStatus::Newer)
        );
    }

    #[tokio::test]
    async fn sends_no_request_when_disabled() {
        // The address is unreachable: a request would record an error.
        let updater = Updater::with_api("http://127.0.0.1:1", PathBuf::new());
        updater.disable();
        updater.check().await;
        let info = updater.info(0);
        assert!(!info.enabled && info.error.is_empty() && info.checked_at == 0);
    }
}
