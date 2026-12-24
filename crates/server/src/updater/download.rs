//! Download of the executable of an update, checked against the digests the
//! CI attaches to the release (`SHA256SUMS`, `docs/roadmaps/UPDATE.md`,
//! decision 4).
//!
//! The file is written as a stream into a folder of the data folder, under
//! the name `<asset>.part`, its SHA-256 computed as it arrives; it takes its
//! final name only when its size and its digest are those expected. A file
//! that fails either is deleted.

use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::header::USER_AGENT;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::github::Asset;
use super::version::Version;

/// Time allowed to reach the server of the files.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Longest silence tolerated while the file arrives.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Largest file of the digests read: a few lines in practice.
const CHECKSUMS_MAX_BYTES: usize = 1024 * 1024;

/// Suffix of a file being downloaded.
const PART_SUFFIX: &str = ".part";

/// Why the download failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DownloadError {
    /// The server could not be reached, or the transfer was cut.
    #[error("download: {0}")]
    Network(#[from] reqwest::Error),

    /// The server answered with a status that is not a success.
    #[error("download: the server answered {0}")]
    Status(reqwest::StatusCode),

    /// The local file could not be written.
    #[error("download: cannot write the file: {0}")]
    Write(#[from] std::io::Error),

    /// The file of the digests does not list the executable.
    #[error("the file of the digests does not list {0}")]
    MissingDigest(String),

    /// The file of the digests is too large to be one.
    #[error("the file of the digests is too large")]
    ChecksumsTooLarge,

    /// The executable that arrived is not the size announced.
    #[error("the file received has {received} bytes, {expected} were announced")]
    WrongSize {
        /// Bytes received.
        received: u64,
        /// Bytes announced by the release.
        expected: u64,
    },

    /// The digest of the executable is not the one the release lists.
    #[error("the digest of the file received is not the one the release lists")]
    DigestMismatch,
}

/// The digest of `name` in the text of a `SHA256SUMS` file (`sha256sum`
/// writes `<hex>  <name>`, or `<hex> *<name>` for a binary file); in lowercase.
pub(crate) fn digest_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| digest.to_ascii_lowercase())
    })
}

/// Lowercase hexadecimal text of `bytes`.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;

    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String cannot fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Client of the downloads: its timeouts, and its address of the sort of
/// `https` only after the first request (redirects to the storage of GitHub).
fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
}

/// Folder of the files of the update `version` under `updates`.
pub(crate) fn folder_of(updates: &Path, version: Version) -> PathBuf {
    updates.join(version.tag())
}

/// Downloads `executable` into `folder` (created), checks it against the
/// line of `checksums` that names it, and returns its path. `progress` is
/// called with the bytes received and the bytes expected, after each chunk.
pub(crate) async fn download(
    executable: &Asset,
    checksums: &Asset,
    folder: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf, DownloadError> {
    let client = client()?;
    let sums = read_checksums(&client, checksums).await?;
    let expected_digest = digest_of(&sums, &executable.name)
        .ok_or_else(|| DownloadError::MissingDigest(executable.name.clone()))?;

    tokio::fs::create_dir_all(folder).await?;
    let part = folder.join(format!("{}{PART_SUFFIX}", executable.name));
    let result = fetch(&client, executable, &part, &expected_digest, &mut progress).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
        return result.map(|()| part);
    }
    let path = folder.join(&executable.name);
    tokio::fs::rename(&part, &path).await?;
    Ok(path)
}

