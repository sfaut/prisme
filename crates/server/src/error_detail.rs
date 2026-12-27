//! Errors told to the user, as data: a code and its parameters.
//!
//! Every error that reaches the interface carries an `ErrorDetail`, next to
//! its English text (`Display`), which the logs and the history of the
//! queries keep. The interface writes its own message from the code, in the
//! user's language (`web/src/api/messages.ts`). The texts that Prisme does
//! not write (the target server's answer, the driver's or the system's
//! message, the SQL parser's) travel as they are, in their own field, for
//! the interface to introduce them.

use std::fmt;

use prisme_connectors::api::{ConnectorError, TlsMode};
use prisme_connectors::failure::{ConnectFailure, FailureCause};
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::LocationError;
use prisme_connectors::results::ResultFileError;
use prisme_dialects::classify::WriteKind;
use prisme_dialects::qualified::QualifiedKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::notebooks::files::FileError;

/// Field of an input checked by the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Field {
    /// Name of a connection, a document or a result tab.
    Name,
    /// Host of a connection.
    Host,
    /// Account of a connection.
    Username,
    /// Database chosen for a connection.
    DatabaseName,
    /// Port of a connection.
    Port,
    /// Certificate of authority of a connection to a server.
    TlsAuthority,
    /// Queries run when a connection opens.
    InitSql,
    /// Minutes a session stays open after its page closes.
    SessionTimeoutMinutes,
    /// First name of the user.
    FirstName,
    /// Last name of the user.
    LastName,
    /// Days the history of the queries is kept.
    HistoryRetentionDays,
    /// Days the debug messages are kept.
    DebugRetentionDays,
    /// Days a closed editor stays reopenable.
    ClosedEditorsRetentionDays,
    /// Spaces of an indentation level in the SQL editor.
    IndentSize,
    /// Delay between the last change of the text of an SQL editor and its
    /// save, in milliseconds.
    EditorSaveMs,
    /// Largest text of an SQL editor that is saved, in megabytes.
    EditorMaxMegabytes,
    /// Longest text of a `GROUP_CONCAT` of the Pivoteur, in bytes.
    ConcatMaxBytes,
    /// Shortest delay between two computations of the Pivoteur during the
    /// reception of the rows, in milliseconds.
    PivotRefreshMs,
    /// Longest wait for the connection to a web server, in seconds.
    RemoteConnectTimeoutSeconds,
    /// Longest wait for a whole download, in minutes.
    RemoteDownloadTimeoutMinutes,
    /// Largest remote file downloaded, in megabytes.
    RemoteMaxMegabytes,
    /// Days after which an unused copy of a remote file is deleted.
    RemoteCacheDays,
    /// Alias of a database of a source held in files, its name in the
    /// sessions.
    Alias,
    /// Folder the statements of a source held in files reach.
    AllowedFolder,
    /// Time zone of the sessions.
    TimeZone,
    /// Description of a saved editor.
    Description,
    /// Badge of a saved editor.
    Badge,
    /// Largest automatic height of the SQL of a cell of a notebook, in lines.
    NotebookSqlLines,
    /// Height of a result in a notebook, in rows.
    NotebookResultRows,
    /// Width of the column of a notebook, in percent of the room.
    NotebookWidthPercent,
    /// Links between cells drawn side by side in the list of a notebook.
    NotebookLinkLevels,
    /// Gap between two of these links, in pixels.
    NotebookLinkGap,
}

impl fmt::Display for Field {
    /// Name of the field in the API, for example `database_name`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = serde_json::to_value(self)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default();
        formatter.write_str(&name)
    }
}

