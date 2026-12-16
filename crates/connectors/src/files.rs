//! Sources held in files (SQLite, later DuckDB): what their connectors share
//! above their library.
//!
//! A source of the family is a main database and the databases attached to
//! it, each at a location. Before a connection opens, each database takes
//! the local form its library opens (`plan`, on the async side, as a remote
//! file is copied into the cache first). A session then keeps the databases
//! it attached itself (`KnownDatabases`), to give back their location when
//! it lists the databases of its connection: those attached in SQL have only
//! the file the library lists. Attaching, detaching, listing and copying a
//! database run on the thread of the connection (`blocking::Guarded`), each
//! through the statements of its engine (`FileEngine`). A source whose main
//! database cannot be opened is still tested, its other databases attached
//! to a main database in memory (`probe`). The driver and the session of
//! every engine of the family are written once over its `FileEngine`
//! (`session`).

use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::{
    AttachedDatabase, Capabilities, ConnectorError, DatabaseState, DatabaseStatus, DialectOptions,
    Engine, ExtensionInfo, FileDatabase, FileFormat, FilesAccess, FilesRules, FilesSettings,
    Namespace, OpenOptions, ProgressReader, Settings, SourceInfo, Target, TransactionState,
};
use crate::blocking::{Ending, Guarded, HeadSender, Interrupt, RowSender};
use crate::catalog::{ColumnInfo, NamespaceInfo, ObjectInfo, TableDetails};
use crate::failure::{ConnectFailure, FailureCause};
use crate::flavor::Flavor;
use crate::location::{Local, Location, LocationError, Remote, Scheme, locations};

mod session;

pub(crate) use session::FilesDriver;

/// An engine whose sources are held in files, and whose library blocks:
/// what it is, and how a connection opens on its main database. The other
/// concerns are traits of its connection (`BlockingSession`,
/// `FileDatabases`, `BlockingCatalog`); the driver, the session and the
/// catalog reader of `api` are written once over them (`FilesDriver`,
/// `FilesSession`).
pub(crate) trait FileEngine: Send + Sync + 'static {
    /// Connection of the library, held by the thread of a session.
    type Connection: BlockingSession
        + FileDatabases
        + BlockingCatalog
        + BlockingFiles
        + BlockingExtensions
        + 'static;

    /// The engine.
    const ENGINE: Engine;
    /// Name of the threads of its connections.
    const THREAD: &'static str;

    /// What the engine can do.
    fn capabilities() -> Capabilities;

    /// Rules of its databases.
    fn rules() -> FilesRules;

    /// Namespace a session of `target` opens on: that of its main database.
    fn namespace(target: &Target) -> Option<Namespace>;

    /// Flavor of its sources.
    fn flavor() -> Flavor;

    /// Version of its library.
    fn version() -> String;

    /// Lexical settings of every session.
    fn dialect_options() -> DialectOptions;

    /// Statements that read the file at `path` (`Driver::file_reading`).
    ///
    /// # Errors
    ///
    /// `Unsupported` for a format it does not read.
    fn file_reading(path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError>;

    /// Opens a connection on the main database `main`, in its local form
    /// `local`, as `options` ask (read-only or not, time zone...), the
    /// extensions as `access` sets them, its databases in memory named by
    /// `key` (the key of the session).
    ///
    /// # Errors
    ///
    /// Fails if the library cannot open it (`ConnectorError::Connect`), or
    /// refuses a setting of `options` or `access`.
    fn connect(
        main: &FileDatabase,
        local: &Local,
        access: &FilesAccess,
        options: &OpenOptions,
        key: &str,
    ) -> Result<Self::Connection, ConnectorError>;

    /// Once a session of `target` opened with `options`: SQLite refreshes
    /// the statistics of its files there.
    fn opened(target: &Target, options: &OpenOptions);

    /// Makes the empty file at `path`, just created, a database of the
    /// engine: nothing to do for SQLite, whose empty file is an empty
    /// database.
    ///
    /// # Errors
    ///
    /// Fails with the message of the library if it cannot write it.
    fn initialize(path: &Path) -> Result<(), String>;
}

