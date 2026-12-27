//! Contracts of the connectors: what the server asks of any engine, whatever
//! its driver (`docs/roadmaps/SQLITE.md`, section "Contracts").
//!
//! An engine is reached through its `Driver`, which the registry gives
//! (`drivers::of`): the driver tests a source (`probe`) and opens sessions on
//! it (`open`). A `Session` holds one connection to the source: it runs
//! statements, whose rows are read from a `Rows`, follows the transaction and
//! the current namespace, and gives a `CatalogReader`, which reads the
//! namespaces, the objects and the details of the tables of the source. A
//! `Canceller`, taken from the session, stops its running statement from
//! another task. Every engine implements these five traits, and the server
//! uses nothing else of it. What an engine can
//! do is told by its `Capabilities`, sent to the interface, which shows only
//! what the engine offers; an operation it cannot do fails with
//! `ConnectorError::Unsupported`.
//!
//! The methods return boxed futures: a trait with `async fn` cannot be used
//! behind `dyn` yet, and the server only knows the engines through `dyn`.
//! The server names no engine: it gets a driver from the registry, then
//! only uses these traits.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_util::future::BoxFuture;
pub use prisme_dialects::DialectOptions;

/// Files a restricted session reaches, also checked by the server for the
/// files of the navigator.
pub use crate::files::Reach;
use prisme_dialects::Dialect;
use prisme_dialects::classify::WriteKind;
use prisme_dialects::verb::StatementVerb;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalog::{ColumnInfo, NamespaceInfo, ObjectInfo, ObjectKind, TableDetails};
use crate::columns::{Cell, ColumnTypeInfo};
use crate::failure::{ConnectFailure, FailureCause};
use crate::flavor::Flavor;
use crate::location::{Location, LocationError, Remote};
use crate::outcome::{Notice, StatementOutcome};
pub use crate::tls::{TlsMode, TlsSettings};

/// Family of connector: one per native driver. An engine may serve several
/// flavors (MySQL and MariaDB through `mysql_async`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// MySQL and MariaDB, through `mysql_async`.
    Mysql,
    /// PostgreSQL, through Prisme's client of its protocol
    /// (`postgres-protocol`).
    Postgresql,
    /// ClickHouse, through its HTTP interface (`reqwest`).
    Clickhouse,
    /// SQLite, embedded in Prisme, through `rusqlite`.
    Sqlite,
    /// DuckDB, embedded in Prisme with the feature `duckdb`, through `duckdb`.
    Duckdb,
}

impl Engine {
    /// Every engine, as the reference table `engines` of the internal
    /// database lists them.
    pub const ALL: [Self; 5] = [
        Self::Mysql,
        Self::Postgresql,
        Self::Clickhouse,
        Self::Sqlite,
        Self::Duckdb,
    ];

    /// Key of the engine, as the internal database stores it
    /// (`connections.engine`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Mysql => "mysql",
            Self::Postgresql => "postgresql",
            Self::Clickhouse => "clickhouse",
            Self::Sqlite => "sqlite",
            Self::Duckdb => "duckdb",
        }
    }

    /// Is the engine in this build? DuckDB is behind a Cargo feature.
    pub const fn is_built(self) -> bool {
        match self {
            Self::Duckdb => cfg!(feature = "duckdb"),
            Self::Mysql | Self::Postgresql | Self::Clickhouse | Self::Sqlite => true,
        }
    }

    /// Family of the settings of its sources.
    pub fn family(self) -> Family {
        match self {
            Self::Mysql | Self::Postgresql | Self::Clickhouse => Family::Server,
            Self::Sqlite | Self::Duckdb => Family::Files,
        }
    }

    /// Engine of the key `key`, as the internal database stores it.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|engine| engine.key() == key)
    }

    /// Dialect that every flavor of the engine reads, for the statements
    /// of its connections: MySQL's also serves MariaDB, which shares the
    /// syntax of the settings.
    pub fn dialect(self) -> Dialect {
        match self {
            Self::Mysql => Dialect::MySql,
            Self::Postgresql => Dialect::Postgresql,
            Self::Clickhouse => Dialect::Clickhouse,
            Self::Sqlite => Dialect::Sqlite,
            Self::Duckdb => Dialect::Duckdb,
        }
    }
}

/// Family of the settings of a source: what reaching it takes. Each family
/// has its table of settings in the internal database, and its form in the
/// interface; several engines can share one (SQLite and DuckDB, files).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// A server reached over the network: host, port, account.
    Server,
    /// Databases held in files, each at a location.
    Files,
}

impl Family {
    /// Every family, as the reference table `setting_families` of the
    /// internal database lists them.
    pub const ALL: [Self; 2] = [Self::Server, Self::Files];

    /// Key of the family, as the internal database stores it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Files => "files",
        }
    }
}

/// A source to reach: its engine, its settings, and the statements that
/// initialise each of its connections.
#[derive(Clone)]
pub struct Target {
    /// Engine of the source.
    pub engine: Engine,
    /// Settings of the source, by family.
    pub settings: Settings,
    /// Statements run when each connection opens, in order (`SET NAMES
    /// utf8mb4`, `SET SESSION sql_mode = ...`).
    pub init_statements: Vec<String>,
}

