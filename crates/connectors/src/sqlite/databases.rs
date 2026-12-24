//! Statements of SQLite on the databases of a connection, on the thread of
//! the connection, once each database of the settings took its local form
//! (`files::plan`): opening the main database (`connect`), its state,
//! attaching, listing, detaching and copying the others; `SqliteFiles`
//! (`driver.rs`) gives them to the session of the family (`FileEngine`).
//!
//! The connection never creates a file: it opens without
//! `SQLITE_OPEN_CREATE`, which its attachments inherit
//! (`docs/reference/SQL-COMPARISON.md`, section 6). It names every database by a URI:
//! a file in the default file system of SQLite, which the URI names, as an
//! attachment would otherwise open in that of the main database (`memdb`
//! for a main database in memory); a remote copy read-only (`mode=ro`); a
//! database in memory in `memdb`. A database that cannot be attached is left out, its state
//! telling why; the main database is the only one whose failure fails the
//! opening.
//!
//! Once its databases are attached, a connection of a source with allowed
//! folders reaches no other file (`restrict`): the module `csv`
//! (`csv_table.rs`) reads only the files of `Reach`, and an authorizer
//! refuses an `ATTACH` of any other file, written in SQL or asked from the
//! navigator. Prisme names its own files by a literal for that check, as an
//! `ATTACH` by a parameter gives the authorizer no name.

use std::path::{Path, PathBuf};

use prisme_dialects::sqlite::files::{AttachedFile, attached_file, file_uri};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OpenFlags, ffi};

use super::MAIN_SCHEMA;
use crate::api::{ConnectorError, DatabaseStatus, FileDatabase, FilesAccess};
use crate::failure::ConnectFailure;
use crate::files::{FileDatabases, Planned, Reach};
use crate::location::Local;
use crate::quoting::literal;
use crate::sql_log::{self, traced_blocking};

/// Flags of a connection: read-write, or read-only for a read-only session;
/// never `SQLITE_OPEN_CREATE`; URIs read; one thread at a time.
fn flags(read_only: bool) -> OpenFlags {
    let mode = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    mode | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX
}

/// URI the library opens for the database `schema` in the local form
/// `local`: a file in the default file system, read-only for a copy; a
/// database of the `memdb` file system for a database in memory, named by
/// `key` (the key of the session) and by its schema, whatever its case.
pub(super) fn file_name(local: &Local, schema: &str, key: &str) -> String {
    match local {
        Local::File { path, read_only } => file_uri(&path.to_string_lossy(), *read_only),
        Local::Memory => format!(
            "file:/prisme/{}/{}?vfs=memdb",
            encoded(key),
            encoded(&schema.to_lowercase())
        ),
    }
}

/// Text written into a path of a URI, every reserved character encoded.
fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

/// Opens the main database at the file name `name`.
///
/// # Errors
///
/// Fails if the library cannot open it.
pub(super) fn connect(name: &str, read_only: bool) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(name, flags(read_only))
}

/// Attaches `database` to `connection`, and tells its state: open, or why
/// not. A file that is not a database is detached again.
pub(super) fn attach(connection: &Connection, database: &Planned, key: &str) -> DatabaseStatus {
    let local = match &database.local {
        Ok(local) => local,
        Err(failure) => {
            return DatabaseStatus::Unavailable {
                failure: failure.clone(),
            };
        }
    };
    let schema = database.database.alias.as_str();
    let location = &database.database.location;
    let name = file_name(local, schema, key);
    // A literal, which the authorizer reads (`restrict`).
    let sql = format!("ATTACH {} AS ?1", literal(&name));
    let attached = traced_blocking(&sql_log::bound(&sql, &[schema]), || {
        connection.execute(&sql, [schema])
    });
    if let Err(error) = attached {
        return DatabaseStatus::Unavailable {
            failure: ConnectFailure::opening(location, &error),
        };
    }
    match state(connection, schema) {
        Ok(status) => status,
        Err(error) => {
            let sql = "DETACH ?1";
            // Detached as it came: a failure leaves it attached, unreadable.
            let _ = traced_blocking(&sql_log::bound(sql, &[schema]), || {
                connection.execute(sql, [schema])
            });
            DatabaseStatus::Unavailable {
                failure: ConnectFailure::opening(location, &error),
            }
        }
    }
}

/// Databases attached to `connection`, the main one first, in the order of
/// their attachment, `temp` left out, each with the file SQLite lists for
/// it: empty for a database in memory, and for any database of a connection
/// whose main database is in `memdb`, unless its `ATTACH` named a file
/// system (`docs/reference/SQL-COMPARISON.md`, section 6).
pub(super) fn listed(connection: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    let sql = "SELECT name, file FROM pragma_database_list WHERE name <> 'temp' ORDER BY seq";
    traced_blocking(sql, || {
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    })
}

/// Detaches the database of the schema `schema`.
pub(super) fn detach(connection: &Connection, schema: &str) -> rusqlite::Result<()> {
    let sql = "DETACH ?1";
    traced_blocking(&sql_log::bound(sql, &[schema]), || {
        connection.execute(sql, [schema])
    })?;
    Ok(())
}

/// Copies the database of the schema `schema` into the file at `path`, which
/// exists, empty (`LocationProvider::create`): the file is removed again if
/// the copy fails.
pub(super) fn backup(connection: &Connection, schema: &str, path: &Path) -> rusqlite::Result<()> {
    let sql = format!("-- backup of {schema} into {}", path.display());
    let copied = traced_blocking(&sql, || {
        connection.backup(schema, path, None::<fn(rusqlite::backup::Progress)>)
    });
    if copied.is_err() {
        let _ = std::fs::remove_file(path);
    }
    copied
}

