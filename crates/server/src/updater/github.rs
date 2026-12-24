//! The releases of Prisme on GitHub: read through the public API, without a
//! token (60 requests per hour and per address, far above one check a day;
//! `docs/roadmaps/UPDATE.md`, decision 1).
//!
//! A release carries the notes of its version and, from the job `release` of
//! the CI, one executable per platform (`prisme-v0.20.0-windows-x86_64.exe`)
//! and the file of their digests (`SHA256SUMS`), attached last: a release that
//! has it is complete. The incomplete releases, the drafts, the pre-releases
//! and the tags that are no `vX.Y.Z` are left out.

use std::time::Duration;

use reqwest::header::{ACCEPT, USER_AGENT};
use serde::Deserialize;

use super::version::Version;

/// Address of the API of GitHub.
pub(crate) const API_URL: &str = "https://api.github.com";

/// Repository of Prisme.
pub(crate) const REPOSITORY: &str = "sfaut/prisme";

/// Name of the file of the digests, attached to each release by the CI once
/// the executables are.
pub(crate) const CHECKSUMS_NAME: &str = "SHA256SUMS";

/// Most releases read by a check: GitHub's largest page. Prisme has
/// published far fewer, and the older ones do not matter to an update.
const RELEASES_PER_PAGE: u32 = 100;

/// Time allowed to reach GitHub.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Time allowed to a whole check.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// Platform of this executable, as the CI names the assets
/// (`prisme-v0.20.0-<platform>`); `None` where no executable is published.
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) const PLATFORM: Option<&str> = Some("windows-x86_64.exe");
/// Platform of this executable (Linux).
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const PLATFORM: Option<&str> = Some("linux-x86_64");
/// Platform of this executable (macOS, one universal executable).
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM: Option<&str> = Some("macos-universal");
/// Platform of this executable: none of those the CI publishes.
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    target_os = "macos"
)))]
pub(crate) const PLATFORM: Option<&str> = None;

/// Why the releases could not be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum GithubError {
    /// GitHub could not be reached, or the answer was cut.
    #[error("GitHub is unreachable: {0}")]
    Network(#[from] reqwest::Error),

    /// GitHub answered with a status that is not a success (rate limit, outage...).
    #[error("GitHub answered {0}")]
    Status(reqwest::StatusCode),

    /// The answer is not the list of releases.
    #[error("unreadable list of releases: {0}")]
    Unreadable(#[from] serde_json::Error),
}

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asset {
    /// Name of the file (`prisme-v0.20.0-linux-x86_64`).
    pub name: String,
    /// Size, in bytes.
    pub size: u64,
    /// Address to download it from.
    pub url: String,
}

/// A published release of Prisme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Release {
    /// Its version.
    pub version: Version,
    /// Date of its publication, as GitHub writes it (`2026-12-18T09:00:00Z`).
    pub published_at: String,
    /// Notes of the release, in Markdown: its section of `docs/CHANGELOG.md`.
    pub notes: String,
    /// Files attached to it.
    pub assets: Vec<Asset>,
}

impl Release {
    /// The executable of this platform, `None` if the release has none (the
    /// platform is not published).
    pub(crate) fn executable(&self) -> Option<&Asset> {
        let name = format!("prisme-{}-{}", self.version.tag(), PLATFORM?);
        self.assets.iter().find(|asset| asset.name == name)
    }

    /// The file of the digests, `None` for an incomplete release (the CI has
    /// not attached its files yet) or one made before the file existed.
    pub(crate) fn checksums(&self) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|asset| asset.name == CHECKSUMS_NAME)
    }
}

/// A release as the API writes it, the fields Prisme reads.
#[derive(Deserialize)]
struct ApiRelease {
    /// Tag of the release.
    tag_name: String,
    /// Notes, `null` when empty.
    body: Option<String>,
    /// Date of the publication, `null` for a draft.
    published_at: Option<String>,
    /// Is it a draft, not yet published?
    draft: bool,
    /// Is it a pre-release?
    prerelease: bool,
    /// Files attached.
    assets: Vec<ApiAsset>,
}

/// A file as the API writes it, the fields Prisme reads.
#[derive(Deserialize)]
struct ApiAsset {
    /// Name of the file.
    name: String,
    /// Size, in bytes.
    size: u64,
    /// Address of the download.
    browser_download_url: String,
}

/// Reads the releases from the text the API answered: the published ones with
/// a tag `vX.Y.Z` and all their files, the most recent version first.
pub(crate) fn parse_releases(body: &[u8]) -> Result<Vec<Release>, GithubError> {
    let mut releases: Vec<Release> = serde_json::from_slice::<Vec<ApiRelease>>(body)?
        .into_iter()
        .filter(|release| !release.draft && !release.prerelease)
        .filter_map(|release| {
            Some(Release {
                version: Version::parse(&release.tag_name)?,
                published_at: release.published_at.unwrap_or_default(),
                notes: release.body.unwrap_or_default(),
                assets: release
                    .assets
                    .into_iter()
                    .map(|asset| Asset {
                        name: asset.name,
                        size: asset.size,
                        url: asset.browser_download_url,
                    })
                    .collect(),
            })
        })
        .filter(|release| release.checksums().is_some())
        .collect();
    releases.sort_by_key(|release| std::cmp::Reverse(release.version));
    Ok(releases)
}

