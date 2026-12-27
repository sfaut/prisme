//! The databases of a DuckDB connection (`files::FileDatabases`): its main
//! database, opened with its instance, and those attached to it, each a
//! catalog of the instance (`docs/roadmaps/DUCKDB.md`, decisions 7 to 12).
//!
//! The main database takes the name DuckDB gives a file, its name without
//! extension, `memory` in memory (decision 10), given as its alias when the
//! instance attaches it: a copy of a remote file in the cache keeps the
//! name of the file of its URL. The databases attached belong to the
//! instance, common to the sessions of its key (decision 8): a database a
//! session attaches that another one already attached, to the same file, is
//! the same. A read-only instance (`access_mode = READ_ONLY`) attaches only
//! read-only databases (decision 12); a copy of a remote file is read-only.
//!
//! A database is copied into a new file by attaching it, then
//! `COPY FROM DATABASE`, then detaching it (decision 22).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use duckdb_neo::environment::{Environment, StorageLocation};
use duckdb_neo::instance::{AttachBuilder, Instance, InstanceBuilder};

use super::failure::cause;
use super::session::DuckdbConnection;
use super::values::texts;
use crate::api::{ConnectorError, DatabaseStatus, FileDatabase, FilesAccess};
use crate::failure::ConnectFailure;
use crate::files::{FileDatabases, Planned};
use crate::location::{Local, Location, Scheme};
use crate::quoting::{literal, quoted_name};

/// Name of the main database in memory, as DuckDB names it.
pub(super) const MEMORY: &str = "memory";

/// Names DuckDB keeps for itself, which it suffixes with `_db` when a file
/// bears one, whatever its case (measured on 2026-12-03, DuckDB 2.0.1).
const KEPT_NAMES: [&str; 3] = ["main", "temp", "system"];

/// Name DuckDB gives the database of the file `file`: its name up to its
/// first dot, its leading dots skipped (`shop.v2.duckdb` gives `shop`,
/// `.hidden.duckdb` gives `hidden`), `main.duckdb` giving `main_db`.
fn database_name(file: &str) -> Option<String> {
    file.split('.')
        .find(|piece| !piece.is_empty())
        .map(unreserved)
}

/// `name`, suffixed with `_db` when DuckDB keeps it for itself.
fn unreserved(name: &str) -> String {
    if KEPT_NAMES
        .iter()
        .any(|kept| kept.eq_ignore_ascii_case(name))
    {
        format!("{name}_db")
    } else {
        name.to_string()
    }
}

/// Name of the catalog of the main database at `location`
/// (`docs/roadmaps/DUCKDB.md`, decisions 10, 34 and 45): the name DuckDB gives
/// its file, that of the file of its URL for a remote database, whatever
/// the name of its copy in the cache; a URL whose path ends without a file
/// name takes its last segment that is not empty, else the name of its
/// host; `memory` in memory.
pub(super) fn main_catalog(location: &Location) -> String {
    let name = match location.scheme {
        Scheme::Memory => None,
        Scheme::File => location
            .address
            .rsplit(['/', '\\'])
            .find(|segment| !segment.is_empty())
            .and_then(database_name),
        Scheme::Http | Scheme::Https => url::Url::parse(&location.address).ok().and_then(|url| {
            let last = url
                .path_segments()
                .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
                .map(decoded);
            last.as_deref()
                .and_then(database_name)
                .or_else(|| url.host_str().map(unreserved))
        }),
    };
    name.unwrap_or_else(|| MEMORY.to_string())
}