/// What went wrong, for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
#[serde(tag = "code", rename_all = "snake_case")]
pub(crate) enum ErrorDetail {
    /// Missing resource, or one belonging to another user.
    #[error("resource not found")]
    NotFound,
    /// Internal error, detailed in the server's log only.
    #[error("internal error, see the server log")]
    Internal,
    /// The editor of a session has no connection.
    #[error("no connection chosen for this editor")]
    NoConnection,
    /// Text field too short or too long, in characters.
    #[error("{field}: between {min} and {max} characters expected, {length} received")]
    FieldLength {
        /// Field checked.
        field: Field,
        /// Characters at least.
        min: u32,
        /// Characters at most.
        max: u32,
        /// Characters received.
        length: u32,
    },
    /// Name longer than its server reads it, in bytes of UTF-8: the server
    /// would cut it without an error (`ServerRules::name_max_bytes`).
    #[error("{field}: {max} bytes at most in UTF-8, {length} received")]
    NameBytes {
        /// Field checked.
        field: Field,
        /// Bytes at most.
        max: u32,
        /// Bytes received.
        length: u32,
    },
    /// Text that is not a connection URL (several hosts, a port that is
    /// not a number...).
    #[error("not a connection URL: {reason}")]
    UnreadableConnectionUrl {
        /// What the reading of the URL met, in English.
        reason: String,
    },
    /// Connection URL whose scheme no engine of servers takes.
    #[error("no engine of servers takes the scheme `{scheme}`")]
    UnknownUrlScheme {
        /// Scheme of the URL, in lower case.
        scheme: String,
    },
    /// Change of the database of a session that opens its connection again
    /// (PostgreSQL), while a transaction is open on it.
    #[error("the database of the session changes once its transaction has ended")]
    DatabaseChangeInTransaction,
    /// Number out of its bounds.
    #[error("{field}: must be between {min} and {max}")]
    FieldRange {
        /// Field checked.
        field: Field,
        /// Smallest value allowed.
        min: u32,
        /// Largest value allowed.
        max: u32,
    },
    /// Text of an SQL editor larger than the setting allows
    /// (`editor_max_megabytes`): it is not saved.
    #[error("sql: {bytes} bytes, above the limit of {max_megabytes} MB set in the settings")]
    EditorTextTooLarge {
        /// Bytes of the text received, in UTF-8.
        bytes: u32,
        /// Largest text saved, in megabytes.
        max_megabytes: u32,
    },
    /// Row limit outside the list of choices.
    #[error("row_limit: {value} is not allowed, possible choices: {choices:?}")]
    RowLimitNotAllowed {
        /// Limit received.
        value: u32,
        /// Limits allowed.
        choices: Vec<u32>,
    },
    /// The user already has a connection with this name.
    #[error("a connection named \"{name}\" already exists")]
    DuplicateConnectionName {
        /// Name taken.
        name: String,
    },
    /// The settings of a connection are not of the family of its engine.
    #[error("settings: not those of the engine {engine}")]
    SettingsFamily {
        /// Key of the engine.
        engine: String,
    },
    /// A source held in files has no database: its main one, the first,
    /// is required.
    #[error("databases: the main one, first, is required")]
    MainDatabaseFirst,
    /// More databases attached to the main one than the engine attaches.
    #[error("databases: {max} attached at most")]
    TooManyDatabases {
        /// Databases attached at most.
        max: u32,
    },
    /// An alias given twice in a connection, as its engine compares them.
    #[error("alias {alias}: given twice")]
    DuplicateAlias {
        /// Alias given twice.
        alias: String,
    },
    /// An alias the engine keeps for itself (`FilesRules`): that of the main
    /// database for an attached one, or a reserved name.
    #[error("alias {alias}: reserved by the engine")]
    ReservedAlias {
        /// Alias refused.
        alias: String,
    },
    /// The location of a database refused, or where an empty database could
    /// not be created.
    #[error("alias {alias}: {error}")]
    Location {
        /// Alias of the database.
        alias: String,
        /// Why the location is refused.
        error: LocationError,
    },
    /// A database to import that is not remote: only a copy of a web file
    /// is imported into a local file.
    #[error("alias {alias}: not a remote database")]
    NotRemote {
        /// Alias of the database.
        alias: String,
    },
    /// A time zone that is no name of the IANA database.
    #[error("time_zone: \"{value}\" is no name of a time zone")]
    InvalidTimeZone {
        /// Time zone refused.
        value: String,
    },
    /// A language that is no code of a language (`fr`, `pt`).
    #[error("language: \"{value}\" is no code of a language")]
    InvalidLanguage {
        /// Language refused.
        value: String,
    },

