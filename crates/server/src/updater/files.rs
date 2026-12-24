//! The files of an installation: the copy of the internal database and the
//! old executable kept to go back, the replacement of the executable, and the
//! restoration of the database when it is newer than the executable
//! (`docs/roadmaps/UPDATE.md`, decision 6).
//!
//! In the data folder, `updates/` holds the downloads (`updates/v0.21.0/`) and
//! `updates/previous/` the copy of the database made before the last
//! installation (`prisme.db`). Beside the executable, `<name>.old` is the
//! executable it replaced. Both stay until the next installation replaces
//! them, so that the user can go back.

use std::io;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::store;

/// Folder of the update, in the data folder.
pub(crate) const FOLDER: &str = "updates";

/// Folder, in the update folder, of what the last installation replaced.
const PREVIOUS: &str = "previous";

/// Suffix of the executable that an installation replaced.
const OLD_SUFFIX: &str = "old";

/// Suffix of the executable a revert put aside.
const FAILED_SUFFIX: &str = "failed";

/// Suffix of the executable being put in place.
const STAGED_SUFFIX: &str = "new";

/// Suffix of the database a restoration put aside.
const NEWER_SUFFIX: &str = "newer";

/// Why a file operation of the installation failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FilesError {
    /// Error of the file system.
    #[error("{action}: {source}")]
    Io {
        /// What was being done.
        action: String,
        /// The error.
        source: io::Error,
    },

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Database(#[from] rusqlite::Error),

    /// Error of the schema of the internal database.
    #[error("internal database: {0}")]
    Store(#[from] store::StoreError),

    /// The database is newer than this executable and no copy can replace it.
    #[error(
        "the internal database was written by a newer version of Prisme than this one, and \
         no copy of an older one is kept: install that version again"
    )]
    NewerWithoutCopy,
}

/// Adds the context of `action` to an error of the file system.
pub(super) fn io_error(action: &str) -> impl FnOnce(io::Error) -> FilesError + '_ {
    move |source| FilesError::Io {
        action: action.to_string(),
        source,
    }
}

/// Folder of what the last installation replaced.
pub(crate) fn previous_folder(updates: &Path) -> PathBuf {
    updates.join(PREVIOUS)
}

/// Path of the copy of the database, in the folder `previous`.
fn database_copy(previous: &Path) -> PathBuf {
    previous.join(store::FILE_NAME)
}

/// `path` with `suffix` added to its name (`prisme.exe` and `old` give
/// `prisme.exe.old`): appended, never replacing an extension, as the name of
/// an executable may hold dots.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

/// Copies the internal database into `previous` (emptied first), as a
/// consistent file whatever the writes in progress and the content of its
/// write-ahead log.
pub(crate) fn backup_database(db: &Connection, previous: &Path) -> Result<(), FilesError> {
    if previous.exists() {
        std::fs::remove_dir_all(previous).map_err(io_error("emptying the previous copy"))?;
    }
    std::fs::create_dir_all(previous).map_err(io_error("creating the folder of the copy"))?;
    let target = database_copy(previous);
    db.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;
    Ok(())
}

/// Puts the executable `new` in place of the running one, `executable`,
/// which stays beside it as `<name>.old`. Nothing is lost on failure: the
/// executable is put back. A running executable can be renamed (not
/// deleted) on every platform.
pub(crate) fn install_executable(executable: &Path, new: &Path) -> Result<(), FilesError> {
    let old = with_suffix(executable, OLD_SUFFIX);
    let staged = with_suffix(executable, STAGED_SUFFIX);
    // Copied beside the executable first: a rename stays on one volume.
    std::fs::copy(new, &staged).map_err(io_error("copying the new executable"))?;
    let finish = || -> Result<(), FilesError> {
        copy_permissions(executable, &staged)?;
        if old.exists() {
            std::fs::remove_file(&old)
                .map_err(io_error("removing the executable before the last"))?;
        }
        std::fs::rename(executable, &old).map_err(io_error("keeping the old executable"))?;
        if let Err(error) = std::fs::rename(&staged, executable) {
            // Put the old one back: Prisme must stay startable.
            let _ = std::fs::rename(&old, executable);
            return Err(io_error("putting the new executable in place")(error));
        }
        Ok(())
    };
    let outcome = finish();
    if outcome.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    outcome
}

/// Gives `target` the permissions of `source` (the executable bit on Unix).
fn copy_permissions(source: &Path, target: &Path) -> Result<(), FilesError> {
    let permissions = std::fs::metadata(source)
        .map_err(io_error("reading the permissions of the executable"))?
        .permissions();
    std::fs::set_permissions(target, permissions).map_err(io_error("setting the permissions"))
}