/// Settings of a source, by family of engines: the engines of a family share
/// their settings, and their table in the internal database.
#[derive(Clone)]
pub enum Settings {
    /// A database server reached over the network.
    Server(ServerSettings),
    /// Databases held in files.
    Files(FilesSettings),
}

/// Settings of a database server reached over the network.
#[derive(Clone)]
pub struct ServerSettings {
    /// Host name or IP address of the server.
    pub host: String,
    /// TCP port of the server.
    pub port: u16,
    /// Connection account.
    pub username: String,
    /// Password of the account, never shown in a log.
    pub password: SecretString,
    /// Database selected on connection. Empty string: none.
    pub database_name: String,
    /// How the connections use TLS.
    pub tls: TlsSettings,
}

/// Settings of databases held in files: a main database, and the databases
/// attached to it in each session.
#[derive(Clone)]
pub struct FilesSettings {
    /// Databases, the main one first (named by its engine, the first level
    /// of `Driver::namespace`), then those attached, in the order of their
    /// attachment.
    pub databases: Vec<FileDatabase>,
    /// Where the remote databases are copied, and the limits of a download.
    pub remote: Remote,
    /// Does a session refresh the statistics of the query planner of its
    /// local files when it opens (`OpenOptions::refresh_statistics`)?
    pub optimize: bool,
    /// Files and extensions its statements reach (DuckDB).
    pub access: FilesAccess,
}

/// Files and extensions the statements of a source held in files reach,
/// besides its databases: read by DuckDB, which sets them when its instance
/// opens, for the life of the instance (`docs/roadmaps/DUCKDB.md`, decisions 1,
/// 2 and 43). SQLite reads no file in SQL but the databases it attaches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesAccess {
    /// Folder of the extensions, in the data folder; `None`, the folder the
    /// engine takes by default.
    pub extensions_dir: Option<PathBuf>,
    /// Folder of the secrets the engine keeps (`CREATE PERSISTENT SECRET`),
    /// in the data folder; `None`, the folder the engine takes by default.
    pub secrets_dir: Option<PathBuf>,
    /// Folders the statements reach (`read_csv`, `COPY ... TO`,
    /// `ATTACH`...), besides the files of the databases of the source;
    /// `None`, every file Prisme reaches (switch **Dossiers autorisés** off).
    pub allowed_folders: Option<Vec<PathBuf>>,
    /// Can the instance install the extensions it needs to read the files
    /// of its allowed folders, when it opens (switch **Extensions**)? A
    /// restricted instance can neither install nor load an extension
    /// afterwards (`docs/roadmaps/DUCKDB.md`, decision 52).
    pub install_extensions: bool,
}

/// Database of a source held in files: its alias in the sessions, and where
/// it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileDatabase {
    /// Its name in the sessions (that its engine gives the main database,
    /// the first level of `Driver::namespace`; the alias of its `ATTACH …
    /// AS` for another one): a schema in SQLite, a catalog in DuckDB.
    pub alias: String,
    /// Where the database is.
    pub location: Location,
}

/// How a session opens.
#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    /// Read-only session: the connector makes the source refuse the writes
    /// (a statement of the session, a flag of the file...), after the
    /// statements of the target, so that they cannot lift it.
    pub read_only: bool,
    /// Namespace to open on, instead of the one of the settings: the current
    /// database of a session, for the connections of its parallel queries.
    pub namespace: Option<Namespace>,
    /// Name of the resources that the connections of one session share (a
    /// database in memory), so that its parallel queries see them.
    pub session_key: Option<String>,
    /// Name of the resources that the sessions of one saved connection
    /// share, for an engine that shares them between its editors: the
    /// instance of DuckDB of a main database in memory (`docs/roadmaps/DUCKDB.md`,
    /// decisions 8 and 42). `None`: those of the session.
    pub source_key: Option<String>,
    /// Name of the main database, when its instance is already open under
    /// another one than that its engine gives its file: the file of the
    /// results of a notebook (`results::ResultFile::source`).
    pub main_name: Option<String>,
    /// Is this the opening of a query session, the moment its source
    /// refreshes the statistics of its query planner when its settings ask
    /// for it (`FilesSettings::optimize`)? Not for its other connections,
    /// nor for a test of the source.
    pub refresh_statistics: bool,
    /// Time zone of the session (an IANA name, `Europe/Paris`), for an
    /// engine that keeps one per session (DuckDB); `None`, that of the
    /// system.
    pub time_zone: Option<String>,
    /// How a timestamp with time zone is written (`TIMESTAMPTZ` of DuckDB).
    pub zoned_text: ZonedText,
}

/// How a timestamp with time zone is written in a result
/// (`docs/roadmaps/DUCKDB.md`, decision 41).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ZonedText {
    /// In the time zone of the session (`2026-12-02 14:45:30+01`), as
    /// `CAST (... AS VARCHAR)` writes it.
    #[default]
    Session,
    /// In UTC (`2026-12-02 13:45:30+00`).
    Utc,
}