    /// Settings of the charts that cannot be kept: too long, or a palette
    /// without a name or whose colors are none.
    #[error("charts: settings too long, or a palette that cannot be read")]
    InvalidCharts,
    /// A TLS mode that the engine does not offer (`ServerRules::tls_modes`).
    #[error("tls_mode {}: not offered by {engine}", mode.key())]
    TlsModeNotOffered {
        /// Mode refused.
        mode: TlsMode,
        /// Key of the engine.
        engine: String,
    },
    /// A certificate of authority that cannot be read.
    #[error("tls_authority: {reason}")]
    InvalidTlsAuthority {
        /// Why it cannot be read, in English.
        reason: String,
    },
    /// An allowed folder given by a relative path.
    #[error("allowed folder {folder}: an absolute path is expected")]
    RelativeFolder {
        /// Folder refused.
        folder: String,
    },
    /// An allowed folder given twice in a connection.
    #[error("allowed folder {folder}: given twice")]
    DuplicateFolder {
        /// Folder given twice.
        folder: String,
    },
    /// A query of `init_sql` is not understood by Prisme.
    #[error("init_sql: \"{statement}\": query not understood by Prisme")]
    InitSqlNotUnderstood {
        /// Query refused.
        statement: String,
    },
    /// A query of `init_sql` would change the whole server.
    #[error(
        "init_sql: \"{statement}\": a global setting would change the whole server; \
         only session settings are allowed"
    )]
    InitSqlGlobalSetting {
        /// Query refused.
        statement: String,
    },
    /// A query of `init_sql` is not a setting.
    #[error("init_sql: \"{statement}\": only session settings (SET ...) are allowed")]
    InitSqlNotSetting {
        /// Query refused.
        statement: String,
    },
    /// The connection to the target server could not open.
    #[error("{failure}")]
    Connect {
        /// Why.
        failure: ConnectFailure,
    },
    /// The target server returned no version.
    #[error("the server returned no version")]
    MissingVersion,
    /// A query of `init_sql` failed when the connection opened.
    #[error("on-connect query \"{statement}\" failed: {cause}")]
    InitQueryFailed {
        /// Query that failed.
        statement: String,
        /// Answer of the server, or message of the driver.
        cause: FailureCause,
    },
    /// A query failed on the target server, or its connection broke.
    #[error("{cause}")]
    QueryFailed {
        /// Flavor of the server, when the connection told it.
        flavor: Option<Flavor>,
        /// Answer of the server, or message of the driver or of the system.
        cause: FailureCause,
    },
    /// A read of the catalog failed.
    #[error("cannot read the catalog ({}): {cause}", schema.as_deref().unwrap_or("databases"))]
    CatalogUnreadable {
        /// Database being read, absent for the list of the databases.
        schema: Option<String>,
        /// Flavor of the server.
        flavor: Flavor,
        /// Answer of the server, or message of the driver.
        cause: FailureCause,
    },
    /// The user stopped the query.
    #[error("query interrupted by the user")]
    QueryInterrupted,
    /// The session ended before the query.
    #[error("session closed before the end of the query")]
    SessionClosed,
    /// Two files bear the number of a notebook.
    #[error("several files for one notebook: {}", files.join(", "))]
    NotebookFileSeveral {
        /// Names of the files.
        files: Vec<String>,
    },
    /// The file of a notebook comes from a newer Prisme.
    #[error("the file of the notebook comes from a newer version of Prisme")]
    NotebookFileNewer,
    /// The file of a notebook was not written by Prisme.
    #[error("the file of the notebook was not written by Prisme")]
    NotebookFileForeign,
    /// The file of a notebook cannot be read or written.
    #[error("the file of the notebook cannot be used: {cause}")]
    NotebookFileUnusable {
        /// Message of DuckDB or of the system.
        cause: String,
    },
    /// The server closed the connection of the session (`RELEASE`,
    /// `completion_type = 2`, `KILL`, restart...): the session ends.
    #[error("the server closed the connection of the session")]
    ConnectionClosedByServer,
    /// The text to run holds no query.
    #[error("no query to run")]
    NoQuery,
    /// The text to run holds several queries.
    #[error("{count} queries received: one query at a time")]
    MultipleQueries {
        /// Queries received.
        count: u32,
    },
    /// Query of a batch run in sequence, not run because a previous one failed.
    #[error("query not run: a previous query of the batch failed")]
    QuerySkipped,
    /// A write, while the query sessions are read-only.
    #[error("write refused: the query sessions are read-only")]
    WriteReadOnly,
    /// A write whose switches are off in the settings of the user.
    #[error(
        "write refused: {} not allowed in the settings",
        kinds.iter().map(|kind| kind.as_str()).collect::<Vec<_>>().join(", ")
    )]
    WriteNotAllowed {
        /// Kinds of write the query needs and the settings do not allow.
        kinds: Vec<WriteKind>,
    },
    /// A `DROP` or a `TRUNCATE` naming an object without its database, while
    /// the settings of the user require it.
    #[error(
        "refused: {} must name the database of its object",
        kinds.iter().map(|kind| kind.statement()).collect::<Vec<_>>().join(", ")
    )]
    UnqualifiedName {
        /// Kinds of statement that name an object without its database.
        kinds: Vec<QualifiedKind>,
    },
    /// An `ATTACH` naming its file by its path alone, on a SQLite connection
    /// whose main database is in memory (`memdb`), where it would attach an
    /// empty database in memory instead of the file: `uri` names the file on
    /// the disk.
    #[error("ATTACH of {path} refused: the main database is in memory, name the file {uri}")]
    AttachPathInMemory {
        /// Path written in the `ATTACH`.
        path: String,
        /// URI that opens the file on the disk.
        uri: String,
    },
    /// A write that no switch allows: procedure call, database, trigger,
    /// account, file, server setting...
    #[error("write refused: no setting allows this statement")]
    WriteForbidden,
    /// A control of the transaction that would lift the read-only mode of
    /// the session (`START TRANSACTION READ WRITE`, `SET TRANSACTION READ
    /// WRITE`...), while the query sessions are read-only.
    #[error("transaction refused: it would lift the read-only mode of the query sessions")]
    ReadWriteTransactionReadOnly,
    /// A statement of a distributed transaction, which Prisme does not
    /// support: XA of MySQL and MariaDB, the prepared transactions of
    /// PostgreSQL.
    #[error(
        "query refused: Prisme does not support distributed transactions (XA, PREPARE TRANSACTION)"
    )]
    XaTransactionUnsupported,
    /// The refresh of a result tab whose query cannot run again that way
    /// (`prisme_dialects::refresh`): a write, a setting of the session, a
    /// statement that runs others.
    #[error("refresh refused: this query only runs again from the editor")]
    RefreshRefused,
    /// A query that Prisme cannot parse, so cannot prove to be a read.
    #[error("query refused: Prisme cannot parse it, so it cannot check that it is a read")]
    UnparsedQueryRefused,
    /// A clause that belongs to the client that reads the rows (`FORMAT`,
    /// `INTO OUTFILE`, `FROM INFILE` of ClickHouse): Prisme is that client.
    #[error("query refused: Prisme reads the rows itself, remove the clause {clause}")]
    OutputClauseRefused {
        /// Words of the clause.
        clause: String,
    },
    /// The settings of the user could not be read.
    #[error("unreadable user settings, see the server log")]
    SettingsUnreadable,
    /// The interface sent a message the server does not understand.
    #[error("invalid message: {cause}")]
    InvalidMessage {
        /// Message of the JSON reader.
        cause: String,
    },
    /// The SQL parser does not understand the query.
    #[error("Query not understood by Prisme: {cause}")]
    QueryNotUnderstood {
        /// Message of the SQL parser (`sqlparser`).
        cause: String,
    },
    /// An export of a query that is not a read: only a read returns rows.
    #[error("export refused: only a read can be exported")]
    ExportNotRead,
    /// An export whose columns cannot be told apart: several have the same name.
    #[error("export refused: several columns are named {}", names.join(", "))]
    DuplicateColumns {
        /// Each name given to several columns, once.
        names: Vec<String>,
    },
    /// Failure of the exports folder: file not created, not written or not
    /// deleted (opened in another program...).
    #[error("exports folder: {cause}")]
    ExportFile {
        /// Message of the system.
        cause: String,
    },
    /// A path of the files of the navigator outside the allowed folders of
    /// its connection, or on a connection that lists none (switch off).
    #[error("path {path}: outside the allowed folders of the connection")]
    OutsideAllowedFolders {
        /// Path refused.
        path: String,
    },
    /// A folder of the files of the navigator that cannot be read.
    #[error("folder {path}: {cause}")]
    FolderUnreadable {
        /// Path of the folder.
        path: String,
        /// Message of the system.
        cause: String,
    },
    /// A file whose columns are asked, of a format its engine does not read
    /// as a table (a database, which it attaches).
    #[error("file {path}: not read by the engine of the connection")]
    FileNotRead {
        /// Path of the file.
        path: String,
    },
    /// The file of an export is no longer in the exports folder.
    #[error("export file missing from the exports folder: {file}")]
    ExportFileMissing {
        /// Name of the file in the exports folder.
        file: String,
    },
    /// A connection that documents still use is not deleted.
    #[error("the connection is used by {}", documents.join(", "))]
    ConnectionInUse {
        /// Names of the documents, the open ones first.
        documents: Vec<String>,
    },
    /// The name of a notebook, that of its file, has a character forbidden in
    /// the name of a file.
    #[error("the name of a notebook cannot contain {character}")]
    NameCharacter {
        /// First character refused.
        character: String,
    },
    /// The name of a cell ends as that of a result being received, which
    /// Prisme keeps for itself.
    #[error("the name of a cell cannot end with \"{suffix}\"")]
    CellNameReserved {
        /// End refused.
        suffix: String,
    },
    /// Another cell of the notebook has this name, case ignored.
    #[error("a cell named \"{name}\" already exists in the notebook")]
    DuplicateCellName {
        /// Name taken.
        name: String,
    },
    /// A second query of a cell that returns rows: a cell has one result.
    #[error("a cell has one result: this query needs a cell of its own")]
    SecondResult,
    /// A cell on the notebook changes the result of a cell, or takes its
    /// name: only the run of a cell writes its result.
    #[error("\"{name}\" belongs to the results of the cells: only their runs change it")]
    ResultProtected {
        /// Table as the statement names it.
        name: String,
    },
    /// A cell reads its own result, through the cells it reads.
    #[error("the cell reads itself: {}", cells.join(" > "))]
    CellCycle {
        /// Names of the cells, from the one that runs back to it, each reading
        /// the next one.
        cells: Vec<String>,
    },
    /// The place of a folder of the library already holds a folder of this
    /// name, case ignored.
    #[error("a folder named \"{name}\" already exists here")]
    DuplicateLibraryFolder {
        /// Name taken.
        name: String,
    },
    /// A folder of the library still holds folders or editors: only an empty
    /// folder is deleted.
    #[error("the folder is not empty")]
    LibraryFolderNotEmpty,
    /// A folder of the library moved into itself or into one of its
    /// subfolders.
    #[error("a folder cannot move into itself or one of its subfolders")]
    LibraryFolderCycle,
}