/// Can the executable of the previous version be put back? It needs that
/// executable and the copy of the database made with it.
pub(crate) fn can_revert(executable: &Path, updates: &Path) -> bool {
    with_suffix(executable, OLD_SUFFIX).is_file()
        && database_copy(&previous_folder(updates)).is_file()
}

/// Puts the previous executable back in place of `executable`, which stays
/// beside it as `<name>.failed` (deleted by the next start).
pub(crate) fn revert_executable(executable: &Path) -> Result<(), FilesError> {
    let old = with_suffix(executable, OLD_SUFFIX);
    let failed = with_suffix(executable, FAILED_SUFFIX);
    if failed.exists() {
        std::fs::remove_file(&failed).map_err(io_error("removing the executable put aside"))?;
    }
    std::fs::rename(executable, &failed).map_err(io_error("putting the executable aside"))?;
    if let Err(error) = std::fs::rename(&old, executable) {
        let _ = std::fs::rename(&failed, executable);
        return Err(io_error("putting the previous executable back")(error));
    }
    Ok(())
}

/// Deletes the files an earlier installation or revert left beside the
/// executable, now that no process uses them (at the start). Errors are
/// ignored: a file still in use goes at the next start.
pub(crate) fn clean_leftovers(executable: &Path) {
    for suffix in [FAILED_SUFFIX, STAGED_SUFFIX] {
        let _ = std::fs::remove_file(with_suffix(executable, suffix));
    }
}

/// Did `restore_if_newer` replace the database?
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Restoration {
    /// The database is not newer than this executable: nothing done.
    NotNeeded,
    /// The database was newer: it is put aside as `prisme.db.newer`, and the
    /// copy made before the last installation takes its place.
    Restored,
}

/// At the start, before the database is opened: if it was written by a newer
/// version than this executable (after a revert, or a new version that did
/// not start), puts it aside and restores the copy made by the last
/// installation. Without such a copy, refuses to go on.
pub(crate) fn restore_if_newer(database: &Path, updates: &Path) -> Result<Restoration, FilesError> {
    if !database.is_file() {
        return Ok(Restoration::NotNeeded);
    }
    if !store::is_newer_than_known(&Connection::open(database)?)? {
        return Ok(Restoration::NotNeeded);
    }
    let copy = database_copy(&previous_folder(updates));
    let usable = copy.is_file()
        && Connection::open(&copy)
            .map_err(FilesError::from)
            .and_then(|connection| Ok(!store::is_newer_than_known(&connection)?))?;
    if !usable {
        return Err(FilesError::NewerWithoutCopy);
    }
    // The database and its write-ahead log and shared memory, aside as one.
    let aside = with_suffix(database, NEWER_SUFFIX);
    for extension in ["", "-wal", "-shm"] {
        let from = append(database, extension);
        let to = append(&aside, extension);
        if from.exists() {
            let _ = std::fs::remove_file(&to);
            std::fs::rename(&from, &to).map_err(io_error("putting the newer database aside"))?;
        }
    }
    std::fs::copy(&copy, database).map_err(io_error("restoring the copy of the database"))?;
    Ok(Restoration::Restored)
}