impl ZonedText {
    /// Its key, in the API and in the internal database.
    pub fn key(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Utc => "utc",
        }
    }

    /// The way of key `key`; `None` for an unknown key.
    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Session, Self::Utc]
            .into_iter()
            .find(|way| way.key() == key)
    }
}

/// Path of a namespace of a source, from the outermost level to the
/// innermost one: a database of MySQL (`["shop"]`), a schema of SQLite
/// (`["main"]`), a catalog and a schema of DuckDB (`["db", "main"]`). The
/// levels are those of `Capabilities::namespace_levels`; an empty path, no
/// namespace (a MySQL session without a database).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Namespace(pub Vec<String>);

impl Namespace {
    /// Namespace of a single level.
    pub fn single(name: impl Into<String>) -> Self {
        Self(vec![name.into()])
    }

    /// Name of the innermost level, the one statements see unqualified.
    pub fn name(&self) -> &str {
        self.0.last().map_or("", String::as_str)
    }

    /// Name of the innermost level, `None` for an empty path.
    pub fn innermost(&self) -> Option<&str> {
        self.0.last().map(String::as_str)
    }

    /// Is the path empty, no namespace?
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Level of the namespaces of an engine, for the labels of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum NamespaceLevel {
    /// Database of a server (MySQL, MariaDB).
    Database,
    /// Schema (SQLite, PostgreSQL, DuckDB).
    Schema,
    /// Catalog holding schemas (DuckDB, the standard).
    Catalog,
}

/// What an engine can do. Sent to the interface with the identity of the
/// source, so that it offers only what the engine supports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Capabilities {
    /// Explicit transactions on the connection of a session.
    pub transactions: bool,
    /// A running statement can be stopped (`Session::canceller`).
    pub cancellation: bool,
    /// Several connections at once on the same source: the queries of a
    /// batch that only read run in parallel, each on its own connection.
    pub parallel_sessions: bool,
    /// The connections on one source share an instance of the engine, and so
    /// its mode, read-only or not (DuckDB): a connection that reads beside a
    /// session opens in the mode of the sessions, as an instance of the
    /// other mode would not see their databases in memory, nor open the file
    /// they hold.
    pub shared_mode: bool,
    /// The current namespace of a session can change (`USE`,
    /// `Session::switch_namespace`), and a session can open on another
    /// namespace than that of its settings (`OpenOptions::namespace`).
    pub switch_namespace: bool,
    /// Outer levels of the namespaces that a session does not change in
    /// place: changing one opens its connection again, the server's work
    /// (the database of PostgreSQL, bound to its connection), and
    /// `Session::switch_namespace` refuses it. 0 for an engine that changes
    /// every level in place.
    pub reopened_levels: u8,
    /// Databases can be attached to a session and detached from it.
    pub attachments: bool,
    /// Levels of the namespaces, from the outermost one.
    pub namespace_levels: Vec<NamespaceLevel>,
    /// Kinds of objects the catalog lists, in the order of the interface.
    pub object_kinds: Vec<ObjectKind>,
    /// Depths of the namespaces whose objects the catalog lists
    /// (`CatalogReader::objects`), the server itself being 0: the innermost
    /// level for every engine; the server (roles) and the databases
    /// (extensions) too for an engine that defines objects there.
    pub object_depths: Vec<u8>,
    /// Kinds of `object_kinds` that belong to the server, in no namespace,
    /// where another engine keeps them in its namespaces (the functions of
    /// ClickHouse).
    pub server_kinds: Vec<ObjectKind>,
    /// The tables have foreign keys, and so references.
    pub foreign_keys: bool,
    /// The tables have triggers.
    pub triggers: bool,
    /// The case of the name of a type counts (`UInt8`): the interface shows
    /// the types as the engine writes them, in capitals otherwise.
    pub case_sensitive_types: bool,
    /// Kinds of write the engine knows: the settings name the engines of each
    /// switch.
    pub write_kinds: Vec<WriteKind>,
    /// Settings of a session that the editor and the SQL run at connection
    /// may change, when the engine keeps a closed list of them (the pragmas
    /// of the connection, SQLite); empty when any setting of the session is
    /// allowed (`SET SESSION`, MySQL).
    pub session_settings: Vec<String>,
    /// The source tells the notices of a statement (warnings, notes), read
    /// by `Session::notices`.
    pub notices: bool,
    /// The catalog gives an estimate of the rows of the tables.
    pub rows_estimate: bool,
    /// The engine tells how far a running statement has gone: its share,
    /// the stage it is in, or both (`Session::progress_reader`).
    pub execution_progress: bool,
    /// Rules of the databases of a source held in files, `None` for an
    /// engine of another family.
    pub files: Option<FilesRules>,
    /// Rules of the settings of a server, `None` for an engine of another
    /// family.
    pub server: Option<ServerRules>,
    /// The engine has extensions, read by `Session::extensions`
    /// (`docs/ideas/EXTENSIONS.md`).
    pub extensions: bool,
}

