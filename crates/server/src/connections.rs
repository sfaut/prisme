//! Saved connections to the sources.
//!
//! The password is encrypted with the master key before being stored, the
//! rest is in clear (see `docs/V1.md`, section 2.8). Each connection belongs
//! to a user: all the functions filter on their id. Synchronous functions
//! (`rusqlite`), called from blocking tasks.
//!
//! A connection can carry queries to run each time a connection to the
//! database opens (`SET NAMES utf8mb4; SET SESSION sql_mode = ...`): only
//! session settings are allowed there (see
//! `prisme_dialects::classify::session_setting_refusal`).
//!
//! It also sets the delay during which a query session stays open after its
//! page is closed (see `sessions.rs`), and remembers the flavor and the
//! version of the source seen on the last successful connection, with its
//! date.
//!
//! The settings every engine shares are in `connections`, those of each
//! family of settings in its own table (`connection_servers` for the
//! servers), the last successful connection in `connection_probes`
//! (`migrations/0037_connections_by_family.sql`). The API carries the
//! settings tagged by their family (`"family": "server"`); the engine of a
//! saved connection does not change.
//!
//! The databases of a source held in files are in `connection_files`, the
//! main one first, each at a location typed by the user (`Location::parse`),
//! under a name of schema; the options of the whole connection in
//! `connection_file_options` (`optimize`, `allowed_folders_only`, without a
//! row: the defaults), and its allowed folders in
//! `connection_allowed_folders`. Their remote copies go into the cache of their
//! user (`cache/locations/<user>` in the data folder), read within the
//! limits of their preferences (`settings::remote_limits`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prisme_connectors::api::{
    Engine, Family, FileDatabase, FilesAccess, FilesRules, FilesSettings, ServerSettings, Settings,
    SourceInfo, Target,
};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, LocationError, Remote, RemoteLimits, Scheme};
use prisme_dialects::Dialect;
use prisme_dialects::classify::{SettingRefusal, WriteKind, session_setting_refusal};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, ffi, params};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error_detail::{ErrorDetail, Field};
use crate::master_key::MasterKey;
use crate::secrets::{self, SecretError};
use crate::settings;

/// Maximum length of a connection's name, in characters.
const NAME_MAX_LENGTH: usize = 100;

/// Maximum length of a host name (DNS limit), in characters.
const HOST_MAX_LENGTH: usize = 253;

/// Maximum length of a connection account (MariaDB limit), in characters.
const USERNAME_MAX_LENGTH: usize = 80;

/// Maximum length of a database name (MySQL and MariaDB limit), in characters.
const DATABASE_NAME_MAX_LENGTH: usize = 64;

/// Maximum length of the name of a schema of a source held in files, in
/// characters (`connection_files`).
const ALIAS_MAX_LENGTH: usize = 64;

/// Maximum length of the path of an allowed folder, in characters
/// (`connection_allowed_folders`).
const FOLDER_MAX_LENGTH: usize = 2048;

/// Maximum length of the on-connect queries, in characters.
const INIT_SQL_MAX_LENGTH: usize = 4000;

/// Maximum length of the version of a source kept, in characters.
const VERSION_MAX_LENGTH: usize = 100;

/// Maximum keep-alive delay of a detached session, in minutes (24 hours).
const SESSION_TIMEOUT_MAX_MINUTES: u32 = 1440;

/// Keep-alive delay of a detached session, in minutes, when the input gives none.
const SESSION_TIMEOUT_DEFAULT_MINUTES: u32 = 5;

/// Connection to save, as typed by the user.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct NewConnection {
    /// Name chosen by the user, unique among their connections.
    pub name: String,
    /// Engine of the source: its family is that of the settings.
    pub engine: Engine,
    /// Settings of the source, by family.
    pub settings: NewSettings,
    /// Queries to run each time a connection opens, separated by ";":
    /// session settings only. Absent or empty: none.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub init_sql: String,
    /// Delay during which a session stays open after its page is closed, in
    /// minutes (0: closed at once). Absent: 5 minutes.
    #[serde(default = "default_session_timeout")]
    #[ts(optional, as = "Option<u32>")]
    pub session_timeout_minutes: u32,
    /// Does the navigator show the system namespaces (`information_schema`,
    /// `mysql`...)? Absent: yes.
    #[serde(default = "default_show_system_schemas")]
    #[ts(optional, as = "Option<bool>")]
    pub show_system_schemas: bool,
}

/// Settings of a source to save, by family of settings.
#[derive(Deserialize, TS)]
#[ts(export)]
#[serde(tag = "family", rename_all = "snake_case")]
pub(crate) enum NewSettings {
    /// A server reached over the network.
    Server(NewServerSettings),
    /// Databases held in files.
    Files(NewFilesSettings),
}

impl NewSettings {
    /// Family of the settings.
    fn family(&self) -> Family {
        match self {
            Self::Server(_) => Family::Server,
            Self::Files(_) => Family::Files,
        }
    }
}

/// Databases of a source held in files, as typed by the user.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct NewFilesSettings {
    /// The main database (`main`) first, then those attached to it, in the
    /// order of their attachment.
    pub databases: Vec<NewFileDatabase>,
    /// Does each session refresh the statistics of the query planner of the
    /// files when it opens (`PRAGMA optimize`)? Absent: no.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub optimize: bool,
    /// Do the statements reach only the allowed folders and the files of
    /// the databases (switch **Dossiers autorisés**, DuckDB)? Absent: yes.
    #[serde(default = "yes")]
    #[ts(optional, as = "Option<bool>")]
    pub allowed_folders_only: bool,
    /// Folders the statements reach (DuckDB), absolute paths. Absent: none.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub allowed_folders: Vec<String>,
}

/// `true`, the value of an option on by default.
fn yes() -> bool {
    true
}

/// Database of a source held in files, as typed by the user.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct NewFileDatabase {
    /// Its alias in the sessions; that of the first one, the main
    /// database, is given by its engine (`Driver::namespace`), whatever
    /// typed here.
    pub alias: String,
    /// Location as typed: absolute path, URL, or `:memory:`.
    pub location: String,
    /// Is an empty database to be created there when the connection is
    /// saved? Only for a file, which must not exist yet. Absent: no.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub create: bool,
}

/// Settings of a server to save, as typed by the user.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct NewServerSettings {
    /// Host name or IP address of the server.
    pub host: String,
    /// TCP port of the server.
    pub port: u16,
    /// Connection account.
    pub username: String,
    /// Password of the account, encrypted before storage. Empty for a saved
    /// connection: unchanged, or that of the copied connection.
    #[ts(type = "string")]
    pub password: SecretString,
    /// Database selected on connection. Absent or empty: none.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub database_name: String,
}

/// Default display of the system namespaces, for deserialising `NewConnection`.
fn default_show_system_schemas() -> bool {
    true
}

/// Default keep-alive delay, for deserialising `NewConnection`.
fn default_session_timeout() -> u32 {
    SESSION_TIMEOUT_DEFAULT_MINUTES
}

/// Typed settings to test, before saving them.
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct ProbeRequest {
    /// Connection as typed; only the name is not used.
    pub connection: NewConnection,
    /// Saved connection being edited: if the typed password is empty, its own
    /// is used. Absent for a creation.
    #[serde(default)]
    #[ts(optional)]
    pub saved_id: Option<i64>,
}

/// Saved connection, without its password.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct ConnectionSummary {
    /// Id of the connection.
    pub id: i64,
    /// Name chosen by the user.
    pub name: String,
    /// Engine of the source.
    pub engine: Engine,
    /// Settings of the source, by family, without the password.
    pub settings: SavedSettings,
    /// Queries run each time a connection opens, empty string if none.
    pub init_sql: String,
    /// Keep-alive delay of a session after its page is closed, in minutes.
    pub session_timeout_minutes: u32,
    /// Does the navigator show the system namespaces?
    pub show_system_schemas: bool,
    /// Last successful connection to the source, `null` if the connection
    /// never succeeded.
    pub probe: Option<ConnectionProbe>,
    /// Date it was saved, in UTC, in ISO 8601 format.
    pub created_at: String,
}

/// Saved settings of a source, by family of settings, without secrets.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(tag = "family", rename_all = "snake_case")]
pub(crate) enum SavedSettings {
    /// A server reached over the network.
    Server(SavedServerSettings),
    /// Databases held in files.
    Files(SavedFilesSettings),
}