/// Text of the file of the digests.
async fn read_checksums(
    client: &reqwest::Client,
    checksums: &Asset,
) -> Result<String, DownloadError> {
    let response = client
        .get(&checksums.url)
        .header(USER_AGENT, format!("Prisme/{}", Version::current()))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(DownloadError::Status(response.status()));
    }
    let bytes = response.bytes().await?;
    if bytes.len() > CHECKSUMS_MAX_BYTES {
        return Err(DownloadError::ChecksumsTooLarge);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes the executable into `part`, then checks its size and its digest.
async fn fetch(
    client: &reqwest::Client,
    executable: &Asset,
    part: &Path,
    expected_digest: &str,
    progress: &mut impl FnMut(u64, u64),
) -> Result<(), DownloadError> {
    let mut response = client
        .get(&executable.url)
        .header(USER_AGENT, format!("Prisme/{}", Version::current()))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(DownloadError::Status(response.status()));
    }
    let mut file = tokio::fs::File::create(part).await?;
    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    progress(0, executable.size);
    while let Some(chunk) = response.chunk().await? {
        received += chunk.len() as u64;
        // More than announced: no need to read on.
        if received > executable.size {
            break;
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        progress(received, executable.size);
    }
    file.flush().await?;
    if received != executable.size {
        return Err(DownloadError::WrongSize {
            received,
            expected: executable.size,
        });
    }
    let digest = hex(&hasher.finalize());
    if digest != expected_digest {
        return Err(DownloadError::DigestMismatch);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::routing::get;

    use super::*;

    /// Content of the fake executable.
    const CONTENT: &[u8] = b"an executable of Prisme, in a few bytes";

    /// SHA-256 of `CONTENT`.
    fn content_digest() -> String {
        hex(&Sha256::digest(CONTENT))
    }

    /// Serves the executable and a file of digests on a local port, and
    /// returns the assets that name them.
    async fn serve(sums: String, content: &'static [u8]) -> (Asset, Asset) {
        let app = Router::new()
            .route("/exe", get(move || async move { content }))
            .route("/sums", get(move || async move { sums }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        (
            Asset {
                name: "prisme-v9.9.9-linux-x86_64".to_string(),
                size: CONTENT.len() as u64,
                url: format!("http://{address}/exe"),
            },
            Asset {
                name: "SHA256SUMS".to_string(),
                size: 0,
                url: format!("http://{address}/sums"),
            },
        )
    }

    #[test]
    fn reads_the_digest_of_a_file_in_sha256sum_output() {
        let digest = "a".repeat(64);
        let upper = "B".repeat(64);
        let sums = format!(
            "{digest}  prisme-v1.0.0-linux-x86_64\n{upper} *prisme-v1.0.0-windows-x86_64.exe\nshort  other\n"
        );
        assert_eq!(digest_of(&sums, "prisme-v1.0.0-linux-x86_64"), Some(digest));
        assert_eq!(
            digest_of(&sums, "prisme-v1.0.0-windows-x86_64.exe"),
            Some("b".repeat(64))
        );
        assert_eq!(digest_of(&sums, "other"), None);
        assert_eq!(digest_of(&sums, "absent"), None);
    }

    #[tokio::test]
    async fn downloads_a_file_whose_digest_is_listed() {
        let sums = format!("{}  prisme-v9.9.9-linux-x86_64\n", content_digest());
        let (executable, checksums) = serve(sums, CONTENT).await;
        let folder = tempfile::tempdir().unwrap();
        let mut told = Vec::new();
        let path = download(&executable, &checksums, folder.path(), |received, total| {
            told.push((received, total));
        })
        .await
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), CONTENT);
        assert_eq!(path.file_name().unwrap(), "prisme-v9.9.9-linux-x86_64");
        assert_eq!(told.first(), Some(&(0, CONTENT.len() as u64)));
        assert_eq!(
            told.last(),
            Some(&(CONTENT.len() as u64, CONTENT.len() as u64))
        );
    }

    #[tokio::test]
    async fn deletes_a_file_whose_digest_differs() {
        let sums = format!("{}  prisme-v9.9.9-linux-x86_64\n", "0".repeat(64));
        let (executable, checksums) = serve(sums, CONTENT).await;
        let folder = tempfile::tempdir().unwrap();
        let outcome = download(&executable, &checksums, folder.path(), |_, _| {}).await;
        assert!(matches!(outcome, Err(DownloadError::DigestMismatch)));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn refuses_a_file_that_is_not_the_size_announced() {
        let sums = format!("{}  prisme-v9.9.9-linux-x86_64\n", content_digest());
        let (mut executable, checksums) = serve(sums, CONTENT).await;
        executable.size += 10;
        let folder = tempfile::tempdir().unwrap();
        let outcome = download(&executable, &checksums, folder.path(), |_, _| {}).await;
        assert!(matches!(outcome, Err(DownloadError::WrongSize { .. })));
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn refuses_an_executable_the_digests_do_not_list() {
        let (executable, checksums) = serve("nothing here\n".to_string(), CONTENT).await;
        let folder = tempfile::tempdir().unwrap();
        let outcome = download(&executable, &checksums, folder.path(), |_, _| {}).await;
        assert!(matches!(outcome, Err(DownloadError::MissingDigest(_))));
    }
}