/// Rules of the settings of a server, by engine: the connection form and
/// the server fill and check them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ServerRules {
    /// Port the engine listens on by default (3306, 5432), that of a new
    /// connection and of a connection URL without one.
    pub default_port: u16,
    /// Port the engine listens on by default for TLS, when it is another one
    /// than `default_port` (8443 for 8123, ClickHouse); `None` when both go
    /// through the same port, the connection moving to TLS once open.
    pub tls_port: Option<u16>,
    /// TLS modes the engine offers, from the weakest to the strongest:
    /// `Prefer` asks for a server that tells whether it has TLS on the port
    /// of the connection.
    pub tls_modes: Vec<TlsMode>,
    /// TLS mode of a new connection, and of a connection URL without one.
    pub default_tls_mode: TlsMode,
    /// Bytes at most of the name of a database and of an account, in UTF-8,
    /// when the server cuts a longer one without an error (PostgreSQL: 63,
    /// `NAMEDATALEN` - 1), so that a connection would reach another database
    /// than the one typed; `None` when the limits of the internal database
    /// apply alone.
    pub name_max_bytes: Option<u16>,
    /// Schemes of its connection URLs, in lower case
    /// (`crate::connection_url`).
    pub url_schemes: Vec<String>,
    /// Names of the parameter of its connection URLs that gives the TLS mode
    /// (`sslmode` of libpq, `ssl-mode` of MySQL, `secure` or `s` of
    /// ClickHouse), their case ignored.
    pub url_tls_parameters: Vec<String>,
    /// Values of that parameter, its case ignored, with their mode, an empty
    /// one for a parameter written alone (`?secure`); another one is
    /// reported as a parameter not held.
    pub url_tls_values: Vec<UrlTlsValue>,
}

impl ServerRules {
    /// Port the engine listens on by default for the connections of mode
    /// `mode`.
    pub fn port_of(&self, mode: TlsMode) -> u16 {
        match (mode, self.tls_port) {
            (TlsMode::Disable, _) | (_, None) => self.default_port,
            (_, Some(port)) => port,
        }
    }
}

/// Value of the TLS parameter of a connection URL, with its mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UrlTlsValue {
    /// Value, as the documentation of the engine writes it.
    pub value: String,
    /// Its mode.
    pub mode: TlsMode,
}

impl UrlTlsValue {
    /// Values of the TLS modes, in the order of `TlsMode::ALL`.
    pub(crate) fn of_modes(values: [&str; 5]) -> Vec<Self> {
        values
            .into_iter()
            .zip(TlsMode::ALL)
            .map(|(value, mode)| Self {
                value: value.to_string(),
                mode,
            })
            .collect()
    }
}

/// Rules of the databases of a source held in files, by engine: the
/// connection form, the navigator and the server check the names and the
/// count of the databases with them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FilesRules {
    /// Names no attached database takes, besides that of the main one,
    /// which its engine gives it for each target (`Driver::namespace`):
    /// `temp` for SQLite.
    pub reserved_names: Vec<String>,
    /// Databases attached to the main one at most, `None` for an engine
    /// without limit (DuckDB).
    pub attached_max: Option<u32>,
    /// Are two names that differ only by their case the same name (ASCII)?
    pub names_ignore_case: bool,
    /// Can a session refresh the statistics of the query planner of its
    /// files when it opens (`FilesSettings::optimize`)?
    pub statistics: bool,
    /// Formats of the files its statements read, besides its databases:
    /// those the navigator lists in the allowed folders
    /// (`docs/roadmaps/DUCKDB.md`, decision 49).
    pub file_formats: Vec<FileFormat>,
    /// Extensions of the names of its database files, in lower case and
    /// without their dot (`db`, `sqlite`).
    pub database_extensions: Vec<String>,
}

impl FilesRules {
    /// Format of the file at `path`, by the extension of its name (its case
    /// ignored), when the engine reads it; `None` otherwise.
    pub fn format_of(&self, path: &Path) -> Option<FileFormat> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        if self.database_extensions.contains(&extension) {
            return Some(FileFormat::Database);
        }
        FileFormat::of_extension(&extension).filter(|format| self.file_formats.contains(format))
    }

    /// Are `a` and `b` the same name of a database?
    pub fn same_name(&self, a: &str, b: &str) -> bool {
        if self.names_ignore_case {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    }

    /// Is `name` reserved, taken by the engine for no attached database?
    pub fn is_reserved(&self, name: &str) -> bool {
        self.reserved_names
            .iter()
            .any(|reserved| self.same_name(name, reserved))
    }
}

/// Identity of a source, read when a session opens or a source is tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SourceInfo {
    /// Product of the source.
    pub flavor: Flavor,
    /// Version, as the source writes it (`8.1.0`,
    /// `11.3.2-MariaDB-1:11.3.2+maria~ubu2204`).
    pub version: String,
    /// Lexical settings of the session, read on the source.
    #[serde(flatten)]
    pub dialect_options: DialectOptions,
    /// Oldest version of the flavor that Prisme supports
    /// (`Flavor::oldest_supported`), only when the source is older: it then
    /// gets a warning. `None` for a supported source.
    pub oldest_supported: Option<String>,
    /// What the engine of the source can do.
    pub capabilities: Capabilities,
    /// State of each database of a source held in files, in the order of
    /// its settings: the ones that could not be opened are left out of the
    /// session, which opens without them. Empty for a server.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<DatabaseState>>", optional)]
    pub databases: Vec<DatabaseState>,
}