/// A connection of a library that blocks, as a session uses it, on the
/// thread of the connection: the counterpart of `api::Session`.
pub(crate) trait BlockingSession {
    /// What a statement wrote, read once it ran.
    type Ending: Ending;
    /// Interruption of the running statement, from another thread.
    type Handle: Interrupt;

    /// Interruption of the statements of the connection.
    fn interrupt_handle(&self) -> Self::Handle;

    /// Reader of the progress of the statements of the connection, from
    /// another thread.
    ///
    /// # Errors
    ///
    /// Fails if the engine refuses to follow the progress of the connection.
    fn progress_reader(&self) -> Result<Arc<dyn ProgressReader>, ConnectorError>;

    /// Runs a statement of the target to its end, its rows dropped.
    ///
    /// # Errors
    ///
    /// Fails with the cause of its failure.
    fn run_to_end(&self, sql: &str) -> Result<(), FailureCause>;

    /// Refuses the text `sql` before it runs, when the engine would read it
    /// otherwise than its user means, given the databases the session
    /// attached (`known`).
    ///
    /// # Errors
    ///
    /// Fails with the reason of the refusal.
    fn check_text(known: &KnownDatabases, sql: &str) -> Result<(), ConnectorError>;

    /// Runs `sql`: sends its head through `head`, then its other rows and
    /// its end through `rows` (`blocking::Guarded::execute`).
    fn execute(&mut self, sql: &str, head: HeadSender<Self::Ending>, rows: RowSender<Self::Ending>);

    /// State of the transaction.
    ///
    /// # Errors
    ///
    /// Fails if the engine cannot tell.
    fn transaction_state(&mut self) -> Result<TransactionState, ConnectorError>;

    /// Current namespace, read only for an engine that changes namespaces
    /// (`Capabilities::switch_namespace`).
    ///
    /// # Errors
    ///
    /// Fails if the engine cannot tell.
    fn current_namespace(&mut self) -> Result<Option<Namespace>, ConnectorError>;

    /// Makes `namespace` the current namespace, called only for an engine
    /// that changes namespaces.
    ///
    /// # Errors
    ///
    /// Fails if the engine refuses it.
    fn switch_namespace(&mut self, namespace: &Namespace) -> Result<(), ConnectorError>;
}

/// The databases of a connection held in files: the main one, and those
/// attached to it.
pub(crate) trait FileDatabases {
    /// State of the main database `main`.
    ///
    /// # Errors
    ///
    /// Fails if it is not a database (`ConnectorError::Connect`).
    fn main_state(&self, main: &FileDatabase) -> Result<DatabaseStatus, ConnectorError>;

    /// Databases attached, the main one first, each with its name and the
    /// file the library lists for it (empty in memory).
    ///
    /// # Errors
    ///
    /// Fails if the library cannot list them.
    fn listed(&self) -> Result<Vec<(String, String)>, ConnectorError>;

    /// Attaches `database`, its databases in memory named by `key`, and
    /// tells its state: open, or why not.
    fn attach(&self, database: &Planned, key: &str) -> DatabaseStatus;

    /// Detaches the database `name`.
    ///
    /// # Errors
    ///
    /// Fails if the library refuses it.
    fn detach(&self, name: &str) -> Result<(), ConnectorError>;

    /// Restricts the files its statements reach to the allowed folders of
    /// `access` and to `files`, those of its databases, once they are
    /// attached (`Reach`); with no allowed folders, sets what reads files
    /// without a restriction.
    ///
    /// # Errors
    ///
    /// Fails if the library refuses the restriction.
    fn restrict(&mut self, access: &FilesAccess, files: &[PathBuf]) -> Result<(), ConnectorError>;

    /// Copies the database `name` into the file at `path`, reserved by
    /// `reserve`.
    ///
    /// # Errors
    ///
    /// Fails if the copy fails; the file is then removed.
    fn backup(&self, name: &str, path: &Path) -> Result<(), ConnectorError>;
}