/// `segment` of the path of a URL, its escapes (`%C3%A9`) decoded.
fn decoded(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| segment.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where the library opens the local form `local`.
fn storage(local: &Local) -> StorageLocation {
    match local {
        Local::File { path, .. } => StorageLocation::OnDisk(path.to_string_lossy().into_owned()),
        Local::Memory => StorageLocation::InMemory,
    }
}

/// Whether the database of `local` is read-only whatever the mode of its
/// instance, `None` when it takes that mode: a copy always is, and a
/// database in memory never is, as DuckDB refuses to open one read-only,
/// which a read-only instance would do by default.
fn mode(local: &Local) -> Option<bool> {
    match local {
        Local::File { read_only, .. } => read_only.then_some(true),
        Local::Memory => Some(false),
    }
}

/// Settings of the extensions of every instance (`docs/roadmaps/DUCKDB.md`,
/// decision 1): none installed by itself, those installed loaded on their
/// first use, neither the repository `community` nor an unsigned one.
const EXTENSION_SETTINGS: [(&str, &str); 4] = [
    ("autoinstall_known_extensions", "false"),
    ("autoload_known_extensions", "true"),
    ("allow_community_extensions", "false"),
    ("allow_unsigned_extensions", "false"),
];

/// Opens an instance in `environment`, read-only or not, its extensions set
/// as `access` asks, its main database `local` attached under the name
/// `name`.
///
/// # Errors
///
/// Fails if the library refuses the instance or the database.
pub(super) fn open_instance(
    environment: &Environment,
    local: &Local,
    name: &str,
    read_only: bool,
    access: &FilesAccess,
) -> duckdb_neo::Result<Instance> {
    let mut builder = InstanceBuilder::new().options(EXTENSION_SETTINGS);
    if let Some(folder) = &access.extensions_dir {
        builder = builder.option("extension_directory", folder.to_string_lossy());
    }
    if let Some(folder) = &access.secrets_dir {
        builder = builder.option("secret_directory", folder.to_string_lossy());
    }
    if read_only {
        builder = builder.option("access_mode", "READ_ONLY");
    }
    let instance = builder.build(environment)?;
    let mut main = AttachBuilder::new(storage(local))
        .alias(name)
        .make_default();
    if let Some(read_only) = mode(local) {
        main = main.option("read_only", read_only.to_string());
    }
    instance.attach(main)?;
    Ok(instance)
}

impl DuckdbConnection {
    /// State of the open database `name`: its size, and whether it is
    /// read-only.
    fn state(&self, name: &str) -> duckdb_neo::Result<Option<DatabaseStatus>> {
        let rows = texts(
            &self.connection,
            "SELECT d.readonly, s.block_size * s.total_blocks \
             FROM duckdb_databases() d JOIN pragma_database_size() s USING (database_name) \
             WHERE d.database_name = $1",
            &[name],
        )?;
        Ok(rows.into_iter().next().map(|row| DatabaseStatus::Open {
            bytes: row[1]
                .as_deref()
                .and_then(|bytes| bytes.parse().ok())
                .unwrap_or(0),
            // DuckDB keeps a write-ahead log for every file: an open point of
            // `docs/roadmaps/DUCKDB.md` settles what the state shows instead.
            journal_mode: String::new(),
            read_only: row[0].as_deref() == Some("true"),
        }))
    }

    /// File of the database `name` in the list of the library, empty in
    /// memory, `None` if no database has that name.
    fn file_of(&self, name: &str) -> duckdb_neo::Result<Option<String>> {
        let rows = texts(
            &self.connection,
            "SELECT coalesce(path, '') FROM duckdb_databases() WHERE database_name = $1",
            &[name],
        )?;
        Ok(rows
            .into_iter()
            .next()
            .map(|row| row.into_iter().next().flatten().unwrap_or_default()))
    }

    /// Attaches `local` under the name `name`, unless the instance already
    /// has it there.
    fn attach_local(&self, local: &Local, name: &str) -> duckdb_neo::Result<()> {
        let file = match local {
            Local::File { path, .. } => path.to_string_lossy().into_owned(),
            Local::Memory => String::new(),
        };
        if self
            .file_of(name)?
            .is_some_and(|attached| same_file(&attached, &file))
        {
            return Ok(());
        }
        let source = match local {
            Local::File { .. } => literal(&file),
            Local::Memory => literal(":memory:"),
        };
        let options = match mode(local) {
            Some(true) => " (READ_ONLY)",
            Some(false) => " (READ_WRITE)",
            None => "",
        };
        texts(
            &self.connection,
            &format!("ATTACH {source} AS {}{options}", quoted_name(name)),
            &[],
        )?;
        Ok(())
    }
}

/// Are `attached` and `file` the same file, the list of the library giving
/// its own form of a path?
fn same_file(attached: &str, file: &str) -> bool {
    if attached.is_empty() || file.is_empty() {
        return attached.is_empty() && file.is_empty();
    }
    match (
        Path::new(attached).canonicalize(),
        Path::new(file).canonicalize(),
    ) {
        (Ok(attached), Ok(file)) => attached == file,
        _ => attached == file,
    }
}

impl FileDatabases for DuckdbConnection {
    fn main_state(&self, main: &FileDatabase) -> Result<DatabaseStatus, ConnectorError> {
        let opening =
            |error| ConnectorError::Connect(ConnectFailure::opening(&main.location, &error));
        self.state(&self.main)
            .map_err(opening)?
            .ok_or(ConnectorError::Unsupported(
                "a main database missing from its instance",
            ))
    }

    /// The databases of the instance, the main one first, then in the order
    /// they were attached; neither `system` nor `temp`.
    fn listed(&self) -> Result<Vec<(String, String)>, ConnectorError> {
        let rows = texts(
            &self.connection,
            "SELECT database_name, coalesce(path, '') FROM duckdb_databases() \
             WHERE NOT internal ORDER BY database_name <> $1, database_oid",
            &[&self.main],
        )?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let mut row = row.into_iter().map(Option::unwrap_or_default);
                (
                    row.next().unwrap_or_default(),
                    row.next().unwrap_or_default(),
                )
            })
            .collect())
    }

    fn attach(&self, database: &Planned, _key: &str) -> DatabaseStatus {
        let local = match &database.local {
            Ok(local) => local,
            Err(failure) => {
                return DatabaseStatus::Unavailable {
                    failure: failure.clone(),
                };
            }
        };
        let name = database.database.alias.as_str();
        let location = &database.database.location;
        let opened = self
            .attach_local(local, name)
            .and_then(|()| self.state(name));
        match opened {
            Ok(Some(status)) => status,
            Ok(None) => DatabaseStatus::Unavailable {
                failure: ConnectFailure::FileUnreadable {
                    location: location.input().to_string(),
                    cause: crate::failure::FailureCause::Driver {
                        message: format!("{name} is not in the list of the databases"),
                    },
                },
            },
            Err(error) => DatabaseStatus::Unavailable {
                failure: ConnectFailure::opening(location, &error),
            },
        }
    }

    /// Loads the extensions that read files, installing them if `access`
    /// allows it, then allows the folders of `access` and `files` and turns
    /// the external access off, for the life of the instance: DuckDB changes
    /// neither once it is off, and installs or loads no extension then
    /// (`docs/roadmaps/DUCKDB.md`, decisions 43 and 52). An instance another
    /// session restricted is left as it is.
    fn restrict(&mut self, access: &FilesAccess, files: &[PathBuf]) -> Result<(), ConnectorError> {
        let Some(folders) = &access.allowed_folders else {
            return Ok(());
        };
        let instance = Arc::clone(&self.instance);
        let _restricting = instance.restriction();
        let open = texts(
            &self.connection,
            "SELECT current_setting('enable_external_access')",
            &[],
        )?;
        if open.first().and_then(|row| row[0].as_deref()) == Some("false") {
            return Ok(());
        }
        self.prepare_extensions(access.install_extensions);
        // Unread, the list is asked of DuckDB, which then refuses it: the
        // navigator shows the failure.
        if let Ok(extensions) = super::extensions::read(&self.connection) {
            instance.keep_extensions(extensions);
        }
        let list = |paths: &[PathBuf]| {
            let items: Vec<String> = paths
                .iter()
                .map(|path| literal(&path.to_string_lossy()))
                .collect();
            format!("[{}]", items.join(", "))
        };
        for sql in [
            format!("SET GLOBAL allowed_directories = {}", list(folders)),
            format!("SET GLOBAL allowed_paths = {}", list(files)),
            "SET GLOBAL enable_external_access = false".to_string(),
        ] {
            texts(&self.connection, &sql, &[])?;
        }
        Ok(())
    }

    fn detach(&self, name: &str) -> Result<(), ConnectorError> {
        texts(
            &self.connection,
            &format!("DETACH {}", quoted_name(name)),
            &[],
        )?;
        Ok(())
    }

    /// Copies the database `name` into the file at `path`, reserved empty:
    /// an empty file is not a DuckDB database, so it is removed before the
    /// library creates the file, and removed again if the copy fails.
    fn backup(&self, name: &str, path: &Path) -> Result<(), ConnectorError> {
        let target = format!("prisme_backup_{}", std::process::id());
        let copy = || -> duckdb_neo::Result<()> {
            let _ = std::fs::remove_file(path);
            texts(
                &self.connection,
                &format!(
                    "ATTACH {} AS {}",
                    literal(&path.to_string_lossy()),
                    quoted_name(&target)
                ),
                &[],
            )?;
            let copied = texts(
                &self.connection,
                &format!(
                    "COPY FROM DATABASE {} TO {}",
                    quoted_name(name),
                    quoted_name(&target)
                ),
                &[],
            );
            let detached = texts(
                &self.connection,
                &format!("DETACH {}", quoted_name(&target)),
                &[],
            );
            copied?;
            detached?;
            Ok(())
        };
        copy().map_err(|error| {
            let _ = std::fs::remove_file(path);
            ConnectorError::Query(cause(&error))
        })
    }
}