/// Database attached to the connection of a session, as the engine lists it
/// (`Attachments::databases`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AttachedDatabase {
    /// Its name in the session.
    pub alias: String,
    /// Where it is, for another connection to attach it too; `None` for a
    /// database private to this connection (an `ATTACH ':memory:'` written
    /// in SQL).
    pub location: Option<Location>,
}

/// State of a database of a source held in files, when a session opens or
/// the source is tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DatabaseState {
    /// Its name in the session.
    pub alias: String,
    /// Where the database is.
    pub location: Location,
    /// Is it open, or why not.
    #[serde(flatten)]
    pub status: DatabaseStatus,
}

/// Is a database of a source held in files open, or why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DatabaseStatus {
    /// Open in the session.
    Open {
        /// Size of the database, in bytes (its pages).
        #[ts(type = "number")]
        bytes: u64,
        /// Mode of its journal (`delete`, `wal`, `memory`...).
        journal_mode: String,
        /// Can it only be read: a file the process cannot write, a copy of a
        /// remote file, or a read-only session.
        read_only: bool,
    },
    /// Left out of the session.
    Unavailable {
        /// Why it could not be opened.
        failure: ConnectFailure,
    },
}

/// Errors of the connectors.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ConnectorError {
    /// Connection impossible (refused, unreachable, no answer in time,
    /// access denied...): what is wrong and what to check.
    #[error("{0}")]
    Connect(ConnectFailure),

    /// A statement initialising the connection failed.
    #[error("on-connect query \"{statement}\" failed: {cause}")]
    Init {
        /// The failed statement.
        statement: String,
        /// Answer of the source, or message of the driver.
        cause: FailureCause,
    },

    /// The source gave no version.
    #[error("the server returned no version")]
    MissingVersion,

    /// Failure on an open connection: failed statement, lost connection...
    #[error("{0}")]
    Query(FailureCause),

    /// An operation the engine cannot do (outside its `Capabilities`).
    #[error("{0} is not supported by this engine")]
    Unsupported(&'static str),

    /// A location refused or out of reach, such as the file of a copy that
    /// exists already.
    #[error("{0}")]
    Location(LocationError),

    /// An `ATTACH` naming its file by its path alone, on a connection whose
    /// main database is in memory (SQLite): the file system of that database
    /// would give an empty database in memory instead of the file. `uri`
    /// names the file in the file system of the disk, which opens it.
    #[error("ATTACH of {path} refused: the main database is in memory, name the file {uri}")]
    AttachPathInMemory {
        /// Path written in the `ATTACH`.
        path: String,
        /// URI that opens the file on the disk.
        uri: String,
    },
}

impl ConnectorError {
    /// Text written outside Prisme that explains the failure: the source's
    /// answer, or the driver's or the system's message. A failure that Prisme
    /// itself describes gives its English text, as the driver's.
    pub fn cause(&self) -> FailureCause {
        match self {
            Self::Query(cause) | Self::Init { cause, .. } => cause.clone(),
            Self::Connect(_)
            | Self::MissingVersion
            | Self::Unsupported(_)
            | Self::Location(_)
            | Self::AttachPathInMemory { .. } => FailureCause::Driver {
                message: self.to_string(),
            },
        }
    }
}

/// Column of a result: its name, its type, and the side its values align to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnMeta {
    /// Name of the column.
    pub name: String,
    /// Type and origin of the column.
    pub type_info: ColumnTypeInfo,
    /// Are its values right-aligned (numbers, dates and times)?
    pub right_aligned: bool,
}

/// Access to an engine: tests a source and opens sessions on it.
pub trait Driver: Send + Sync {
    /// Engine of the driver.
    fn engine(&self) -> Engine;

    /// What the engine can do.
    fn capabilities(&self) -> Capabilities;

    /// Namespace the settings of `target` open a session on, `None` if
    /// none: for a server, the database chosen; for files, the namespace of
    /// the main database.
    fn namespace(&self, target: &Target) -> Option<Namespace>;

