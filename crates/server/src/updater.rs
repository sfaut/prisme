//! Update of Prisme: knows whether a version newer than the executable is
//! published, and tells the interface (`docs/ROADMAP-UPDATE.md`).
//!
//! `github` reads the releases, `version` compares them. The `Updater` of the
//! state keeps the result of the last check in memory: `GET /api/update`
//! only reads it, and `POST /api/update/check` makes a check. A failed
//! check (no network, rate limit) keeps the previous result and its error is
//! reported, never raised: the update is never needed to work.

mod github;
mod settings;
mod version;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use github::Release;
pub(crate) use settings::UpdateSettingsError;
use settings::{UpdateSettings, load as load_settings, update as save_settings};
use version::Version;

/// Delay between two checks while Prisme runs: a check at the start, then one a day.
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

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
}

impl Default for Updater {
    /// An updater of the real API, checks allowed.
    fn default() -> Self {
        Self::with_api(github::API_URL)
    }
}

impl Updater {
    /// An updater that reads the API at `api_url`.
    fn with_api(api_url: &str) -> Self {
        Self {
            api_url: api_url.to_string(),
            enabled: AtomicBool::new(true),
            last: Mutex::default(),
        }
    }

    /// Forbids every check for this launch (`--no-update-check`): no request
    /// is sent, whatever the settings of the user.
    pub(crate) fn disable(&self) {
        self.enabled.store(false, Ordering::Relaxed);
    }

    /// Reads the releases and keeps them. Without effect when the checks are
    /// forbidden. A failure keeps the previous releases and records its
    /// reason.
    pub(crate) async fn check(&self) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.record(github::fetch_releases(&self.api_url).await);
    }

    /// Keeps the outcome of a check: its releases, or the reason it failed
    /// with the previous releases kept.
    fn record(&self, outcome: Result<Vec<Release>, github::GithubError>) {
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
    }

    /// State of the updates, as the interface reads it.
    pub(crate) fn info(&self) -> UpdateInfo {
        let last = self.last.lock().unwrap_or_else(|error| error.into_inner());
        UpdateInfo {
            enabled: self.enabled.load(Ordering::Relaxed),
            current: Version::current().to_string(),
            checked_at: last.checked_at,
            error: last.error.clone(),
            available: newest_after(&last.releases, Version::current()).map(Available::of),
        }
    }
}

/// The newest of `releases` (most recent version first) that is newer than
/// `current`.
fn newest_after(releases: &[Release], current: Version) -> Option<&Release> {
    releases.first().filter(|release| release.version > current)
}

/// State of the updates.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub(crate) struct UpdateInfo {
    /// May Prisme check for updates? `false` under `--no-update-check`.
    pub enabled: bool,
    /// Version of this executable (`0.20.0`).
    pub current: String,
    /// End of the last check, in seconds since 1970; 0 if there has been none.
    pub checked_at: u64,
    /// Why the last check failed, empty if it succeeded or has not run.
    pub error: String,
    /// The version that can replace this one, if a newer one is published.
    pub available: Option<Available>,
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
}

impl Available {
    /// The description of `release`.
    fn of(release: &Release) -> Self {
        let executable = release.executable();
        Self {
            version: release.version.to_string(),
            published_at: release.published_at.clone(),
            size: executable.map_or(0, |asset| asset.size),
            installable: executable.is_some() && release.checksums().is_some(),
            ignored: false,
        }
    }
}

/// Routes of the updates.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/update", get(get_update))
        .route("/api/update/check", post(check_update))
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
    Ok(Json(state.updates.info().for_user(&settings)))
}

/// `POST /api/update/check`: checks for a newer version now, returns the state.
async fn check_update(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<UpdateInfo>, ApiError> {
    state.updates.check().await;
    get_update(State(state), user).await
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
        let updates = state.updates.clone();
        tokio::spawn(async move { updates.check().await });
    }
    Ok(Json(saved))
}

/// Checks for a newer version now, then once a day, as long as the user wants
/// it (the settings are read again before each check).
pub(crate) async fn check_regularly(state: AppState) {
    loop {
        let user_id = state.local_user_id;
        let wanted = state
            .with_db(move |db, _| load_settings(db, user_id))
            .await
            .is_ok_and(|settings| settings.check);
        if wanted {
            state.updates.check().await;
        }
        tokio::time::sleep(CHECK_INTERVAL).await;
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::github::fixtures::{ANSWER, serve};
    use super::*;

    #[tokio::test]
    async fn knows_nothing_before_a_check() {
        let info = Updater::default().info();
        assert_eq!(info.checked_at, 0);
        assert!(info.enabled && info.available.is_none() && info.error.is_empty());
    }

    #[tokio::test]
    async fn offers_a_version_newer_than_the_executable() {
        let updater = Updater::with_api(&serve(StatusCode::OK, ANSWER).await);
        updater.check().await;
        let info = updater.info();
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
    fn keeps_the_previous_releases_when_a_check_fails() {
        let updater = Updater::default();
        updater.record(github::parse_releases(ANSWER.as_bytes()));
        let kept = updater.info().available;
        updater.record(Err(github::GithubError::Status(StatusCode::FORBIDDEN)));
        let info = updater.info();
        assert_eq!(info.available, kept);
        assert_eq!(info.error, "GitHub answered 403 Forbidden");
        updater.record(github::parse_releases(ANSWER.as_bytes()));
        assert!(updater.info().error.is_empty());
    }

    #[tokio::test]
    async fn sends_no_request_when_disabled() {
        // The address is unreachable: a request would record an error.
        let updater = Updater::with_api("http://127.0.0.1:1");
        updater.disable();
        updater.check().await;
        let info = updater.info();
        assert!(!info.enabled && info.error.is_empty() && info.checked_at == 0);
    }
}