impl ErrorDetail {
    /// Detail of the failure `error` of the file of a notebook.
    pub(crate) fn of_notebook_file(error: &FileError) -> Self {
        match error {
            FileError::Several(files) => Self::NotebookFileSeveral {
                files: files.clone(),
            },
            FileError::File(ResultFileError::Newer { .. }) => Self::NotebookFileNewer,
            FileError::File(ResultFileError::Unversioned) => Self::NotebookFileForeign,
            FileError::File(ResultFileError::Engine(_)) | FileError::Io(_) => {
                Self::NotebookFileUnusable {
                    cause: error.to_string(),
                }
            }
        }
    }

    /// Detail of a failure of a connector.
    ///
    /// # Arguments
    ///
    /// * `error` - Failure of the connector.
    /// * `flavor` - Flavor of the source, when the connection told it.
    pub(crate) fn of_connector(error: &ConnectorError, flavor: Option<Flavor>) -> Self {
        match error {
            ConnectorError::Connect(failure) => Self::Connect {
                failure: failure.clone(),
            },
            ConnectorError::MissingVersion => Self::MissingVersion,
            // A location refused is told as a source that cannot be reached.
            ConnectorError::Location(error) => Self::Connect {
                failure: ConnectFailure::Location {
                    error: error.clone(),
                },
            },
            ConnectorError::Init { statement, cause } => Self::InitQueryFailed {
                statement: statement.clone(),
                cause: cause.clone(),
            },
            ConnectorError::AttachPathInMemory { path, uri } => Self::AttachPathInMemory {
                path: path.clone(),
                uri: uri.clone(),
            },
            ConnectorError::Query(_) | ConnectorError::Unsupported(_) => Self::QueryFailed {
                flavor,
                cause: error.cause(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_its_code_and_parameters() {
        let detail = ErrorDetail::FieldLength {
            field: Field::DatabaseName,
            min: 0,
            max: 64,
            length: 70,
        };
        assert_eq!(
            serde_json::to_value(&detail).unwrap(),
            serde_json::json!({
                "code": "field_length",
                "field": "database_name",
                "min": 0,
                "max": 64,
                "length": 70,
            })
        );
        assert_eq!(
            detail.to_string(),
            "database_name: between 0 and 64 characters expected, 70 received"
        );
    }

    #[test]
    fn keeps_the_text_of_the_target_server_apart() {
        let error = ConnectorError::Init {
            statement: "SET NAMES utf8mb4".to_string(),
            cause: FailureCause::Server {
                number: 1115,
                sqlstate: "42000".to_string(),
                message: "Unknown character set: 'utf8mb4'".to_string(),
            },
        };
        let detail = ErrorDetail::of_connector(&error, Some(Flavor::MariaDb));
        assert_eq!(
            serde_json::to_value(&detail).unwrap(),
            serde_json::json!({
                "code": "init_query_failed",
                "statement": "SET NAMES utf8mb4",
                "cause": {
                    "source": "server",
                    "number": 1115,
                    "sqlstate": "42000",
                    "message": "Unknown character set: 'utf8mb4'",
                },
            })
        );
        assert_eq!(
            detail.to_string(),
            "on-connect query \"SET NAMES utf8mb4\" failed: ERROR 1115 (42000): Unknown character set: 'utf8mb4'"
        );
    }
}
