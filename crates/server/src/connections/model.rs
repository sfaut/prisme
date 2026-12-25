//! What the API receives and sends of the connections: the settings
//! typed, the connections saved, their last probe, and the errors.

use prisme_connectors::api::{Capabilities, Engine, Family, FileDatabase, TlsMode};
use prisme_connectors::flavor::Flavor;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::validate::SESSION_TIMEOUT_DEFAULT_MINUTES;
use crate::error_detail::ErrorDetail;
use crate::secrets::SecretError;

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
    pub(super) fn family(&self) -> Family {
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
    /// How the connections use TLS. Absent: `prefer`.
    #[serde(default)]
    #[ts(optional, as = "Option<TlsMode>")]
    pub tls_mode: TlsMode,
    /// Certificates of the authorities that check the server, as PEM text.
    /// Absent or empty: the authorities known to Prisme.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub tls_authority: String,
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
    /// What the engine allows, from its driver: the page offers only that
    /// (opening a session on a namespace of its choice...), without knowing
    /// the engines.
    pub capabilities: Capabilities,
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
    /// How the connections use TLS.
    pub tls_mode: TlsMode,
    /// Certificates of the authorities that check the server, as PEM text,
    /// empty string for the authorities known to Prisme.
    pub tls_authority: String,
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

    /// Documents of the user still use the connection: their names.
    #[error("connection used by {}", .0.join(", "))]
    InUse(Vec<String>),

    /// Encryption or decryption of the password failed.
    #[error(transparent)]
    Secret(#[from] SecretError),

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),
}