/// Saved databases of a source held in files.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct SavedFilesSettings {
    /// The main database first, then those attached to it, in their order.
    pub databases: Vec<FileDatabase>,
    /// Does each session refresh the statistics of the query planner of the
    /// files when it opens (`PRAGMA optimize`)?
    pub optimize: bool,
    /// Do the statements reach only the allowed folders and the files of
    /// the databases (DuckDB)?
    pub allowed_folders_only: bool,
    /// Folders the statements reach (DuckDB), in their order.
    pub allowed_folders: Vec<String>,
}

/// Saved settings of a server, without its password.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct SavedServerSettings {
    /// Host name or IP address of the server.
    pub host: String,
    /// TCP port of the server.
    pub port: u16,
    /// Connection account.
    pub username: String,
    /// Database selected on connection, empty string if none.
    pub database_name: String,
}

/// What the last successful connection to a source detected.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct ConnectionProbe {
    /// Flavor of the source.
    pub flavor: Flavor,
    /// Version of the source, as it gives it (`SELECT VERSION()` for MySQL).
    pub version: String,
    /// Date of the connection, in UTC, in ISO 8601 format.
    pub connected_at: String,
}

/// Errors managing saved connections.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ConnectionsError {
    /// Invalid input: the detail says which field and why.
    #[error("{0}")]
    Invalid(ErrorDetail),

    /// The user already has a connection with this name.
    #[error("a connection named \"{0}\" already exists")]
    DuplicateName(String),

    /// Encryption or decryption of the password failed.
    #[error(transparent)]
    Secret(#[from] SecretError),

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl NewConnection {
    /// Checks the input, with the same limits as the tables of the
    /// connections.
    pub(crate) fn validate(&self) -> Result<(), ConnectionsError> {
        check_length(Field::Name, &self.name, 1, NAME_MAX_LENGTH)?;
        if self.engine.family() != self.settings.family() {
            return Err(ConnectionsError::Invalid(ErrorDetail::SettingsFamily {
                engine: self.engine.key().to_string(),
            }));
        }
        match &self.settings {
            NewSettings::Server(server) => server.validate()?,
            NewSettings::Files(files) => {
                files.databases(self.engine)?;
                files.folders()?;
            }
        }
        check_length(Field::InitSql, &self.init_sql, 0, INIT_SQL_MAX_LENGTH)?;
        if self.session_timeout_minutes > SESSION_TIMEOUT_MAX_MINUTES {
            return Err(ConnectionsError::Invalid(ErrorDetail::FieldRange {
                field: Field::SessionTimeoutMinutes,
                min: 0,
                max: SESSION_TIMEOUT_MAX_MINUTES,
            }));
        }
        let dialect = engine_dialect(self.engine);
        for statement in init_statements(&self.init_sql, dialect) {
            if let Some(refusal) = session_setting_refusal(&statement, dialect) {
                return Err(ConnectionsError::Invalid(refused_setting(
                    statement, refusal,
                )));
            }
        }
        Ok(())
    }
}

impl NewServerSettings {
    /// Checks the settings, with the same limits as `connection_servers`.
    fn validate(&self) -> Result<(), ConnectionsError> {
        check_length(Field::Host, &self.host, 1, HOST_MAX_LENGTH)?;
        check_length(Field::Username, &self.username, 1, USERNAME_MAX_LENGTH)?;
        check_length(
            Field::DatabaseName,
            &self.database_name,
            0,
            DATABASE_NAME_MAX_LENGTH,
        )?;
        if self.port == 0 {
            return Err(ConnectionsError::Invalid(ErrorDetail::FieldRange {
                field: Field::Port,
                min: 1,
                max: u16::MAX.into(),
            }));
        }
        Ok(())
    }
}

/// Rules of the databases of the engine `engine`, held in files.
///
/// # Errors
///
/// Fails if the engine is of another family.
pub(crate) fn files_rules(engine: Engine) -> Result<FilesRules, ConnectionsError> {
    drivers::of(engine).capabilities().files.ok_or_else(|| {
        ConnectionsError::Invalid(ErrorDetail::SettingsFamily {
            engine: engine.key().to_string(),
        })
    })
}

/// Name the engine `engine` gives its main database at `location`: the first
/// level of the namespace its driver opens a session on (`main` for
/// SQLite, the name of the file for DuckDB; `docs/TODO-DUCKDB.md`,
/// decision 39).
fn main_name_of(engine: Engine, location: &Location) -> String {
    let target = Target {
        engine,
        settings: Settings::Files(FilesSettings {
            databases: vec![FileDatabase {
                alias: String::new(),
                location: location.clone(),
            }],
            remote: Remote {
                cache_dir: PathBuf::new(),
                limits: RemoteLimits::default(),
            },
            optimize: false,
            access: FilesAccess::default(),
        }),
        init_statements: Vec::new(),
    };
    drivers::of(engine)
        .namespace(&target)
        .and_then(|namespace| namespace.0.into_iter().next())
        .unwrap_or_default()
}

impl NewFilesSettings {
    /// Allowed folders of the settings, trimmed, checked with the same
    /// limits as `connection_allowed_folders`: absolute paths, each one
    /// once.
    pub(crate) fn folders(&self) -> Result<Vec<String>, ConnectionsError> {
        let mut read: Vec<String> = Vec::with_capacity(self.allowed_folders.len());
        for folder in &self.allowed_folders {
            let folder = folder.trim();
            check_length(Field::AllowedFolder, folder, 1, FOLDER_MAX_LENGTH)?;
            let detail = if !Path::new(folder).is_absolute() {
                Some(ErrorDetail::RelativeFolder {
                    folder: folder.to_string(),
                })
            } else if read.iter().any(|other| other == folder) {
                Some(ErrorDetail::DuplicateFolder {
                    folder: folder.to_string(),
                })
            } else {
                None
            };
            if let Some(detail) = detail {
                return Err(ConnectionsError::Invalid(detail));
            }
            read.push(folder.to_string());
        }
        Ok(read)
    }

    /// Databases of the settings for the engine `engine`, checked by its
    /// rules and with the same limits as `connection_files`, each with its
    /// location read; `create` asked only for a file.
    pub(crate) fn databases(
        &self,
        engine: Engine,
    ) -> Result<Vec<(FileDatabase, bool)>, ConnectionsError> {
        let rules = files_rules(engine)?;
        let invalid = |detail| Err(ConnectionsError::Invalid(detail));
        if let Some(attached_max) = rules.attached_max.map(|max| max as usize)
            && self.databases.len() > attached_max + 1
        {
            return invalid(ErrorDetail::TooManyDatabases {
                max: count(attached_max),
            });
        }
        let mut read: Vec<(FileDatabase, bool)> = Vec::with_capacity(self.databases.len());
        for (position, database) in self.databases.iter().enumerate() {
            let typed = database.alias.trim();
            let location_error = |alias: &str, error| {
                ConnectionsError::Invalid(ErrorDetail::Location {
                    alias: alias.to_string(),
                    error,
                })
            };
            let location = Location::parse(&database.location)
                .map_err(|error| location_error(typed, error))?;
            // The first database is the main one, named by its engine
            // whatever the input says (`docs/TODO-DUCKDB.md`, decision 39).
            let main = position == 0;
            let alias = if main {
                main_name_of(engine, &location)
            } else {
                typed.to_string()
            };
            check_length(Field::Alias, &alias, 1, ALIAS_MAX_LENGTH)?;
            if !main && rules.is_reserved(&alias) {
                return invalid(ErrorDetail::ReservedAlias { alias });
            }
            if read
                .iter()
                .any(|(other, _)| rules.same_name(&other.alias, &alias))
            {
                return invalid(ErrorDetail::DuplicateAlias { alias });
            }
            if database.create && location.scheme != Scheme::File {
                return Err(location_error(
                    &alias,
                    LocationError::NotCreatable {
                        scheme: location.scheme,
                    },
                ));
            }
            read.push((FileDatabase { alias, location }, database.create));
        }
        if read.is_empty() {
            return invalid(ErrorDetail::MainDatabaseFirst);
        }
        Ok(read)
    }
}

/// Import of a remote database of a connection into a local file, as
/// asked (`docs/TODO-DUCKDB.md`, decision 35).
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct ImportRequest {
    /// Alias of the database, remote.
    pub alias: String,
    /// Absolute path of the file to create, which must not exist yet.
    pub path: String,
}

/// An import checked: the remote database, the file it is copied into, and
/// how its user reads the web.
pub(crate) struct Import {
    /// Location of the remote database.
    pub from: Location,
    /// Location of the file to create.
    pub to: Location,
    /// Cache and limits of the downloads of the user.
    pub remote: Remote,
}

/// Checks the import `request` of a database of connection `id` of user
/// `user_id`: a remote database, into a file. Returns `None` if the
/// connection does not exist, belongs to another user, or has no database
/// of that alias.
pub(crate) fn import_of(
    db: &Connection,
    user_id: i64,
    id: i64,
    request: &ImportRequest,
    folders: &SourceFolders,
) -> Result<Option<Import>, ConnectionsError> {
    let Some(database) = files_of(db, user_id, Some(id))?
        .remove(&id)
        .unwrap_or_default()
        .into_iter()
        .find(|database| database.alias == request.alias)
    else {
        return Ok(None);
    };
    let alias = database.alias;
    if !matches!(database.location.scheme, Scheme::Http | Scheme::Https) {
        return Err(ConnectionsError::Invalid(ErrorDetail::NotRemote { alias }));
    }
    let refused = |error| {
        ConnectionsError::Invalid(ErrorDetail::Location {
            alias: alias.clone(),
            error,
        })
    };
    let to = Location::parse(request.path.trim()).map_err(refused)?;
    if to.scheme != Scheme::File {
        return Err(refused(LocationError::NotCreatable { scheme: to.scheme }));
    }
    Ok(Some(Import {
        from: database.location,
        to,
        remote: remote_of(db, user_id, folders)?,
    }))
}

/// Points the database `alias` of connection `id` of user `user_id` to the
/// file `to`, where it was imported. Returns `false` if there is no such
/// database.
pub(crate) fn imported(
    db: &Connection,
    user_id: i64,
    id: i64,
    alias: &str,
    to: &Location,
) -> Result<bool, ConnectionsError> {
    let changed = db.execute(
        "UPDATE connection_files SET scheme = ?1, location = ?2
         WHERE connection_id = ?3 AND alias = ?4
           AND connection_id IN (SELECT id FROM connections WHERE user_id = ?5)",
        params![to.scheme.key(), to.address, id, alias, user_id],
    )?;
    Ok(changed == 1)
}

/// Database to attach to a session from the navigator, as typed: checked
/// as an attached database of `connection_files` by the rules of its engine
/// (name of its alias, `main`, that of the main database of the session, and
/// the reserved ones refused), its location read.
pub(crate) fn attachment(
    rules: &FilesRules,
    main: &str,
    alias: &str,
    location: &str,
) -> Result<FileDatabase, ConnectionsError> {
    let alias = alias.trim();
    check_length(Field::Alias, alias, 1, ALIAS_MAX_LENGTH)?;
    if rules.same_name(alias, main) || rules.is_reserved(alias) {
        return Err(ConnectionsError::Invalid(ErrorDetail::ReservedAlias {
            alias: alias.to_string(),
        }));
    }
    let location = Location::parse(location).map_err(|error| {
        ConnectionsError::Invalid(ErrorDetail::Location {
            alias: alias.to_string(),
            error,
        })
    })?;
    Ok(FileDatabase {
        alias: alias.to_string(),
        location,
    })
}

/// Dialect of the engine `engine`, for its on-connect queries: that of its
/// first flavor (MySQL's also serves MariaDB, which shares the syntax of
/// settings).
fn engine_dialect(engine: Engine) -> Dialect {
    Flavor::ALL
        .into_iter()
        .find(|flavor| flavor.engine() == engine)
        .map_or(Dialect::MySql, Flavor::dialect)
}

/// On-connect queries, split as in the editor (`splitter` crate).
fn init_statements(init_sql: &str, dialect: Dialect) -> Vec<String> {
    prisme_splitter::split(init_sql, dialect.lexical_rules())
        .into_iter()
        .map(|statement| statement.sql)
        .collect()
}

/// Detail of an on-connect query refused, by the reason of its refusal.
fn refused_setting(statement: String, refusal: SettingRefusal) -> ErrorDetail {
    match refusal {
        SettingRefusal::NotUnderstood => ErrorDetail::InitSqlNotUnderstood { statement },
        SettingRefusal::Global => ErrorDetail::InitSqlGlobalSetting { statement },
        SettingRefusal::NotASetting => ErrorDetail::InitSqlNotSetting { statement },
    }
}

/// Checks that a field has between `min` and `max` characters (not bytes, like SQLite's `length()`).
fn check_length(field: Field, value: &str, min: usize, max: usize) -> Result<(), ConnectionsError> {
    let length = value.chars().count();
    if length < min || length > max {
        return Err(ConnectionsError::Invalid(ErrorDetail::FieldLength {
            field,
            min: count(min),
            max: count(max),
            length: count(length),
        }));
    }
    Ok(())
}

/// A number of characters, for an error detail (saturates beyond `u32::MAX`).
pub(crate) fn count(characters: usize) -> u32 {
    u32::try_from(characters).unwrap_or(u32::MAX)
}

/// Saves a connection for user `user_id` and returns its id.
pub(crate) fn insert(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    new: &NewConnection,
) -> Result<i64, ConnectionsError> {
    new.validate()?;
    let password_secret = match &new.settings {
        NewSettings::Server(server) => secrets::encrypt(key, &server.password)?,
        NewSettings::Files(_) => Vec::new(),
    };
    insert_rows(db, user_id, new, &password_secret)
}

/// Saves a copy of connection `source_id` of user `user_id`, with the
/// settings of `new`, and returns its id. An empty password takes that of the
/// source: the interface does not know it, so it cannot send it. The secret
/// is copied as stored, without being decrypted.
///
/// Returns `None` if the source does not exist, belongs to another user, or
/// is of another engine.
pub(crate) fn insert_copy(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    source_id: i64,
    new: &NewConnection,
) -> Result<Option<i64>, ConnectionsError> {
    new.validate()?;
    let NewSettings::Server(server) = &new.settings else {
        // Nothing secret to take from the source: the copy is a new connection.
        let exists = db
            .query_row(
                "SELECT 1 FROM connections WHERE id = ?1 AND user_id = ?2 AND engine = ?3",
                params![source_id, user_id, new.engine.key()],
                |_| Ok(()),
            )
            .optional()?;
        return match exists {
            Some(()) => insert_rows(db, user_id, new, &[]).map(Some),
            None => Ok(None),
        };
    };
    let saved_secret: Option<Vec<u8>> = db
        .query_row(
            "SELECT s.password_secret
             FROM connections c JOIN connection_servers s ON s.connection_id = c.id
             WHERE c.id = ?1 AND c.user_id = ?2 AND c.engine = ?3",
            params![source_id, user_id, new.engine.key()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(saved_secret) = saved_secret else {
        return Ok(None);
    };
    let password_secret = if server.password.expose_secret().is_empty() {
        saved_secret
    } else {
        secrets::encrypt(key, &server.password)?
    };
    insert_rows(db, user_id, new, &password_secret).map(Some)
}

/// Inserts the rows of a validated connection, the password of a server
/// already encrypted (empty for another family), and returns its id.
fn insert_rows(
    db: &Connection,
    user_id: i64,
    new: &NewConnection,
    password_secret: &[u8],
) -> Result<i64, ConnectionsError> {
    let transaction = db.unchecked_transaction()?;
    let result = transaction.execute(
        "INSERT INTO connections (user_id, name, engine, init_sql, session_timeout_minutes, show_system_schemas)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            user_id,
            new.name,
            new.engine.key(),
            new.init_sql,
            new.session_timeout_minutes,
            new.show_system_schemas,
        ],
    );
    result.map_err(|error| name_error(error, &new.name))?;
    let id = transaction.last_insert_rowid();
    match &new.settings {
        NewSettings::Server(server) => {
            transaction.execute(
                "INSERT INTO connection_servers (connection_id, host, port, username, password_secret, database_name)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    server.host,
                    server.port,
                    server.username,
                    password_secret,
                    server.database_name,
                ],
            )?;
        }
        NewSettings::Files(files) => insert_files(&transaction, id, new.engine, files)?,
    }
    transaction.commit()?;
    Ok(id)
}

/// Inserts the rows of the databases of `files`, validated, for connection
/// `id`.
fn insert_files(
    db: &Connection,
    id: i64,
    engine: Engine,
    files: &NewFilesSettings,
) -> Result<(), ConnectionsError> {
    for (position, (database, _)) in files.databases(engine)?.into_iter().enumerate() {
        db.execute(
            "INSERT INTO connection_files (connection_id, position, alias, scheme, location)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                u32::try_from(position).unwrap_or(u32::MAX),
                database.alias,
                database.location.scheme.key(),
                database.location.address,
            ],
        )?;
    }
    db.execute(
        "INSERT INTO connection_file_options (connection_id, optimize, allowed_folders_only)
         VALUES (?1, ?2, ?3)
         ON CONFLICT (connection_id) DO UPDATE
         SET optimize = excluded.optimize, allowed_folders_only = excluded.allowed_folders_only",
        params![id, files.optimize, files.allowed_folders_only],
    )?;
    db.execute(
        "DELETE FROM connection_allowed_folders WHERE connection_id = ?1",
        params![id],
    )?;
    for (position, folder) in files.folders()?.into_iter().enumerate() {
        db.execute(
            "INSERT INTO connection_allowed_folders (connection_id, position, path)
             VALUES (?1, ?2, ?3)",
            params![id, u32::try_from(position).unwrap_or(u32::MAX), folder],
        )?;
    }
    Ok(())
}