/// `path` followed by `text`, without a separator.
fn append(path: &Path, text: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(text);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with a fake executable, `name`, holding `content`.
    fn executable_in(folder: &Path, name: &str, content: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn appends_a_suffix_to_a_name_with_dots() {
        let path = Path::new("/bin/prisme-v0.20.0-linux-x86_64");
        assert_eq!(
            with_suffix(path, "old"),
            Path::new("/bin/prisme-v0.20.0-linux-x86_64.old")
        );
    }

    #[test]
    fn replaces_the_executable_and_keeps_the_old_one() {
        let folder = tempfile::tempdir().unwrap();
        let executable = executable_in(folder.path(), "prisme", "old version");
        let new = executable_in(folder.path(), "downloaded", "new version");
        install_executable(&executable, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&executable).unwrap(), "new version");
        assert_eq!(
            std::fs::read_to_string(with_suffix(&executable, "old")).unwrap(),
            "old version"
        );
        // Nothing staged is left, and the download itself is untouched.
        assert!(!with_suffix(&executable, "new").exists());
        assert!(new.exists());
    }

    #[test]
    fn keeps_only_the_last_old_executable() {
        let folder = tempfile::tempdir().unwrap();
        let executable = executable_in(folder.path(), "prisme", "v1");
        let second = executable_in(folder.path(), "second", "v2");
        let third = executable_in(folder.path(), "third", "v3");
        install_executable(&executable, &second).unwrap();
        install_executable(&executable, &third).unwrap();
        assert_eq!(std::fs::read_to_string(&executable).unwrap(), "v3");
        assert_eq!(
            std::fs::read_to_string(with_suffix(&executable, "old")).unwrap(),
            "v2"
        );
    }

    #[test]
    fn leaves_the_executable_alone_when_the_new_one_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let executable = executable_in(folder.path(), "prisme", "old version");
        let outcome = install_executable(&executable, &folder.path().join("absent"));
        assert!(outcome.is_err());
        assert_eq!(std::fs::read_to_string(&executable).unwrap(), "old version");
        assert!(!with_suffix(&executable, "old").exists());
    }

    #[test]
    fn goes_back_to_the_previous_executable() {
        let folder = tempfile::tempdir().unwrap();
        let executable = executable_in(folder.path(), "prisme", "old version");
        let new = executable_in(folder.path(), "downloaded", "new version");
        install_executable(&executable, &new).unwrap();
        revert_executable(&executable).unwrap();
        assert_eq!(std::fs::read_to_string(&executable).unwrap(), "old version");
        let failed = with_suffix(&executable, "failed");
        assert_eq!(std::fs::read_to_string(&failed).unwrap(), "new version");
        clean_leftovers(&executable);
        assert!(!failed.exists());
    }

    #[test]
    fn cannot_go_back_without_an_old_executable() {
        let folder = tempfile::tempdir().unwrap();
        let executable = executable_in(folder.path(), "prisme", "only version");
        assert!(revert_executable(&executable).is_err());
        assert_eq!(
            std::fs::read_to_string(&executable).unwrap(),
            "only version"
        );
    }

    /// Writes a database file at `schema` migrations, with a row that names it.
    fn database_at(path: &Path, label: &str) -> Connection {
        let connection = store::open(path).unwrap();
        connection
            .execute(
                "UPDATE server_settings SET listen_port = ?1",
                [label.len() as i64 + 1000],
            )
            .unwrap();
        connection
    }

    #[test]
    fn copies_the_database_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let db = database_at(&folder.path().join(store::FILE_NAME), "abc");
        let previous = previous_folder(&folder.path().join(FOLDER));
        backup_database(&db, &previous).unwrap();
        let copy = Connection::open(database_copy(&previous)).unwrap();
        let port: i64 = copy
            .query_row("SELECT listen_port FROM server_settings", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(port, 1003);
        // A second backup replaces the first (its file closed first: a file
        // in use cannot be deleted on Windows).
        drop(copy);
        backup_database(&db, &previous).unwrap();
    }

    #[test]
    fn leaves_a_database_that_is_not_newer_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(store::FILE_NAME);
        drop(database_at(&path, "abc"));
        assert_eq!(
            restore_if_newer(&path, &folder.path().join(FOLDER)).unwrap(),
            Restoration::NotNeeded
        );
        // No database yet (first launch): nothing to restore either.
        assert_eq!(
            restore_if_newer(&folder.path().join("none.db"), folder.path()).unwrap(),
            Restoration::NotNeeded
        );
    }

    /// Makes `path` look written by a newer version: its schema is one
    /// migration beyond the last one known.
    fn make_newer(path: &Path) {
        let connection = Connection::open(path).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        connection
            .pragma_update(None, "user_version", version + 1)
            .unwrap();
    }

    #[test]
    fn restores_the_copy_in_place_of_a_newer_database() {
        let folder = tempfile::tempdir().unwrap();
        let updates = folder.path().join(FOLDER);
        let path = folder.path().join(store::FILE_NAME);
        let db = database_at(&path, "abc");
        backup_database(&db, &previous_folder(&updates)).unwrap();
        db.execute("UPDATE server_settings SET listen_port = 2000", [])
            .unwrap();
        drop(db);
        make_newer(&path);

        assert_eq!(
            restore_if_newer(&path, &updates).unwrap(),
            Restoration::Restored
        );
        let restored = store::open(&path).unwrap();
        let port: i64 = restored
            .query_row("SELECT listen_port FROM server_settings", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(port, 1003);
        // The newer one is kept aside.
        assert!(with_suffix(&path, "newer").is_file());
    }

    #[test]
    fn refuses_a_newer_database_without_a_copy() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(store::FILE_NAME);
        drop(database_at(&path, "abc"));
        make_newer(&path);
        assert!(matches!(
            restore_if_newer(&path, &folder.path().join(FOLDER)),
            Err(FilesError::NewerWithoutCopy)
        ));
        // Untouched.
        assert!(path.is_file());
    }

    #[test]
    fn tells_whether_a_revert_is_possible() {
        let folder = tempfile::tempdir().unwrap();
        let updates = folder.path().join(FOLDER);
        let executable = executable_in(folder.path(), "prisme", "v1");
        assert!(!can_revert(&executable, &updates));
        let new = executable_in(folder.path(), "downloaded", "v2");
        install_executable(&executable, &new).unwrap();
        assert!(!can_revert(&executable, &updates));
        let db = database_at(&folder.path().join(store::FILE_NAME), "abc");
        backup_database(&db, &previous_folder(&updates)).unwrap();
        assert!(can_revert(&executable, &updates));
    }
}