/// Files the statements of a restricted session reach: those of the
/// allowed folders, and those of its databases.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// Allowed folders: every file under them.
    pub folders: Vec<PathBuf>,
    /// Files of the databases of the source, wherever they are.
    pub files: Vec<PathBuf>,
}

impl Reach {
    /// What the statements of a session reach with `access`, the files of
    /// its databases being `files`; `None` when the source restricts
    /// nothing.
    pub fn of(access: &FilesAccess, files: &[PathBuf]) -> Option<Self> {
        access.allowed_folders.as_ref().map(|folders| Self {
            folders: folders.clone(),
            files: files.to_vec(),
        })
    }

    /// Is the file at `path` reached: an absolute path, without `..`, one
    /// of the files or under an allowed folder? A `.` inside the path is
    /// dropped by its components; the others are compared as written: a
    /// path written otherwise (another case, a short name, `\\?\`) is
    /// refused.
    pub fn allows(&self, path: &Path) -> bool {
        path.is_absolute()
            && !path
                .components()
                .any(|component| component == Component::ParentDir)
            && (self.files.iter().any(|file| file == path)
                || self.folders.iter().any(|folder| path.starts_with(folder)))
    }
}

/// Catalog read on a connection of a library that blocks: the counterpart
/// of `api::CatalogReader`.
pub(crate) trait BlockingCatalog {
    /// Namespaces of the catalog.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read.
    fn namespaces(&mut self) -> Result<Vec<NamespaceInfo>, ConnectorError>;

    /// Objects of the namespace `namespace`.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read.
    fn objects(&mut self, namespace: &Namespace) -> Result<Vec<ObjectInfo>, ConnectorError>;

    /// Details of the tables of the namespace `namespace`.
    ///
    /// # Errors
    ///
    /// Fails if the catalog cannot be read.
    fn details(&mut self, namespace: &Namespace) -> Result<Vec<TableDetails>, ConnectorError>;
}

/// Files of the allowed folders, read on a connection of a library that
/// blocks: the counterpart of `api::FileReader`.
pub(crate) trait BlockingFiles {
    /// Columns of the file at `path`, of the format `format`.
    ///
    /// # Errors
    ///
    /// Fails if the engine cannot read the file.
    fn file_columns(
        &mut self,
        path: &Path,
        format: FileFormat,
    ) -> Result<Vec<ColumnInfo>, ConnectorError>;

    /// Extension the engine lacks to read a file of `format`, not loaded in
    /// the session; `None` when it reads it as it is.
    ///
    /// # Errors
    ///
    /// Fails if the engine cannot tell.
    fn missing_extension(&mut self, format: FileFormat) -> Result<Option<String>, ConnectorError>;
}

/// Extensions of the engine, read on a connection of a library that blocks:
/// the counterpart of `api::ExtensionReader`.
pub(crate) trait BlockingExtensions {
    /// Every extension the engine knows, those installed first, then by
    /// name.
    ///
    /// # Errors
    ///
    /// Fails if the engine cannot tell, or has no extensions.
    fn extensions(&mut self) -> Result<Vec<ExtensionInfo>, ConnectorError>;
}

/// A database of the settings, in the form the library opens.
#[derive(Debug, Clone)]
pub(crate) struct Planned {
    /// Name and location of the database.
    pub database: FileDatabase,
    /// Its local form, or why it cannot be reached.
    pub local: Result<Local, ConnectFailure>,
}

/// Local forms of the databases of `files`: a file as it is (it must
/// exist), a remote file copied into the cache, a database in memory.
pub(crate) async fn plan(files: &FilesSettings) -> Vec<Planned> {
    let mut planned = Vec::with_capacity(files.databases.len());
    for database in &files.databases {
        planned.push(plan_one(database, &files.remote).await);
    }
    planned
}

/// Local form of `database`, its remote file read within `remote`.
pub(crate) async fn plan_one(database: &FileDatabase, remote: &Remote) -> Planned {
    Planned {
        database: database.clone(),
        local: local_form(&database.location, remote).await,
    }
}