/// Options of a connection held in files, as saved.
struct FileOptions {
    /// Does a session refresh the statistics of its files when it opens?
    optimize: bool,
    /// Do the statements reach only the allowed folders?
    allowed_folders_only: bool,
    /// Allowed folders, in their order.
    allowed_folders: Vec<String>,
}

/// Options of connection `id`, held in files; the defaults when it has
/// none saved: no refresh of the statistics, the allowed folders only.
fn file_options_of(db: &Connection, id: i64) -> rusqlite::Result<FileOptions> {
    let (optimize, allowed_folders_only) = db
        .query_row(
            "SELECT optimize, allowed_folders_only FROM connection_file_options
             WHERE connection_id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .unwrap_or((false, true));
    let mut statement = db.prepare(
        "SELECT path FROM connection_allowed_folders WHERE connection_id = ?1 ORDER BY position",
    )?;
    let allowed_folders = statement
        .query_map(params![id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(FileOptions {
        optimize,
        allowed_folders_only,
        allowed_folders,
    })
}

/// Adds `database` after the databases of connection `id` of user
/// `user_id`, a source held in files, as attached from the navigator: with
/// the rules of its engine (attached databases at most, schema unique).
/// Returns `false` if the connection does not exist, belongs to another
/// user, or holds no files.
pub(crate) fn append_file(
    db: &Connection,
    user_id: i64,
    id: i64,
    rules: &FilesRules,
    database: &FileDatabase,
) -> Result<bool, ConnectionsError> {
    let Some(saved) = files_of(db, user_id, Some(id))?.remove(&id) else {
        return Ok(false);
    };
    if let Some(attached_max) = rules.attached_max.map(|max| max as usize)
        && saved.len() > attached_max
    {
        return Err(ConnectionsError::Invalid(ErrorDetail::TooManyDatabases {
            max: count(attached_max),
        }));
    }
    if saved
        .iter()
        .any(|other| rules.same_name(&other.alias, &database.alias))
    {
        return Err(ConnectionsError::Invalid(ErrorDetail::DuplicateAlias {
            alias: database.alias.clone(),
        }));
    }
    db.execute(
        "INSERT INTO connection_files (connection_id, position, alias, scheme, location)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            u32::try_from(saved.len()).unwrap_or(u32::MAX),
            database.alias,
            database.location.scheme.key(),
            database.location.address,
        ],
    )?;
    Ok(true)
}

/// Changes connection `id` of user `user_id`. An empty password keeps the
/// saved password: the interface does not know it, so it cannot send it back.
///
/// Returns `false` if the connection does not exist, belongs to another user,
/// or is of another engine.
pub(crate) fn update(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    id: i64,
    changed: &NewConnection,
) -> Result<bool, ConnectionsError> {
    changed.validate()?;
    let transaction = db.unchecked_transaction()?;
    let result = transaction.execute(
        "UPDATE connections
         SET name = ?4, init_sql = ?5, session_timeout_minutes = ?6, show_system_schemas = ?7
         WHERE id = ?1 AND user_id = ?2 AND engine = ?3",
        params![
            id,
            user_id,
            changed.engine.key(),
            changed.name,
            changed.init_sql,
            changed.session_timeout_minutes,
            changed.show_system_schemas,
        ],
    );
    let updated = result.map_err(|error| name_error(error, &changed.name))?;
    if updated != 1 {
        return Ok(false);
    }
    match &changed.settings {
        NewSettings::Server(server) => {
            let password_secret = if server.password.expose_secret().is_empty() {
                None
            } else {
                Some(secrets::encrypt(key, &server.password)?)
            };
            transaction.execute(
                "UPDATE connection_servers
                 SET host = ?2, port = ?3, username = ?4,
                     password_secret = COALESCE(?5, password_secret), database_name = ?6
                 WHERE connection_id = ?1",
                params![
                    id,
                    server.host,
                    server.port,
                    server.username,
                    password_secret,
                    server.database_name,
                ],
            )?;
        }
        NewSettings::Files(files) => {
            transaction.execute(
                "DELETE FROM connection_files WHERE connection_id = ?1",
                params![id],
            )?;
            insert_files(&transaction, id, changed.engine, files)?;
        }
    }
    transaction.commit()?;
    Ok(true)
}

/// Translates a violation of the name's uniqueness into `DuplicateName`, lets the other errors through.
fn name_error(error: rusqlite::Error, name: &str) -> ConnectionsError {
    match error {
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.extended_code == ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            ConnectionsError::DuplicateName(name.to_string())
        }
        error => error.into(),
    }
}

/// Engine of the key read in column `index`.
fn engine_at(row: &Row<'_>, index: usize) -> rusqlite::Result<Engine> {
    let key: String = row.get(index)?;
    // The foreign key of the column keeps the engines of the reference
    // table; one this version of Prisme does not know is an error.
    Engine::from_key(&key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unknown engine {key}").into(),
        )
    })
}