    /// Statements that read the file at `path`, of the format `format`, in
    /// their order, as the navigator appends them to an editor
    /// (`docs/roadmaps/DUCKDB.md`, decision 50): DuckDB reads a file by its
    /// path, SQLite through a virtual table of its module `csv`.
    ///
    /// # Errors
    ///
    /// `Unsupported` for a format the engine does not read, for a database
    /// (attached rather than read), and on an engine that reads no file.
    fn file_reading(&self, path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError>;

    /// Connects to the source, reads its identity, then disconnects. For a
    /// source held in files, the identity tells the state of each database,
    /// the main one included, even when a session could not open. `options` say
    /// how it opens: beside the sessions of the source, in their mode when the
    /// engine shares it (`Capabilities::shared_mode`).
    fn probe<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>>;

    /// Creates the empty database of `location`, which must not exist yet,
    /// as the engine opens it (`docs/roadmaps/DUCKDB.md`, decision 11): an empty
    /// file for SQLite, a database written by the engine for DuckDB. Only
    /// for a source held in files: a server refuses (`NotCreatable`).
    ///
    /// # Errors
    ///
    /// Fails if the location exists, cannot be written, or is not a file.
    fn create<'a>(&'a self, location: &'a Location) -> BoxFuture<'a, Result<(), LocationError>> {
        Box::pin(async move {
            Err(LocationError::NotCreatable {
                scheme: location.scheme,
            })
        })
    }

    /// Opens a session on the source: one connection, initialised by the
    /// statements of the target, then set by `options`.
    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>>;
}

/// State of the transaction of a session (`docs/roadmaps/POSTGRESQL.md`,
/// decision 51).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TransactionState {
    /// No transaction open: each statement commits by itself.
    #[default]
    None,
    /// A transaction is open, until its `COMMIT` or its `ROLLBACK`.
    Open,
    /// A statement of the open transaction failed: the engine refuses the
    /// next ones until its `ROLLBACK` (PostgreSQL, DuckDB). MySQL and
    /// MariaDB have no such state, InnoDB rolling back the failed
    /// statement alone, or the whole transaction on a deadlock.
    Failed,
}

impl TransactionState {
    /// State of a session whose transaction is open or not, for an engine
    /// whose transactions never fail as a whole.
    pub fn open_if(open: bool) -> Self {
        if open { Self::Open } else { Self::None }
    }

    /// Is a transaction open, failed or not?
    pub fn is_open(self) -> bool {
        self != Self::None
    }
}

/// Connection open on a source.
pub trait Session: Send {
    /// Identity of the source, read when the session opened.
    fn info(&self) -> &SourceInfo;

    /// Runs the statement `sql` and returns its result, to read row by row.
    /// The reader traces the statement once read (`sql_log::record`): only
    /// it knows the transfer time and the end of the result.
    fn execute<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Rows<'a> + 'a>, ConnectorError>>;

    /// Current namespace of the session, `None` if none.
    fn current_namespace(&mut self) -> BoxFuture<'_, Result<Option<Namespace>, ConnectorError>>;

    /// Changes the current namespace of the session.
    fn switch_namespace<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<(), ConnectorError>>;

    /// State of the transaction of the session. With `check`, the
    /// connector makes sure the connection is still open (after a `COMMIT`
    /// or a `ROLLBACK`, which can close it).
    ///
    /// # Errors
    ///
    /// Fails if the connection is lost.
    fn transaction_state(
        &mut self,
        check: bool,
    ) -> BoxFuture<'_, Result<TransactionState, ConnectorError>>;

    /// Notices (warnings, notes) of the last statement, which its outcome
    /// only counts: to read before the next statement, which clears them.
    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>>;

    /// Stops the running statement of the session, from another task.
    fn canceller(&self) -> Arc<dyn Canceller>;

    /// Reads how far the running statement of the session has gone, from
    /// another task.
    fn progress_reader(&self) -> Arc<dyn ProgressReader>;

    /// Reader of the catalog of the source, through the connection of the
    /// session, which it borrows until it is dropped.
    fn catalog(&mut self) -> Box<dyn CatalogReader + '_>;

    /// Databases attached to the session, through its connection, which
    /// it borrows until it is dropped; `NoAttachments` for an engine
    /// without `Capabilities::attachments`.
    fn attachments(&mut self) -> Box<dyn Attachments + '_>;

    /// Reader of the files of the allowed folders, through the connection
    /// of the session, which it borrows until it is dropped.
    fn files(&mut self) -> Box<dyn FileReader + '_>;

    /// Reader of the extensions of the engine, through the connection of
    /// the session, which it borrows until it is dropped.
    fn extensions(&mut self) -> Box<dyn ExtensionReader + '_>;

    /// Closes the session.
    fn close(self: Box<Self>) -> BoxFuture<'static, ()>;
}

/// Catalog of a source, read part by part for the navigator: the namespaces,
/// then the objects of each one, then the details of its tables. Each engine
/// reads it from its own tables (`information_schema` for MySQL), and gives
/// it in the neutral form of `crate::catalog`.
pub trait CatalogReader: Send {
    /// Namespaces of the source, by path.
    fn namespaces(&mut self) -> BoxFuture<'_, Result<Vec<NamespaceInfo>, ConnectorError>>;

    /// Objects of the namespace `namespace`: tables, views, routines...;
    /// of the server for the empty namespace. Only at the depths of
    /// `Capabilities::object_depths`.
    fn objects<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<ObjectInfo>, ConnectorError>>;

    /// Details of the tables of the namespace `namespace`: columns, indexes,
    /// foreign keys, triggers.
    fn details<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<TableDetails>, ConnectorError>>;
}