/// State of the open database `schema`: its size, its journal, and whether
/// it is read-only. Reading it reads the header of the file: a file that is
/// not a database fails here.
pub(super) fn state(connection: &Connection, schema: &str) -> rusqlite::Result<DatabaseStatus> {
    let sql = "SELECT (SELECT page_count FROM pragma_page_count(?1)) \
               * (SELECT page_size FROM pragma_page_size(?1)), \
               (SELECT journal_mode FROM pragma_journal_mode(?1))";
    let (bytes, journal_mode) = traced_blocking(&sql_log::bound(sql, &[schema]), || {
        connection.query_row(sql, [schema], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
    })?;
    Ok(DatabaseStatus::Open {
        bytes: u64::try_from(bytes).unwrap_or(0),
        journal_mode,
        read_only: connection.is_readonly(schema)?,
    })
}

/// Runs a statement of the target to its end, its rows dropped, and traces
/// it.
pub(super) fn run_to_end(connection: &Connection, sql: &str) -> rusqlite::Result<()> {
    traced_blocking(sql, || {
        let mut statement = connection.prepare(sql)?;
        let mut rows = statement.raw_query();
        while rows.next()?.is_some() {}
        Ok(())
    })
}

impl FileDatabases for Connection {
    fn main_state(&self, main: &FileDatabase) -> Result<DatabaseStatus, ConnectorError> {
        state(self, MAIN_SCHEMA).map_err(|error| {
            ConnectorError::Connect(ConnectFailure::opening(&main.location, &error))
        })
    }

    fn listed(&self) -> Result<Vec<(String, String)>, ConnectorError> {
        Ok(listed(self)?)
    }

    fn attach(&self, database: &Planned, key: &str) -> DatabaseStatus {
        attach(self, database, key)
    }

    fn detach(&self, name: &str) -> Result<(), ConnectorError> {
        Ok(detach(self, name)?)
    }

    /// Registers the module `csv`, its files limited to the reach of the
    /// session; with allowed folders, refuses besides any `ATTACH` of a
    /// file out of it.
    fn restrict(&mut self, access: &FilesAccess, files: &[PathBuf]) -> Result<(), ConnectorError> {
        let reach = Reach::of(access, files);
        super::csv_table::register(self, reach.clone())?;
        if let Some(reach) = reach {
            self.authorizer(Some(move |context: AuthContext<'_>| {
                match context.action {
                    AuthAction::Attach { filename } if !attachable(filename, &reach) => {
                        Authorization::Deny
                    }
                    // An `ATTACH` by an expression gives no name.
                    AuthAction::Unknown { code, .. } if code == ffi::SQLITE_ATTACH => {
                        Authorization::Deny
                    }
                    _ => Authorization::Allow,
                }
            }))?;
        }
        Ok(())
    }

    fn backup(&self, name: &str, path: &Path) -> Result<(), ConnectorError> {
        Ok(backup(self, name, path)?)
    }
}

/// Can a restricted connection attach the database named `name`: a
/// database in memory (`':memory:'`, `''` for a temporary one, a database
/// of Prisme in `memdb`), or a file `reach` allows, named by a path or by a
/// URI of the default file system (`mode=ro` of the remote copies
/// included)?
fn attachable(name: &str, reach: &Reach) -> bool {
    if name.is_empty() || (name.starts_with("file:/prisme/") && name.ends_with("?vfs=memdb")) {
        return true;
    }
    match attached_file(name.strip_suffix("&mode=ro").unwrap_or(name)) {
        Some(AttachedFile::Memory) => true,
        Some(AttachedFile::Path(path) | AttachedFile::Uri(path)) => reach.allows(Path::new(&path)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::files::private_key;

    #[test]
    fn names_the_file_of_each_local_form() {
        let file = |path: &str, read_only| {
            let local = Local::File {
                path: PathBuf::from(path),
                read_only,
            };
            file_name(&local, "main", "k")
        };
        if cfg!(windows) {
            assert_eq!(
                file(r"D:\data\a b#1%.db", false),
                "file:///D:/data/a%20b%231%25.db?vfs=win32"
            );
            assert_eq!(
                file(r"\\server\share\v.db", true),
                "file:////server/share/v.db?vfs=win32&mode=ro"
            );
        } else {
            assert_eq!(
                file("/data/a b#1%.db", false),
                "file:///data/a%20b%231%25.db?vfs=unix"
            );
            assert_eq!(file("/v.db", true), "file:///v.db?vfs=unix&mode=ro");
        }
        assert_eq!(
            file_name(&Local::Memory, "Other db", "s/1"),
            "file:/prisme/s%2F1/other+db?vfs=memdb"
        );
    }

    #[test]
    fn never_creates_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("missing.db");
        assert!(connect(&path.to_string_lossy(), false).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn shares_a_database_in_memory_by_its_key() {
        let name = file_name(&Local::Memory, "main", &private_key());
        let first = connect(&name, false).unwrap();
        first.execute_batch("CREATE TABLE m (x)").unwrap();
        let second = connect(&name, false).unwrap();
        assert!(second.prepare("SELECT x FROM m").is_ok());
        let other = connect(&file_name(&Local::Memory, "main", &private_key()), false).unwrap();
        assert!(other.prepare("SELECT x FROM m").is_err());
    }
}