/// Protocol of the key read in column `index`.
fn scheme_at(row: &Row<'_>, index: usize) -> rusqlite::Result<Scheme> {
    let key: String = row.get(index)?;
    Scheme::from_key(&key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unknown protocol {key}").into(),
        )
    })
}

/// Databases of the sources held in files of user `user_id`, by connection,
/// the main one first; only connection `only` when given.
fn files_of(
    db: &Connection,
    user_id: i64,
    only: Option<i64>,
) -> rusqlite::Result<BTreeMap<i64, Vec<FileDatabase>>> {
    let mut statement = db.prepare(
        "SELECT f.connection_id, f.alias, f.scheme, f.location
         FROM connection_files f JOIN connections c ON c.id = f.connection_id
         WHERE c.user_id = ?1 AND (?2 IS NULL OR c.id = ?2)
         ORDER BY f.connection_id, f.position",
    )?;
    let rows = statement.query_map(params![user_id, only], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            FileDatabase {
                alias: row.get(1)?,
                location: Location {
                    scheme: scheme_at(row, 2)?,
                    address: row.get(3)?,
                },
            },
        ))
    })?;
    let mut files: BTreeMap<i64, Vec<FileDatabase>> = BTreeMap::new();
    for row in rows {
        let (id, database) = row?;
        files.entry(id).or_default().push(database);
    }
    Ok(files)
}