/// Result of a statement being read, row by row. Borrows its session until
/// it is dropped or discarded.
pub trait Rows<'a>: Send {
    /// Columns of the result. Empty for a statement that returns no rows.
    fn columns(&self) -> &[ColumnMeta];

    /// Reads the next row, or `None` at the end of the result. A read must
    /// not be dropped before it ends: it may hold a part of a message of
    /// the protocol.
    fn next_row(&mut self) -> BoxFuture<'_, Result<Option<Vec<Cell>>, ConnectorError>>;

    /// Outcome of the statement of verb `verb`, in its neutral form: to read
    /// once the rows are read.
    fn outcome(&self, verb: StatementVerb) -> StatementOutcome;

    /// Moves to the next result of the statement, once every row of the
    /// current one is read (`next_row` gave `None`): `true` if there is one
    /// with columns, whose rows `next_row` then reads (`columns` gives them).
    /// A statement gives several results when it runs several queries
    /// (`CALL` of a procedure, compound statement of MariaDB); one result by
    /// default.
    ///
    /// # Errors
    ///
    /// The failure of the query of the next result: the results before it
    /// are complete.
    fn next_result(&mut self) -> BoxFuture<'_, Result<bool, ConnectorError>> {
        Box::pin(async { Ok(false) })
    }

    /// Gives up reading: the rest of the result is read and dropped, so that
    /// the session becomes usable again. After a stop, the error of the stop
    /// is ignored.
    fn discard(self: Box<Self>) -> BoxFuture<'a, ()>;
}

/// Stops the running statement of a session, from another task than the one
/// that reads its rows.
pub trait Canceller: Send + Sync {
    /// Interrupts the running statement; the session stays open and usable.
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>>;

    /// Ends the session on the source, which stops its running statement,
    /// even when the order arrives before the statement.
    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>>;
}

/// How far the running statement of a session has gone, as its engine
/// tells it: what each engine tells is in `docs/reference/SQL-COMPARISON.md`
/// (section 3.19, and section 7 for DuckDB).
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ExecutionProgress {
    /// Share done, from 0 to 1, when the engine estimates it: of the
    /// statement, or of its stage when the engine counts the work of each
    /// stage apart (PostgreSQL).
    pub fraction: Option<f64>,
    /// What the statement does, in the words of the engine (`copy to tmp
    /// table`), when it names its stages.
    pub stage: Option<String>,
    /// Memory the statement holds on the server, in bytes, when the engine
    /// tells it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub memory: Option<u64>,
}

/// Reads how far the running statement of a session has gone, from another
/// task than the one that reads its rows.
pub trait ProgressReader: Send + Sync {
    /// Progress of the running statement; `None` when nothing runs, when
    /// the engine tells nothing of it, or when the reading fails: a
    /// progress is only an indication, which its absence leaves unknown.
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>>;
}

/// Reader of an engine that tells nothing of its running statements
/// (SQLite).
pub struct NoProgress;

impl ProgressReader for NoProgress {
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>> {
        Box::pin(async { None })
    }
}

/// Format of a file a statement reads, by the extension of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum FileFormat {
    /// Parquet (`.parquet`).
    Parquet,
    /// Delimited values (`.csv`, `.tsv`).
    Csv,
    /// JSON, one document or one per line (`.json`, `.ndjson`, `.jsonl`).
    Json,
    /// Excel workbook (`.xlsx`).
    Excel,
    /// Database of the engine, to attach; its extensions are those of its
    /// engine (`FilesRules::database_extensions`).
    Database,
}

impl FileFormat {
    /// Format of the files whose name ends with `extension` (lower case,
    /// without its dot), the databases left out.
    pub fn of_extension(extension: &str) -> Option<Self> {
        match extension {
            "parquet" => Some(Self::Parquet),
            "csv" | "tsv" => Some(Self::Csv),
            "json" | "ndjson" | "jsonl" => Some(Self::Json),
            "xlsx" => Some(Self::Excel),
            _ => None,
        }
    }
}

/// Databases attached to a session, through its connection: those of its
/// opening, of `attach`, and of the `ATTACH` written in SQL. Only for an
/// engine with `Capabilities::attachments`.
pub trait Attachments: Send {
    /// Attaches `database` to the session, for the session only, and tells
    /// its state: open, or why not.
    fn attach<'a>(
        &'a mut self,
        database: &'a FileDatabase,
    ) -> BoxFuture<'a, Result<DatabaseState, ConnectorError>>;

    /// Detaches the database of alias `alias` from the session.
    fn detach<'a>(&'a mut self, alias: &'a str) -> BoxFuture<'a, Result<(), ConnectorError>>;

    /// Databases attached to the connection of the session now, the main
    /// one first, in the order of their attachment, `temp` left out.
    fn databases(&mut self) -> BoxFuture<'_, Result<Vec<AttachedDatabase>, ConnectorError>>;

    /// Copies the database of alias `alias` into a new file at
    /// `location`, which must not exist (a database in memory saved).
    fn backup<'a>(
        &'a mut self,
        alias: &'a str,
        location: &'a Location,
    ) -> BoxFuture<'a, Result<(), ConnectorError>>;
}

/// Attachments of an engine that attaches no database (a server, MySQL):
/// every request is refused.
pub struct NoAttachments;

