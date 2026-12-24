//! Where the installation of an update is possible: not under Docker, not in
//! a folder Prisme cannot write (an installation managed by a package), and
//! only on a platform whose executable the CI publishes
//! (`docs/roadmaps/UPDATE.md`, decision 5). Elsewhere Prisme only warns.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use super::github;

/// Why Prisme cannot install an update by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum InstallBlock {
    /// Prisme runs in a container: the image is replaced, not the executable.
    Container,
    /// The folder of the executable cannot be written: Prisme is installed by
    /// a package or by an administrator.
    ReadOnlyFolder,
    /// The CI publishes no executable for this platform.
    UnsupportedPlatform,
}

/// Files whose presence tells that Prisme runs in a container (Docker, Podman).
const CONTAINER_MARKERS: [&str; 2] = ["/.dockerenv", "/run/.containerenv"];

/// Name of the file that probes whether a folder can be written.
const PROBE_NAME: &str = ".prisme-write-test";

/// Path of the running executable, links resolved.
pub(crate) fn executable() -> io::Result<PathBuf> {
    std::env::current_exe()?.canonicalize()
}

/// Why an update cannot be installed on this machine, `None` if it can.
pub(crate) fn install_block() -> Option<InstallBlock> {
    if github::PLATFORM.is_none() {
        return Some(InstallBlock::UnsupportedPlatform);
    }
    if in_container(&CONTAINER_MARKERS) {
        return Some(InstallBlock::Container);
    }
    let folder = executable().ok()?.parent()?.to_path_buf();
    (!writable(&folder)).then_some(InstallBlock::ReadOnlyFolder)
}

/// Does one of the `markers` exist? A path that is no file is not a marker.
fn in_container(markers: &[&str]) -> bool {
    markers.iter().any(|marker| Path::new(marker).exists())
}

/// Can `folder` be written? Tried for real, a creation and a removal:
/// the permissions of a folder do not tell what a read-only mount or an
/// access control list allow.
fn writable(folder: &Path) -> bool {
    let probe = folder.join(PROBE_NAME);
    let created = std::fs::File::create(&probe).is_ok();
    if created {
        let _ = std::fs::remove_file(&probe);
    }
    created
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_into_a_folder_it_can_write() {
        let folder = tempfile::tempdir().unwrap();
        assert!(writable(folder.path()));
        // The probe leaves nothing behind.
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn cannot_write_into_a_folder_that_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!writable(&folder.path().join("absent")));
    }

    #[test]
    fn tells_a_container_by_its_marker() {
        let folder = tempfile::tempdir().unwrap();
        let marker = folder.path().join("dockerenv");
        let marker_text = marker.to_str().unwrap();
        assert!(!in_container(&[marker_text]));
        std::fs::write(&marker, "").unwrap();
        assert!(in_container(&[marker_text]));
        assert!(!in_container(&[]));
    }

    #[test]
    fn finds_its_own_executable() {
        assert!(executable().unwrap().is_file());
    }
}