/// Local form of the database at `location`.
async fn local_form(location: &Location, remote: &Remote) -> Result<Local, ConnectFailure> {
    let provider = locations::of(location.scheme);
    let unreachable = |error| ConnectFailure::Location { error };
    // A local file is checked first: the library would not tell a missing
    // file from one it cannot open.
    if provider.capabilities().local {
        let report = provider
            .probe(location, remote)
            .await
            .map_err(unreachable)?;
        if !report.exists {
            return Err(ConnectFailure::FileNotFound {
                location: location.input().to_string(),
            });
        }
    }
    provider
        .materialize(location, remote)
        .await
        .map_err(unreachable)
}

/// Name of the resources of a connection outside any session: its own
/// databases in memory.
pub(crate) fn private_key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("connection-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Database a session attached itself, with the file its library lists for
/// it: a database attached again in SQL under its name, on another file, is
/// no longer it.
struct Known {
    /// The database, as the session attached it.
    database: FileDatabase,
    /// Its file in the list of the library.
    file: String,
}

/// Databases a session attached itself, at its opening and by `attach`,
/// still attached, their aliases compared by the rules of their engine.
pub(crate) struct KnownDatabases {
    /// Rules of the engine, for the comparison of the aliases.
    rules: FilesRules,
    /// The databases.
    known: Vec<Known>,
}

impl KnownDatabases {
    /// Databases of `states` that opened, each with its file in `listed`,
    /// the databases attached to the connection; `rules`, those of the
    /// engine, compare their aliases.
    pub(crate) fn of(
        rules: FilesRules,
        states: &[DatabaseState],
        listed: &[(String, String)],
    ) -> Self {
        let mut known = Self {
            rules,
            known: Vec::new(),
        };
        known.add(states, listed);
        known
    }

    /// Adds the databases of `states` that opened, each with its file in
    /// `listed`.
    fn add(&mut self, states: &[DatabaseState], listed: &[(String, String)]) {
        let rules = &self.rules;
        self.known.extend(
            states
                .iter()
                .filter(|state| matches!(state.status, DatabaseStatus::Open { .. }))
                .filter_map(|state| {
                    let (_, file) = listed
                        .iter()
                        .find(|(name, _)| rules.same_name(name, &state.alias))?;
                    Some(Known {
                        database: FileDatabase {
                            alias: state.alias.clone(),
                            location: state.location.clone(),
                        },
                        file: file.clone(),
                    })
                }),
        );
    }

    /// Location of the database `name` the session attached.
    pub(crate) fn location(&self, name: &str) -> Option<&Location> {
        self.known
            .iter()
            .find(|known| self.rules.same_name(&known.database.alias, name))
            .map(|known| &known.database.location)
    }

    /// Databases of `listed`, attached to a connection, with their location:
    /// that of the database the session attached itself under the name and
    /// to the file listed, else the file listed, else none: a database in
    /// memory attached in SQL, private to its connection.
    pub(crate) fn attached(&self, listed: Vec<(String, String)>) -> Vec<AttachedDatabase> {
        listed
            .into_iter()
            .map(|(alias, file)| {
                let own = self.known.iter().find(|known| {
                    self.rules.same_name(&known.database.alias, &alias) && known.file == file
                });
                let location = match own {
                    Some(known) => Some(known.database.location.clone()),
                    None if file.is_empty() => None,
                    None => Some(Location {
                        scheme: Scheme::File,
                        address: file,
                    }),
                };
                AttachedDatabase { alias, location }
            })
            .collect()
    }
}

/// Attaches `database` to the connection of `worker`, its remote file read
/// within `remote`, its databases in memory named by `key`, and keeps it in
/// `known` once open. A name the engine reserves is refused here, whether
/// the library refuses it or not (DuckDB attaches `memory` beside a main
/// database held in a file).
///
/// # Errors
///
/// Fails if the name is reserved, if the session was ended, or if the
/// databases cannot be listed.
pub(crate) async fn attach<E: FileEngine>(
    worker: &Guarded<E::Connection>,
    known: &mut KnownDatabases,
    database: &FileDatabase,
    remote: &Remote,
    key: &str,
) -> Result<DatabaseState, ConnectorError> {
    if known.rules.is_reserved(&database.alias) {
        return Err(ConnectorError::Query(FailureCause::Driver {
            message: format!("the name {} is reserved by the engine", database.alias),
        }));
    }
    let planned = plan_one(database, remote).await;
    let key = key.to_string();
    let status = worker
        .run(move |connection| Ok(connection.attach(&planned, &key)))
        .await?;
    let state = DatabaseState {
        alias: database.alias.clone(),
        location: database.location.clone(),
        status,
    };
    if matches!(state.status, DatabaseStatus::Open { .. }) {
        let listed = worker.run(|connection| connection.listed()).await?;
        known.add(std::slice::from_ref(&state), &listed);
    }
    Ok(state)
}

/// Detaches the database `name` from the connection of `worker`, and drops
/// it from `known`.
///
/// # Errors
///
/// Fails if the session was ended, or if the library refuses it.
pub(crate) async fn detach<E: FileEngine>(
    worker: &Guarded<E::Connection>,
    known: &mut KnownDatabases,
    name: &str,
) -> Result<(), ConnectorError> {
    let detached = name.to_string();
    worker
        .run(move |connection| connection.detach(&detached))
        .await?;
    let rules = known.rules.clone();
    known
        .known
        .retain(|known| !rules.same_name(&known.database.alias, name));
    Ok(())
}

/// Databases attached to the connection of `worker`, with their location.
///
/// # Errors
///
/// Fails if the session was ended, or if the databases cannot be listed.
pub(crate) async fn databases<E: FileEngine>(
    worker: &Guarded<E::Connection>,
    known: &KnownDatabases,
) -> Result<Vec<AttachedDatabase>, ConnectorError> {
    let listed = worker.run(|connection| connection.listed()).await?;
    Ok(known.attached(listed))
}

/// Copies the database `name` of the connection of `worker` into a new
/// file at `location`, reserved first: a file that exists is refused.
///
/// # Errors
///
/// Fails if the location cannot be created on this computer, if the file
/// exists, or if the copy fails.
pub(crate) async fn backup<E: FileEngine>(
    worker: &Guarded<E::Connection>,
    name: &str,
    location: &Location,
) -> Result<(), ConnectorError> {
    let path = reserve(location).await?;
    let name = name.to_string();
    worker
        .run(move |connection| connection.backup(&name, &path))
        .await
}

/// Reserves the new file at `location`, created empty: a location that
/// cannot be created on this computer, or a file that exists, is refused.
async fn reserve(location: &Location) -> Result<PathBuf, ConnectorError> {
    let provider = locations::of(location.scheme);
    if !provider.capabilities().creatable || !provider.capabilities().local {
        return Err(ConnectorError::Location(LocationError::NotCreatable {
            scheme: location.scheme,
        }));
    }
    provider
        .create(location)
        .await
        .map_err(ConnectorError::Location)?;
    Ok(PathBuf::from(&location.address))
}

/// Tests `target` by `open`, which opens a session on it and gives its
/// identity. A main database that cannot be opened (missing, to create, not
/// a database) gets its state, the others theirs, attached to a main
/// database in memory in its place; a session, though, does not open
/// without it.
///
/// # Errors
///
/// Fails if a statement of the target fails.
pub(crate) async fn probe<F, O>(target: &Target, open: O) -> Result<SourceInfo, ConnectorError>
where
    O: Fn(Target) -> F,
    F: Future<Output = Result<SourceInfo, ConnectorError>>,
{
    let failure = match open(target.clone()).await {
        Ok(info) => return Ok(info),
        Err(ConnectorError::Connect(failure)) => failure,
        Err(error) => return Err(error),
    };
    let mut standing = target.clone();
    let Settings::Files(files) = &mut standing.settings else {
        return Err(ConnectorError::Connect(failure));
    };
    let Some(main) = files.databases.first_mut() else {
        return Err(ConnectorError::Connect(failure));
    };
    let location = std::mem::replace(
        &mut main.location,
        Location {
            scheme: Scheme::Memory,
            address: String::new(),
        },
    );
    let mut info = open(standing).await?;
    if let Some(state) = info.databases.first_mut() {
        state.location = location;
        state.status = DatabaseStatus::Unavailable { failure };
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_the_allowed_folders_and_the_files_of_its_databases() {
        let root = if cfg!(windows) { "D:\\" } else { "/" };
        let path = |rest: &str| PathBuf::from(format!("{root}{rest}"));
        let access = FilesAccess {
            allowed_folders: Some(vec![path("data")]),
            ..FilesAccess::default()
        };
        assert_eq!(Reach::of(&FilesAccess::default(), &[]), None);
        let reach = Reach::of(&access, &[path("shop/main.db")]).unwrap();
        for reached in ["data/t.csv", "data/2026/t.csv", "shop/main.db"] {
            assert!(reach.allows(&path(reached)), "{reached}");
        }
        for refused in ["database/t.csv", "shop/other.db", "data/../shop/other.db"] {
            assert!(!reach.allows(&path(refused)), "{refused}");
        }
        assert!(!reach.allows(Path::new("data/t.csv")));
        // `.` inside a path names the same file.
        assert!(reach.allows(&path("data/./t.csv")));
    }

    fn open(alias: &str, scheme: Scheme, address: &str) -> DatabaseState {
        DatabaseState {
            alias: alias.to_string(),
            location: Location {
                scheme,
                address: address.to_string(),
            },
            status: DatabaseStatus::Open {
                bytes: 0,
                journal_mode: String::new(),
                read_only: false,
            },
        }
    }

    /// Rules of an engine whose names ignore their case or not.
    fn rules(names_ignore_case: bool) -> FilesRules {
        FilesRules {
            reserved_names: Vec::new(),
            attached_max: Some(10),
            names_ignore_case,
            statistics: false,
            file_formats: Vec::new(),
            database_extensions: Vec::new(),
        }
    }

    fn listed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, file)| (name.to_string(), file.to_string()))
            .collect()
    }

    #[test]
    fn gives_back_the_location_of_the_databases_it_attached() {
        let states = [
            open("main", Scheme::Memory, ""),
            open("sales", Scheme::Https, "https://example.com/sales.db"),
        ];
        let names = listed(&[("main", ""), ("sales", "C:/cache/1.db")]);
        let known = KnownDatabases::of(rules(true), &states, &names);
        assert_eq!(
            known.location("MAIN").map(|location| location.scheme),
            Some(Scheme::Memory)
        );
        let exact = KnownDatabases::of(rules(false), &states, &names);
        assert!(exact.location("MAIN").is_none());
        assert!(exact.location("main").is_some());
        let attached = known.attached(listed(&[
            ("main", ""),
            ("sales", "C:/cache/1.db"),
            ("other", "D:/other.db"),
            ("scratch", ""),
        ]));
        let locations: Vec<Option<&str>> = attached
            .iter()
            .map(|database| database.location.as_ref().map(|l| l.address.as_str()))
            .collect();
        assert_eq!(
            locations,
            [
                Some(""),
                Some("https://example.com/sales.db"),
                Some("D:/other.db"),
                None,
            ]
        );
    }

    #[test]
    fn forgets_a_database_attached_again_on_another_file() {
        let known = KnownDatabases::of(
            rules(true),
            &[open("sales", Scheme::File, "D:/sales.db")],
            &listed(&[("sales", "D:/sales.db")]),
        );
        let attached = known.attached(listed(&[("sales", "D:/elsewhere.db")]));
        assert_eq!(
            attached[0].location.as_ref().map(|l| l.address.as_str()),
            Some("D:/elsewhere.db")
        );
    }
}