#[cfg(test)]
mod tests {
    use duckdb_neo::Parameters;

    use super::super::instances::Shared;
    use super::*;

    #[test]
    fn copies_a_database_into_a_new_file() {
        let environment = Environment::new().unwrap();
        let instance = Arc::new(Shared::new(
            open_instance(
                &environment,
                &Local::Memory,
                MEMORY,
                false,
                &FilesAccess::default(),
            )
            .unwrap(),
        ));
        let session = DuckdbConnection {
            connection: instance.instance.connect().unwrap(),
            instance,
            main: MEMORY.to_string(),
            zoned_text: crate::api::ZonedText::Session,
        };
        session
            .connection
            .execute(
                "CREATE TABLE t AS SELECT range AS i FROM range(3)",
                Parameters::None,
            )
            .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("copy.duckdb");
        // Reserved empty, as `files::backup` does.
        std::fs::File::create(&path).unwrap();
        session.backup(MEMORY, &path).unwrap();
        assert_eq!(session.listed().unwrap().len(), 1);
        let copy = environment
            .open(StorageLocation::OnDisk(path.to_string_lossy().into_owned()))
            .unwrap()
            .connect()
            .unwrap();
        assert_eq!(
            texts(&copy, "SELECT count(*) FROM t", &[]).unwrap(),
            [[Some("3".to_string())]]
        );
    }