/// Lists the connections of user `user_id`, by name, without their password.
pub(crate) fn list(
    db: &Connection,
    user_id: i64,
) -> Result<Vec<ConnectionSummary>, ConnectionsError> {
    let mut files = files_of(db, user_id, None)?;
    let mut statement = db.prepare(
        "SELECT c.id, c.name, c.engine, s.host, s.port, s.username, s.database_name, c.init_sql,
                c.session_timeout_minutes, c.show_system_schemas, p.flavor, p.version,
                p.connected_at, c.created_at
         FROM connections c
         LEFT JOIN connection_servers s ON s.connection_id = c.id
         LEFT JOIN connection_probes p ON p.connection_id = c.id
         WHERE c.user_id = ?1 ORDER BY c.name",
    )?;
    let rows = statement.query_map(params![user_id], |row| {
        let probe = match row.get::<_, Option<String>>(10)? {
            Some(flavor) => Flavor::from_key(&flavor)
                .map(|flavor| -> rusqlite::Result<ConnectionProbe> {
                    Ok(ConnectionProbe {
                        flavor,
                        version: row.get(11)?,
                        connected_at: row.get(12)?,
                    })
                })
                .transpose()?,
            None => None,
        };
        let id: i64 = row.get(0)?;
        let engine = engine_at(row, 2)?;
        let settings = match engine.family() {
            Family::Server => SavedSettings::Server(SavedServerSettings {
                host: row.get(3)?,
                port: row.get(4)?,
                username: row.get(5)?,
                database_name: row.get(6)?,
            }),
            Family::Files => {
                let options = file_options_of(db, id)?;
                SavedSettings::Files(SavedFilesSettings {
                    databases: files.remove(&id).unwrap_or_default(),
                    optimize: options.optimize,
                    allowed_folders_only: options.allowed_folders_only,
                    allowed_folders: options.allowed_folders,
                })
            }
        };
        Ok(ConnectionSummary {
            id,
            name: row.get(1)?,
            engine,
            settings,
            init_sql: row.get(7)?,
            session_timeout_minutes: row.get(8)?,
            show_system_schemas: row.get(9)?,
            probe,
            created_at: row.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Deletes connection `id` of user `user_id`, with its settings and its probe.
///
/// Returns `false` if the connection does not exist or belongs to another user.
pub(crate) fn delete(db: &Connection, user_id: i64, id: i64) -> Result<bool, ConnectionsError> {
    let deleted = db.execute(
        "DELETE FROM connections WHERE id = ?1 AND user_id = ?2",
        params![id, user_id],
    )?;
    Ok(deleted == 1)
}

/// Folders of the data folder the sources read and write.
#[derive(Debug, Clone)]
pub(crate) struct SourceFolders {
    /// Cache of the copies of the remote databases, one folder per user
    /// (`cache/locations`).
    pub locations: PathBuf,
    /// Extensions of DuckDB, shared by the users (`duckdb/extensions`).
    pub extensions: PathBuf,
    /// Secrets DuckDB keeps, one folder per user (`duckdb/secrets`).
    pub secrets: PathBuf,
}

impl SourceFolders {
    /// Folders of the data folder `data_dir`.
    pub(crate) fn of(data_dir: &Path) -> Self {
        Self {
            locations: data_dir.join("cache").join("locations"),
            extensions: data_dir.join("duckdb").join("extensions"),
            secrets: data_dir.join("duckdb").join("secrets"),
        }
    }
}

/// Where the remote databases of user `user_id` are read: their folder in
/// the cache of the locations of `folders`, the limits of their
/// preferences.
fn remote_of(db: &Connection, user_id: i64, folders: &SourceFolders) -> rusqlite::Result<Remote> {
    Ok(Remote {
        cache_dir: folders.locations.join(user_id.to_string()),
        limits: settings::remote_limits(db, user_id)?,
    })
}

/// Files and extensions the statements of user `user_id` reach: the
/// extensions and secrets in the folders `folders`, the allowed folders
/// `allowed` only if `allowed_only`, the extensions installed at the
/// opening if the user allows them (`docs/TODO-DUCKDB.md`, decisions 1, 3,
/// 43, 44 and 52).
fn access_of(
    db: &Connection,
    user_id: i64,
    folders: &SourceFolders,
    allowed_only: bool,
    allowed: Vec<String>,
) -> rusqlite::Result<FilesAccess> {
    Ok(FilesAccess {
        extensions_dir: Some(folders.extensions.clone()),
        secrets_dir: Some(folders.secrets.join(user_id.to_string())),
        allowed_folders: allowed_only.then(|| allowed.into_iter().map(PathBuf::from).collect()),
        install_extensions: settings::allows(db, user_id, WriteKind::Extensions)?,
    })
}

/// Loads the settings of the source of connection `id`, password decrypted;
/// its remote databases are copied into the cache of `folders`, its
/// extensions and secrets kept in theirs.
///
/// Returns `None` if the connection does not exist or belongs to another user.
pub(crate) fn load_target(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    id: i64,
    folders: &SourceFolders,
) -> Result<Option<Target>, ConnectionsError> {
    let row = db
        .query_row(
            "SELECT engine, init_sql FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| Ok((engine_at(row, 0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((engine, init_sql)) = row else {
        return Ok(None);
    };
    let settings = match engine.family() {
        Family::Server => {
            let (host, port, username, password_secret, database_name) = db.query_row(
                "SELECT host, port, username, password_secret, database_name
                 FROM connection_servers WHERE connection_id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u16>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Vec<u8>>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )?;
            Settings::Server(ServerSettings {
                host,
                port,
                username,
                password: secrets::decrypt(key, &password_secret)?,
                database_name,
            })
        }
        Family::Files => {
            let options = file_options_of(db, id)?;
            Settings::Files(FilesSettings {
                databases: files_of(db, user_id, Some(id))?
                    .remove(&id)
                    .unwrap_or_default(),
                remote: remote_of(db, user_id, folders)?,
                optimize: options.optimize,
                access: access_of(
                    db,
                    user_id,
                    folders,
                    options.allowed_folders_only,
                    options.allowed_folders,
                )?,
            })
        }
    };
    Ok(Some(Target {
        engine,
        settings,
        init_statements: init_statements(&init_sql, engine_dialect(engine)),
    }))
}

/// Name of connection `id` of user `user_id`, empty if it does not exist or
/// belongs to another user.
pub(crate) fn name_of(db: &Connection, user_id: i64, id: i64) -> Result<String, ConnectionsError> {
    let name = db
        .query_row(
            "SELECT name FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(name.unwrap_or_default())
}

/// Remembers the flavor and the version of the source of connection `id`,
/// seen on a successful connection, and the date of that connection.
pub(crate) fn remember_server(
    db: &Connection,
    user_id: i64,
    id: i64,
    server: &SourceInfo,
) -> Result<(), ConnectionsError> {
    let version: String = server.version.chars().take(VERSION_MAX_LENGTH).collect();
    db.execute(
        "INSERT INTO connection_probes (connection_id, flavor, version)
         SELECT id, ?3, ?4 FROM connections WHERE id = ?1 AND user_id = ?2
         ON CONFLICT (connection_id) DO UPDATE
         SET flavor = excluded.flavor, version = excluded.version,
             connected_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![id, user_id, server.flavor.key(), version],
    )?;
    Ok(())
}

/// Keep-alive delay of the sessions of connection `id`, in minutes.
///
/// Returns `None` if the connection does not exist or belongs to another user.
pub(crate) fn session_timeout(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Option<u32>, ConnectionsError> {
    let minutes = db
        .query_row(
            "SELECT session_timeout_minutes FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(minutes)
}

/// Connection settings of a test of typed settings. An empty password takes
/// that of the saved connection `saved_id`, if there is one; the remote
/// databases are copied into the cache of `folders`.
///
/// Returns `None` if `saved_id` designates a missing connection or one
/// belonging to another user.
pub(crate) fn probe_target(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    request: ProbeRequest,
    folders: &SourceFolders,
) -> Result<Option<Target>, ConnectionsError> {
    let ProbeRequest {
        connection,
        saved_id,
    } = request;
    let dialect = engine_dialect(connection.engine);
    let settings = match connection.settings {
        NewSettings::Server(server) => {
            let password = match saved_id {
                Some(id) if server.password.expose_secret().is_empty() => {
                    match load_target(db, key, user_id, id, folders)? {
                        Some(Target {
                            settings: Settings::Server(saved),
                            ..
                        }) => saved.password,
                        // A saved connection of another family has no password.
                        Some(_) | None => return Ok(None),
                    }
                }
                _ => server.password,
            };
            Settings::Server(ServerSettings {
                host: server.host,
                port: server.port,
                username: server.username,
                password,
                database_name: server.database_name,
            })
        }
        NewSettings::Files(files) => Settings::Files(FilesSettings {
            databases: files
                .databases(connection.engine)?
                .into_iter()
                .map(|(database, _)| database)
                .collect(),
            remote: remote_of(db, user_id, folders)?,
            optimize: files.optimize,
            access: access_of(
                db,
                user_id,
                folders,
                files.allowed_folders_only,
                files.folders()?,
            )?,
        }),
    };
    Ok(Some(Target {
        engine: connection.engine,
        settings,
        init_statements: init_statements(&connection.init_sql, dialect),
    }))
}

#[cfg(test)]
mod tests {
    use prisme_connectors::api::DialectOptions;

    use super::*;
    use crate::store;

    /// Cache of the remote databases of the tests that read none.
    const UNUSED: &str = "unused-locations";

    /// Password of the settings of a server.
    fn password(target: &Target) -> &str {
        let Settings::Server(server) = &target.settings else {
            panic!("settings of a server expected");
        };
        server.password.expose_secret()
    }

    fn new_connection(name: &str) -> NewConnection {
        NewConnection {
            name: name.to_string(),
            engine: Engine::Mysql,
            settings: NewSettings::Server(NewServerSettings {
                host: "localhost".to_string(),
                port: 3306,
                username: "root".to_string(),
                password: SecretString::from("secret"),
                database_name: String::new(),
            }),
            init_sql: String::new(),
            session_timeout_minutes: 5,
            show_system_schemas: true,
        }
    }

    /// Settings of the server of a connection to save.
    fn server(connection: &mut NewConnection) -> &mut NewServerSettings {
        let NewSettings::Server(server) = &mut connection.settings else {
            panic!("settings of a server expected");
        };
        server
    }

    #[test]
    fn keeps_session_settings_and_refuses_the_rest() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let mut connection = new_connection("with settings");
        connection.init_sql =
            "SET NAMES utf8mb4;\nSET SESSION sql_mode = 'ANSI_QUOTES';".to_string();
        let id = insert(&db, &key, user_id, &connection).unwrap();
        assert_eq!(list(&db, user_id).unwrap()[0].init_sql, connection.init_sql);
        let target = load_target(
            &db,
            &key,
            user_id,
            id,
            &SourceFolders::of(Path::new(UNUSED)),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            target.init_statements,
            ["SET NAMES utf8mb4", "SET SESSION sql_mode = 'ANSI_QUOTES'"]
        );

        connection.init_sql = "SET NAMES utf8mb4; SET GLOBAL max_connections = 1".to_string();
        assert!(matches!(
            update(&db, &key, user_id, id, &connection),
            Err(ConnectionsError::Invalid(_))
        ));
        connection.init_sql = "DELETE FROM t".to_string();
        assert!(matches!(
            insert(&db, &key, user_id, &connection),
            Err(ConnectionsError::Invalid(_))
        ));
    }

    #[test]
    fn insert_list_and_load() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();

        let id = insert(&db, &key, user_id, &new_connection("prod")).unwrap();

        let summaries = list(&db, user_id).unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].name, "prod");
        assert_eq!(summaries[0].engine, Engine::Mysql);
        let SavedSettings::Server(saved) = &summaries[0].settings else {
            panic!("settings of a server expected");
        };
        assert_eq!((saved.host.as_str(), saved.port), ("localhost", 3306));

        let target = load_target(
            &db,
            &key,
            user_id,
            id,
            &SourceFolders::of(Path::new(UNUSED)),
        )
        .unwrap()
        .unwrap();
        assert_eq!(password(&target), "secret");
    }

    #[test]
    fn password_is_stored_encrypted() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        insert(&db, &key, user_id, &new_connection("prod")).unwrap();

        let stored: Vec<u8> = db
            .query_row(
                "SELECT password_secret FROM connection_servers",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!stored.windows(6).any(|window| window == b"secret"));
    }

    #[test]
    fn duplicate_name_is_rejected() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        insert(&db, &key, user_id, &new_connection("prod")).unwrap();

        assert!(matches!(
            insert(&db, &key, user_id, &new_connection("prod")),
            Err(ConnectionsError::DuplicateName(_))
        ));
    }

    #[test]
    fn users_only_see_their_connections() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let alice = store::ensure_user(&db, "alice@example.com").unwrap();
        let bob = store::ensure_user(&db, "bob@example.com").unwrap();
        let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

        assert!(list(&db, bob).unwrap().is_empty());
        assert!(
            load_target(&db, &key, bob, id, &SourceFolders::of(Path::new(UNUSED)))
                .unwrap()
                .is_none()
        );
        // The same name stays free for another user.
        assert!(insert(&db, &key, bob, &new_connection("prod")).is_ok());
    }

    #[test]
    fn delete_removes_only_the_users_connection() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let alice = store::ensure_user(&db, "alice@example.com").unwrap();
        let bob = store::ensure_user(&db, "bob@example.com").unwrap();
        let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

        assert!(!delete(&db, bob, id).unwrap());
        assert_eq!(list(&db, alice).unwrap().len(), 1);
        assert!(delete(&db, alice, id).unwrap());
        assert!(list(&db, alice).unwrap().is_empty());
        assert!(!delete(&db, alice, id).unwrap());
        // The settings of the server go with the connection.
        let servers: i64 = db
            .query_row("SELECT COUNT(*) FROM connection_servers", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(servers, 0);
    }

    #[test]
    fn update_keeps_the_password_when_left_empty() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let alice = store::ensure_user(&db, "alice@example.com").unwrap();
        let bob = store::ensure_user(&db, "bob@example.com").unwrap();
        let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

        let mut changed = new_connection("staging");
        server(&mut changed).password = SecretString::from("");
        assert!(update(&db, &key, alice, id, &changed).unwrap());
        assert_eq!(list(&db, alice).unwrap()[0].name, "staging");
        let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
            .unwrap()
            .unwrap();
        assert_eq!(password(&target), "secret");

        server(&mut changed).password = SecretString::from("new");
        assert!(update(&db, &key, alice, id, &changed).unwrap());
        let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
            .unwrap()
            .unwrap();
        assert_eq!(password(&target), "new");

        assert!(!update(&db, &key, bob, id, &changed).unwrap());
    }

    #[test]
    fn copy_takes_the_source_password_when_left_empty() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let alice = store::ensure_user(&db, "alice@example.com").unwrap();
        let bob = store::ensure_user(&db, "bob@example.com").unwrap();
        let source = insert(&db, &key, alice, &new_connection("prod")).unwrap();

        let mut copy = new_connection("prod (copie)");
        server(&mut copy).password = SecretString::from("");
        let id = insert_copy(&db, &key, alice, source, &copy)
            .unwrap()
            .unwrap();
        let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
            .unwrap()
            .unwrap();
        assert_eq!(password(&target), "secret");

        copy.name = "prod (autre)".to_string();
        server(&mut copy).password = SecretString::from("other");
        let id = insert_copy(&db, &key, alice, source, &copy)
            .unwrap()
            .unwrap();
        let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
            .unwrap()
            .unwrap();
        assert_eq!(password(&target), "other");

        // The name stays unique, and another user's connection cannot be copied.
        assert!(matches!(
            insert_copy(&db, &key, alice, source, &copy),
            Err(ConnectionsError::DuplicateName(_))
        ));
        copy.name = "bob".to_string();
        assert!(
            insert_copy(&db, &key, bob, source, &copy)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn update_rejects_a_name_already_taken() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        insert(&db, &key, user_id, &new_connection("prod")).unwrap();
        let id = insert(&db, &key, user_id, &new_connection("staging")).unwrap();

        assert!(matches!(
            update(&db, &key, user_id, id, &new_connection("prod")),
            Err(ConnectionsError::DuplicateName(_))
        ));
    }

    #[test]
    fn probe_target_takes_the_saved_password_when_left_empty() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let alice = store::ensure_user(&db, "alice@example.com").unwrap();
        let bob = store::ensure_user(&db, "bob@example.com").unwrap();
        let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();
        let request = |password: &str, saved_id| {
            let mut connection = new_connection("");
            server(&mut connection).password = SecretString::from(password);
            ProbeRequest {
                connection,
                saved_id,
            }
        };

        let target = probe_target(
            &db,
            &key,
            alice,
            request("", Some(id)),
            &SourceFolders::of(Path::new(UNUSED)),
        );
        assert_eq!(password(&target.unwrap().unwrap()), "secret");
        let target = probe_target(
            &db,
            &key,
            alice,
            request("other", Some(id)),
            &SourceFolders::of(Path::new(UNUSED)),
        );
        assert_eq!(password(&target.unwrap().unwrap()), "other");
        let target = probe_target(
            &db,
            &key,
            alice,
            request("", None),
            &SourceFolders::of(Path::new(UNUSED)),
        );
        assert_eq!(password(&target.unwrap().unwrap()), "");
        assert!(
            probe_target(
                &db,
                &key,
                bob,
                request("", Some(id)),
                &SourceFolders::of(Path::new(UNUSED))
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn validation_counts_characters() {
        let mut connection = new_connection(&"é".repeat(NAME_MAX_LENGTH));
        assert!(connection.validate().is_ok());

        connection.name.push('é');
        assert!(matches!(
            connection.validate(),
            Err(ConnectionsError::Invalid(_))
        ));
    }

    #[test]
    fn validation_rejects_empty_fields_and_port_zero() {
        let mut connection = new_connection("");
        assert!(connection.validate().is_err());

        connection = new_connection("prod");
        server(&mut connection).port = 0;
        assert!(connection.validate().is_err());
    }

    #[test]
    fn remembers_the_server() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let id = insert(&db, &key, user_id, &new_connection("prod")).unwrap();
        assert!(list(&db, user_id).unwrap()[0].probe.is_none());
        let server = SourceInfo {
            flavor: Flavor::MariaDb,
            version: "10.11.11-MariaDB".to_string(),
            dialect_options: DialectOptions::default(),
            oldest_supported: None,
            capabilities: drivers::of(Engine::Mysql).capabilities(),
            databases: Vec::new(),
        };
        remember_server(&db, user_id, id, &server).unwrap();
        let summary = &list(&db, user_id).unwrap()[0];
        let probe = summary.probe.as_ref().unwrap();
        assert_eq!(probe.flavor, Flavor::MariaDb);
        assert_eq!(probe.version, "10.11.11-MariaDB");
        assert!(probe.connected_at.ends_with('Z'), "{}", probe.connected_at);

        // A later connection replaces the probe; another user's changes nothing.
        let server = SourceInfo {
            flavor: Flavor::MySql,
            version: "8".repeat(VERSION_MAX_LENGTH + 10),
            ..server
        };
        remember_server(&db, user_id + 1, id, &server).unwrap();
        let probe = |db: &Connection| list(db, user_id).unwrap().remove(0).probe.unwrap();
        assert_eq!(probe(&db).flavor, Flavor::MariaDb);
        remember_server(&db, user_id, id, &server).unwrap();
        assert_eq!(probe(&db).flavor, Flavor::MySql);
        assert_eq!(probe(&db).version, "8".repeat(VERSION_MAX_LENGTH));
    }

    #[test]
    fn keeps_the_session_timeout_within_a_day() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let mut connection = new_connection("prod");
        connection.session_timeout_minutes = 1441;
        assert!(connection.validate().is_err());

        connection.session_timeout_minutes = 30;
        let id = insert(&db, &key, user_id, &connection).unwrap();
        assert_eq!(list(&db, user_id).unwrap()[0].session_timeout_minutes, 30);
        assert!(list(&db, user_id).unwrap()[0].show_system_schemas);
        assert_eq!(session_timeout(&db, user_id, id).unwrap(), Some(30));
        assert_eq!(session_timeout(&db, user_id + 1, id).unwrap(), None);
    }

    /// Connection of the databases `databases`, each a schema and a location.
    fn files_connection(name: &str, databases: &[(&str, &str)]) -> NewConnection {
        NewConnection {
            name: name.to_string(),
            engine: Engine::Sqlite,
            settings: NewSettings::Files(NewFilesSettings {
                optimize: false,
                allowed_folders_only: true,
                allowed_folders: Vec::new(),
                databases: databases
                    .iter()
                    .map(|(schema, location)| NewFileDatabase {
                        alias: (*schema).to_string(),
                        location: (*location).to_string(),
                        create: false,
                    })
                    .collect(),
            }),
            init_sql: String::new(),
            session_timeout_minutes: 5,
            show_system_schemas: true,
        }
    }

    /// Absolute path of the file `name`, on every system.
    fn absolute(name: &str) -> String {
        std::env::temp_dir()
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    /// Detail of the refusal of `connection`.
    fn refusal(connection: &NewConnection) -> ErrorDetail {
        match connection.validate() {
            Err(ConnectionsError::Invalid(detail)) => detail,
            other => panic!("refusal expected: {other:?}"),
        }
    }

    #[test]
    fn installs_the_extensions_under_the_switch_extensions() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let folders = SourceFolders::of(Path::new(UNUSED));
        let id = insert(
            &db,
            &key,
            user_id,
            &files_connection("files", &[("main", ":memory:")]),
        )
        .unwrap();
        let installs = |db: &Connection| {
            let Settings::Files(target) = load_target(db, &key, user_id, id, &folders)
                .unwrap()
                .unwrap()
                .settings
            else {
                panic!("settings of files expected");
            };
            target.access.install_extensions
        };
        assert!(!installs(&db));
        crate::test_support::allow_writes(&db, user_id, &[WriteKind::Extensions]);
        assert!(installs(&db));
    }

    #[test]
    fn saves_the_allowed_folders() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let folders = SourceFolders::of(Path::new(UNUSED));
        let (data, exports) = (absolute("data"), absolute("exports"));
        let mut connection = files_connection("files", &[("main", ":memory:")]);
        let NewSettings::Files(files) = &mut connection.settings else {
            unreachable!()
        };
        files.allowed_folders = vec![format!(" {data} "), exports.clone()];
        let id = insert(&db, &key, user_id, &connection).unwrap();

        let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
            panic!("settings of files expected");
        };
        assert!(saved.allowed_folders_only);
        assert_eq!(saved.allowed_folders, [data.clone(), exports.clone()]);
        let Settings::Files(target) = load_target(&db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap()
            .settings
        else {
            panic!("settings of files expected");
        };
        assert_eq!(
            target.access.allowed_folders,
            Some(vec![PathBuf::from(&data), PathBuf::from(&exports)])
        );
        assert_eq!(
            target.access.extensions_dir,
            Some(folders.extensions.clone())
        );

        // Off, every file is reached: no folder is given to the connector.
        let NewSettings::Files(files) = &mut connection.settings else {
            unreachable!()
        };
        files.allowed_folders_only = false;
        files.allowed_folders = vec![exports.clone()];
        assert!(update(&db, &key, user_id, id, &connection).unwrap());
        let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
            panic!("settings of files expected");
        };
        assert!(!saved.allowed_folders_only);
        assert_eq!(saved.allowed_folders, std::slice::from_ref(&exports));
        let Settings::Files(target) = load_target(&db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap()
            .settings
        else {
            panic!("settings of files expected");
        };
        assert_eq!(target.access.allowed_folders, None);

        // A relative path, a folder given twice: refused.
        let NewSettings::Files(files) = &mut connection.settings else {
            unreachable!()
        };
        files.allowed_folders = vec!["data".to_string()];
        assert!(matches!(
            connection.validate(),
            Err(ConnectionsError::Invalid(
                ErrorDetail::RelativeFolder { .. }
            ))
        ));
        let NewSettings::Files(files) = &mut connection.settings else {
            unreachable!()
        };
        files.allowed_folders = vec![exports.clone(), format!("{exports} ")];
        assert!(matches!(
            connection.validate(),
            Err(ConnectionsError::Invalid(
                ErrorDetail::DuplicateFolder { .. }
            ))
        ));
    }

    #[test]
    fn saves_and_loads_the_databases_held_in_files() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let sales = absolute("sales.db");
        let main = absolute("main.db");
        let mut connection = files_connection(
            "files",
            &[
                ("MAIN", ":memory:"),
                ("sales", &sales),
                ("remote", "https://example.com/v.db"),
            ],
        );
        connection.init_sql = "PRAGMA foreign_keys = ON".to_string();
        let id = insert(&db, &key, user_id, &connection).unwrap();

        let summary = list(&db, user_id).unwrap().remove(0);
        assert_eq!(summary.engine, Engine::Sqlite);
        let SavedSettings::Files(saved) = summary.settings else {
            panic!("settings of files expected");
        };
        let read: Vec<(&str, Scheme, &str)> = saved
            .databases
            .iter()
            .map(|database| {
                (
                    database.alias.as_str(),
                    database.location.scheme,
                    database.location.address.as_str(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                ("main", Scheme::Memory, ""),
                ("sales", Scheme::File, sales.as_str()),
                ("remote", Scheme::Https, "https://example.com/v.db"),
            ]
        );

        let folders = SourceFolders::of(Path::new("data"));
        let target = load_target(&db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap();
        assert_eq!(target.init_statements, ["PRAGMA foreign_keys = ON"]);
        let Settings::Files(files) = target.settings else {
            panic!("settings of files expected");
        };
        assert_eq!(files.databases, saved.databases);
        assert_eq!(
            files.remote.cache_dir,
            Path::new("data")
                .join("cache")
                .join("locations")
                .join(user_id.to_string())
        );
        assert_eq!(
            files.access.secrets_dir,
            Some(
                Path::new("data")
                    .join("duckdb")
                    .join("secrets")
                    .join(user_id.to_string())
            )
        );
        assert_eq!(files.remote.limits.max_bytes, 1 << 30);
        // The statistics are not refreshed by default.
        assert!(!saved.optimize);
        assert!(!files.optimize);

        // A change replaces the databases and the options; a copy takes them.
        let mut changed = files_connection("files", &[("main", &main)]);
        if let NewSettings::Files(files) = &mut changed.settings {
            files.optimize = true;
        }
        assert!(update(&db, &key, user_id, id, &changed).unwrap());
        let Settings::Files(files) = load_target(&db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap()
            .settings
        else {
            panic!("settings of files expected");
        };
        assert!(files.optimize);
        let mut copy = files_connection("files (copie)", &[("main", &main)]);
        copy.settings = changed.settings;
        insert_copy(&db, &key, user_id, id, &copy).unwrap().unwrap();
        for summary in list(&db, user_id).unwrap() {
            let SavedSettings::Files(saved) = summary.settings else {
                panic!("settings of files expected");
            };
            assert_eq!(saved.databases.len(), 1, "{}", summary.name);
            assert!(saved.optimize, "{}", summary.name);
        }
        assert!(
            insert_copy(&db, &key, user_id + 1, id, &copy)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn imports_a_remote_database_into_a_file() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let folders = SourceFolders::of(Path::new(UNUSED));
        let connection = files_connection(
            "files",
            &[("main", ":memory:"), ("web", "https://example.com/v.db")],
        );
        let id = insert(&db, &key, user_id, &connection).unwrap();
        let path = absolute("v.db");
        let request = |alias: &str, path: &str| ImportRequest {
            alias: alias.to_string(),
            path: path.to_string(),
        };

        let import = import_of(&db, user_id, id, &request("web", &path), &folders)
            .unwrap()
            .unwrap();
        assert_eq!(import.from.address, "https://example.com/v.db");
        assert_eq!(import.to.scheme, Scheme::File);
        assert_eq!(import.to.address, path);
        // Only a remote database, of the connection, into a file.
        assert!(matches!(
            import_of(&db, user_id, id, &request("main", &path), &folders),
            Err(ConnectionsError::Invalid(ErrorDetail::NotRemote { .. }))
        ));
        assert!(matches!(
            import_of(&db, user_id, id, &request("web", "v.db"), &folders),
            Err(ConnectionsError::Invalid(ErrorDetail::Location { .. }))
        ));
        assert!(
            import_of(&db, user_id, id, &request("other", &path), &folders)
                .unwrap()
                .is_none()
        );
        let bob = store::ensure_user(&db, "b@example.com").unwrap();
        assert!(
            import_of(&db, bob, id, &request("web", &path), &folders)
                .unwrap()
                .is_none()
        );

        // Imported, the database is the file.
        assert!(!imported(&db, bob, id, "web", &import.to).unwrap());
        assert!(imported(&db, user_id, id, "web", &import.to).unwrap());
        let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
            panic!("settings of files expected");
        };
        assert_eq!(saved.databases[1].location, import.to);
    }

    #[test]
    fn names_the_main_database_as_its_engine_does() {
        let shop = absolute("shop.v2.duckdb");
        let mut connection = files_connection("d", &[("main", &shop), ("other", ":memory:")]);
        connection.engine = Engine::Duckdb;
        let NewSettings::Files(files) = &connection.settings else {
            unreachable!()
        };
        let aliases: Vec<String> = files
            .databases(Engine::Duckdb)
            .unwrap()
            .into_iter()
            .map(|(database, _)| database.alias)
            .collect();
        assert_eq!(aliases, ["shop", "other"]);
        // An attached database cannot take the name of the main one.
        let mut taken = files_connection("d", &[("main", &shop), ("SHOP", ":memory:")]);
        taken.engine = Engine::Duckdb;
        assert_eq!(
            refusal(&taken),
            ErrorDetail::DuplicateAlias {
                alias: "SHOP".to_string()
            }
        );
        // SQLite keeps `main`.
        let NewSettings::Files(files) = &files_connection("s", &[("x", &shop)]).settings else {
            unreachable!()
        };
        assert_eq!(files.databases(Engine::Sqlite).unwrap()[0].0.alias, "main");
    }

    #[test]
    fn refuses_databases_out_of_the_rules() {
        assert_eq!(
            refusal(&files_connection("f", &[])),
            ErrorDetail::MainDatabaseFirst
        );
        // The first database is the main one, whatever its name typed.
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let id = insert(
            &db,
            &key,
            user_id,
            &files_connection("f", &[("", ":memory:")]),
        )
        .unwrap();
        let saved = files_of(&db, user_id, Some(id))
            .unwrap()
            .remove(&id)
            .unwrap();
        assert_eq!(saved[0].alias, "main");
        assert_eq!(
            refusal(&files_connection(
                "f",
                &[("main", ":memory:"), ("Temp", ":memory:")]
            )),
            ErrorDetail::ReservedAlias {
                alias: "Temp".to_string()
            }
        );
        assert_eq!(
            refusal(&files_connection(
                "f",
                &[("main", ":memory:"), ("a", ":memory:"), ("A", ":memory:")]
            )),
            ErrorDetail::DuplicateAlias {
                alias: "A".to_string()
            }
        );
        let attached_max = files_rules(Engine::Sqlite).unwrap().attached_max.unwrap();
        let many: Vec<(String, &str)> = (0..=attached_max)
            .map(|index| (format!("s{index}"), ":memory:"))
            .collect();
        let mut databases: Vec<(&str, &str)> = vec![("main", ":memory:")];
        databases.extend(
            many.iter()
                .map(|(schema, location)| (schema.as_str(), *location)),
        );
        assert_eq!(
            refusal(&files_connection("f", &databases)),
            ErrorDetail::TooManyDatabases { max: 10 }
        );
        assert!(matches!(
            refusal(&files_connection("f", &[("main", "relative.db")])),
            ErrorDetail::Location {
                error: LocationError::RelativePath { .. },
                ..
            }
        ));
        let mut remote = files_connection("f", &[("main", "https://example.com/v.db")]);
        if let NewSettings::Files(files) = &mut remote.settings {
            files.databases[0].create = true;
        }
        assert!(matches!(
            refusal(&remote),
            ErrorDetail::Location {
                error: LocationError::NotCreatable { .. },
                ..
            }
        ));
        // A database attached from the navigator follows the same rules, and
        // goes after the others when saved in the connection.
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let id = insert(
            &db,
            &key,
            user_id,
            &files_connection("f", &[("main", ":memory:")]),
        )
        .unwrap();
        let rules = files_rules(Engine::Sqlite).unwrap();
        let other = attachment(&rules, "main", "other", ":memory:").unwrap();
        assert!(append_file(&db, user_id, id, &rules, &other).unwrap());
        assert!(matches!(
            append_file(
                &db,
                user_id,
                id,
                &rules,
                &attachment(&rules, "main", "OTHER", ":memory:").unwrap()
            ),
            Err(ConnectionsError::Invalid(
                ErrorDetail::DuplicateAlias { .. }
            ))
        ));
        assert!(!append_file(&db, user_id, id + 1, &rules, &other).unwrap());
        let saved = files_of(&db, user_id, Some(id))
            .unwrap()
            .remove(&id)
            .unwrap();
        let schemas: Vec<&str> = saved
            .iter()
            .map(|database| database.alias.as_str())
            .collect();
        assert_eq!(schemas, ["main", "other"]);
        assert_eq!(
            attachment(&rules, "main", " other ", ":memory:")
                .unwrap()
                .alias,
            "other"
        );
        for schema in ["Main", "temp"] {
            assert!(matches!(
                attachment(&rules, "main", schema, ":memory:"),
                Err(ConnectionsError::Invalid(ErrorDetail::ReservedAlias { .. }))
            ));
        }
        assert!(matches!(
            attachment(&rules, "main", "other", "relative.db"),
            Err(ConnectionsError::Invalid(ErrorDetail::Location { .. }))
        ));
        // The settings of SQLite at connection are its pragmas, not those of MySQL.
        let mut connection = files_connection("f", &[("main", ":memory:")]);
        connection.init_sql = "SET NAMES utf8mb4".to_string();
        assert!(connection.validate().is_err());
    }
}