/// The releases of Prisme published on GitHub, the most recent version
/// first. `api_url` is `API_URL`, except in the tests.
pub(crate) async fn fetch_releases(api_url: &str) -> Result<Vec<Release>, GithubError> {
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(CHECK_TIMEOUT)
        .build()?;
    let response = client
        .get(format!(
            "{api_url}/repos/{REPOSITORY}/releases?per_page={RELEASES_PER_PAGE}"
        ))
        // GitHub refuses a request without a User-Agent.
        .header(USER_AGENT, format!("Prisme/{}", Version::current()))
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(GithubError::Status(response.status()));
    }
    parse_releases(&response.bytes().await?)
}

/// Data and server of the tests that read the releases.
#[cfg(test)]
pub(crate) mod fixtures {
    use axum::Router;
    use axum::http::StatusCode;
    use axum::routing::get;

    /// Answer of the API, out of order: a draft, a pre-release and a tag that is
    /// no version, all three with their digests, two releases whose files are
    /// not all attached (none, then the executable alone), and two complete
    /// ones, one with a null body.
    pub(crate) const ANSWER: &str = r#"
        [
          {"tag_name": "v0.20.0", "body": "Notes 20", "published_at": "2026-12-18T09:00:00Z",
           "draft": false, "prerelease": false, "assets": [
             {"name": "prisme-v0.20.0-linux-x86_64", "size": 10, "browser_download_url": "https://example.test/linux"},
             {"name": "SHA256SUMS", "size": 3, "browser_download_url": "https://example.test/sums"}]},
          {"tag_name": "v0.21.0", "body": "Draft", "published_at": null,
           "draft": true, "prerelease": false, "assets": [
             {"name": "SHA256SUMS", "size": 3, "browser_download_url": "https://example.test/sums"}]},
          {"tag_name": "v0.22.0-rc.1", "body": "Candidate", "published_at": "2026-12-19T09:00:00Z",
           "draft": false, "prerelease": true, "assets": [
             {"name": "SHA256SUMS", "size": 3, "browser_download_url": "https://example.test/sums"}]},
          {"tag_name": "nightly", "body": "", "published_at": "2026-12-19T09:00:00Z",
           "draft": false, "prerelease": false, "assets": [
             {"name": "SHA256SUMS", "size": 3, "browser_download_url": "https://example.test/sums"}]},
          {"tag_name": "v99.1.0", "body": "No file", "published_at": "2026-12-21T09:00:00Z",
           "draft": false, "prerelease": false, "assets": []},
          {"tag_name": "v99.0.0", "body": "No digests", "published_at": "2026-12-20T09:00:00Z",
           "draft": false, "prerelease": false, "assets": [
             {"name": "prisme-v99.0.0-linux-x86_64", "size": 10, "browser_download_url": "https://example.test/linux"}]},
          {"tag_name": "v0.19.0", "body": null, "published_at": "2026-12-13T09:00:00Z",
           "draft": false, "prerelease": false, "assets": [
             {"name": "SHA256SUMS", "size": 3, "browser_download_url": "https://example.test/sums"}]}
        ]
    "#;

    /// Serves `body` with `status` on a local port, as the API of GitHub.
    pub(crate) async fn serve(status: StatusCode, body: &'static str) -> String {
        let app = Router::new().route(
            "/repos/sfaut/prisme/releases",
            get(move || async move { (status, body) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        format!("http://{address}")
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::fixtures::{ANSWER, serve};
    use super::*;

    #[test]
    fn keeps_the_complete_published_versions_most_recent_first() {
        let releases = parse_releases(ANSWER.as_bytes()).unwrap();
        let versions: Vec<String> = releases
            .iter()
            .map(|release| release.version.to_string())
            .collect();
        assert_eq!(versions, ["0.20.0", "0.19.0"]);
        assert_eq!(releases[0].notes, "Notes 20");
        assert_eq!(releases[1].notes, "");
        assert_eq!(releases[0].published_at, "2026-12-18T09:00:00Z");
    }

    #[test]
    fn finds_the_checksums_and_the_executable_of_the_platform() {
        let release = &parse_releases(ANSWER.as_bytes()).unwrap()[0];
        assert_eq!(
            release.checksums().unwrap().url,
            "https://example.test/sums"
        );
        // The only executable of the fixture is the Linux one.
        let on_linux = PLATFORM == Some("linux-x86_64");
        assert_eq!(release.executable().is_some(), on_linux);
    }

    #[test]
    fn refuses_an_answer_that_is_no_list_of_releases() {
        assert!(matches!(
            parse_releases(br#"{"message": "API rate limit exceeded"}"#),
            Err(GithubError::Unreadable(_))
        ));
    }

    #[tokio::test]
    async fn fetches_the_releases_from_the_api() {
        let api = serve(StatusCode::OK, ANSWER).await;
        let releases = fetch_releases(&api).await.unwrap();
        assert_eq!(releases.len(), 2);
    }

    #[tokio::test]
    async fn reports_a_status_that_is_not_a_success() {
        let api = serve(StatusCode::FORBIDDEN, "{}").await;
        assert!(matches!(
            fetch_releases(&api).await,
            Err(GithubError::Status(StatusCode::FORBIDDEN))
        ));
    }

    #[tokio::test]
    async fn reports_an_unreachable_api() {
        // A port nobody listens on: the listener is dropped at once.
        let address = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap();
        assert!(matches!(
            fetch_releases(&format!("http://{address}")).await,
            Err(GithubError::Network(_))
        ));
    }
}