    fn location(scheme: Scheme, address: &str) -> Location {
        Location {
            scheme,
            address: address.to_string(),
        }
    }

    #[test]
    fn names_the_main_catalog_after_its_file() {
        assert_eq!(main_catalog(&location(Scheme::Memory, "")), "memory");
        assert_eq!(
            main_catalog(&location(Scheme::File, "C:\\data\\shop.duckdb")),
            "shop"
        );
        assert_eq!(
            main_catalog(&location(Scheme::File, "/data/sales.2026.duckdb")),
            "sales"
        );
        assert_eq!(
            main_catalog(&location(
                Scheme::Https,
                "https://example.com/files/stock.duckdb?v=2"
            )),
            "stock"
        );
        assert_eq!(
            main_catalog(&location(Scheme::Https, "https://example.com/data/sales/")),
            "sales"
        );
        assert_eq!(
            main_catalog(&location(Scheme::Http, "http://example.com/")),
            "example.com"
        );
        assert_eq!(
            main_catalog(&location(
                Scheme::Https,
                "https://example.com/caf%C3%A9.duckdb"
            )),
            "café"
        );
        assert_eq!(
            main_catalog(&location(Scheme::Https, "https://example.com/a&b=c.duckdb")),
            "a&b=c"
        );
        for (file, name) in [
            ("main.duckdb", "main_db"),
            ("Temp.x.duckdb", "Temp_db"),
            ("SYSTEM.duckdb", "SYSTEM_db"),
            ("memory.duckdb", "memory"),
            (".hidden.duckdb", "hidden"),
        ] {
            assert_eq!(
                main_catalog(&location(Scheme::File, &format!("/data/{file}"))),
                name
            );
        }
    }
}