/// What the sessions of an engine that attaches no database cannot do.
const NO_ATTACHMENTS: &str = "attaching databases, on an engine that attaches none,";

impl Attachments for NoAttachments {
    fn attach<'a>(
        &'a mut self,
        _database: &'a FileDatabase,
    ) -> BoxFuture<'a, Result<DatabaseState, ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_ATTACHMENTS)) })
    }

    fn detach<'a>(&'a mut self, _alias: &'a str) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_ATTACHMENTS)) })
    }

    fn databases(&mut self) -> BoxFuture<'_, Result<Vec<AttachedDatabase>, ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_ATTACHMENTS)) })
    }

    fn backup<'a>(
        &'a mut self,
        _alias: &'a str,
        _location: &'a Location,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_ATTACHMENTS)) })
    }
}

/// Files of the allowed folders, read on the connection of a session: the
/// columns of a file, and what its engine lacks to read it.
pub trait FileReader: Send {
    /// Columns of the file at `path`, of the format `format`, with their
    /// types, as a statement of the engine reads them.
    fn columns<'a>(
        &'a mut self,
        path: &'a Path,
        format: FileFormat,
    ) -> BoxFuture<'a, Result<Vec<ColumnInfo>, ConnectorError>>;

    /// Extension the engine lacks to read a file of `format`, not loaded
    /// in the session (`excel`); `None` when it reads it as it is.
    fn missing_extension(
        &mut self,
        format: FileFormat,
    ) -> BoxFuture<'_, Result<Option<String>, ConnectorError>>;
}

/// Files of an engine that reads none (MySQL): every request is refused.
pub struct NoFiles;

/// What the sessions of an engine that reads no file cannot do.
const NO_FILES: &str = "the files of a folder, on an engine that reads none,";

impl FileReader for NoFiles {
    fn columns<'a>(
        &'a mut self,
        _path: &'a Path,
        _format: FileFormat,
    ) -> BoxFuture<'a, Result<Vec<ColumnInfo>, ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_FILES)) })
    }

    fn missing_extension(
        &mut self,
        _format: FileFormat,
    ) -> BoxFuture<'_, Result<Option<String>, ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported(NO_FILES)) })
    }
}

/// State of an extension of the engine in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionState {
    /// Loaded: its functions and types are in the catalog.
    Loaded,
    /// Installed, not loaded.
    Installed,
    /// Known to the engine, not installed.
    Available,
}

/// Extension of the engine, as the navigator lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExtensionInfo {
    /// Its name (`excel`).
    pub name: String,
    /// Its state in the session.
    pub state: ExtensionState,
    /// Built into the engine, rather than installed from a repository.
    pub built_in: bool,
    /// Its version, for an extension installed from a repository (a
    /// commit, `ce0987fda4`); `None` otherwise, and for a built-in one,
    /// whose version the library of Prisme leaves empty.
    pub version: Option<String>,
    /// What it adds, in a sentence of the engine.
    pub description: String,
}

/// Extensions of the engine, read on the connection of a session.
pub trait ExtensionReader: Send {
    /// Every extension the engine knows, those installed first, then by
    /// name.
    fn list(&mut self) -> BoxFuture<'_, Result<Vec<ExtensionInfo>, ConnectorError>>;
}

/// Refusal of the extensions of an engine that has none.
pub(crate) const NO_EXTENSIONS: ConnectorError =
    ConnectorError::Unsupported("the extensions, on an engine that has none,");

/// Extensions of a server engine that has none (MySQL): every request is
/// refused. SQLite, held in files, refuses them through its family
/// (`BlockingExtensions`).
pub struct NoExtensions;

impl ExtensionReader for NoExtensions {
    fn list(&mut self) -> BoxFuture<'_, Result<Vec<ExtensionInfo>, ConnectorError>> {
        Box::pin(async { Err(NO_EXTENSIONS) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_each_engine_the_dialect_of_its_first_flavor() {
        for flavor in Flavor::ALL
            .into_iter()
            .filter(|flavor| *flavor != Flavor::MariaDb)
        {
            assert_eq!(flavor.engine().dialect(), flavor.dialect());
        }
        assert_eq!(Flavor::MariaDb.engine().dialect(), Dialect::MySql);
    }

    #[test]
    fn tells_the_format_of_a_file_its_engine_reads() {
        let rules = FilesRules {
            reserved_names: Vec::new(),
            attached_max: None,
            names_ignore_case: true,
            statistics: false,
            file_formats: vec![FileFormat::Csv, FileFormat::Excel],
            database_extensions: vec!["db".to_string()],
        };
        let format = |name: &str| rules.format_of(Path::new(name));
        assert_eq!(format("D:/data/ventes.CSV"), Some(FileFormat::Csv));
        assert_eq!(format("ventes.tsv"), Some(FileFormat::Csv));
        assert_eq!(format("budget.xlsx"), Some(FileFormat::Excel));
        assert_eq!(format("shop.db"), Some(FileFormat::Database));
        // Read by other engines, or by none.
        assert_eq!(format("ventes.parquet"), None);
        assert_eq!(format("notes.txt"), None);
        assert_eq!(format("README"), None);
    }
}
