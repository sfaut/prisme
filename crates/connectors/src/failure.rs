//! Failures of the connectors, as data: why a connection could not open
//! (`ConnectFailure`), and the text written outside Prisme that explains a
//! failure (`FailureCause`). A failure carries its data, not a sentence: the
//! interface writes its message in the user's language, and quotes as they
//! are the texts written elsewhere (the server's answer, the driver's or the
//! system's message). Their `Display` is the English text of the logs. Each
//! connector sorts the errors of its driver into these forms, through the
//! same trait (`DriverError`): the trace of the statements and the opening
//! of a database held in files (`ConnectFailure::opening`) read every driver
//! alike.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::location::{Location, LocationError};

/// Error of a driver, as every connector tells it: the trace of its
/// statements (`sql_log`), and the opening of a database held in files.
pub(crate) trait DriverError {
    /// Text written outside Prisme that explains the error: the answer of
    /// the source, or the message of the driver or of the system.
    fn cause(&self) -> FailureCause;

    /// Did the user stop the statement?
    fn interrupted(&self) -> bool;

    /// Is the file the driver opened not a database of its engine?
    fn not_a_database(&self) -> bool;
}

impl ConnectFailure {
    /// Why the database at `location` could not be opened, from the error
    /// of its driver: not a database, or a file it cannot open.
    pub(crate) fn opening(location: &Location, error: &impl DriverError) -> Self {
        let location = location.input().to_string();
        let cause = error.cause();
        if error.not_a_database() {
            Self::NotADatabase { location, cause }
        } else {
            Self::FileUnreadable { location, cause }
        }
    }
}

/// Text written outside Prisme that explains a failure, as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum FailureCause {
    /// Answer of the target server, in the language of its `lc_messages`.
    #[error("ERROR {number} ({sqlstate}): {message}")]
    Server {
        /// Error number of the server, for example 1146.
        number: u16,
        /// SQLSTATE of the error, for example `42S02`.
        sqlstate: String,
        /// Message of the server.
        message: String,
    },
    /// Answer of an engine that names its errors by a code (SQLite,
    /// DuckDB, PostgreSQL), boxed: its notes would make every failure as
    /// large as it.
    #[error("{0}")]
    Engine(Box<EngineAnswer>),
    /// Message of the driver (`mysql_async`, `rusqlite`), in English.
    #[error("{message}")]
    Driver {
        /// Message of the driver.
        message: String,
    },
    /// Message of the operating system (network), in its language.
    #[error("{message}")]
    System {
        /// Message of the system.
        message: String,
    },
}

/// Answer of an engine that names its errors by a code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
#[error("{name} ({code}): {message}{}", notes(detail.as_deref(), hint.as_deref()))]
pub struct EngineAnswer {
    /// Code of the error in the engine, as text (`2067` for SQLite's
    /// `SQLITE_CONSTRAINT_UNIQUE`).
    pub code: String,
    /// Name of the code in the engine (`SQLITE_CONSTRAINT_UNIQUE`).
    pub name: String,
    /// Message of the engine, in its language.
    pub message: String,
    /// Character of the statement where the error is, counted from 1, line
    /// breaks included, for the editor to underline it; `None` when the
    /// engine gives none, or gives one in another statement (a function
    /// called by this one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub position: Option<u32>,
    /// What the engine adds to its message about this error (the row that
    /// breaks a constraint), in its language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
    /// What the engine advises to do, in its language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hint: Option<String>,
}

impl FailureCause {
    /// Answer of an engine, of `code` named `name`, without a position, a
    /// detail or a hint.
    pub fn engine(code: String, name: String, message: String) -> Self {
        Self::Engine(Box::new(EngineAnswer {
            code,
            name,
            message,
            position: None,
            detail: None,
            hint: None,
        }))
    }
}

/// Lines of the detail and the hint of an answer of an engine, in the logs,
/// as `psql` writes them (`DETAIL: ...`, `HINT: ...`).
fn notes(detail: Option<&str>, hint: Option<&str>) -> String {
    let mut notes = String::new();
    for (label, note) in [("DETAIL", detail), ("HINT", hint)] {
        if let Some(note) = note {
            notes += &format!("\n{label}: {note}");
        }
    }
    notes
}

/// Why a connection could not open. `address` is `host:port` for a server;
/// `location` is the location of a file, as typed (a path, a URL).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ConnectFailure {
    /// No server listens on the port, or it only accepts local connections.
    #[error(
        "{address} refuses the connection: no server listens on this port, \
         or it only accepts local connections (bind-address)"
    )]
    Refused {
        /// Address of the server.
        address: String,
    },
    /// The network does not reach the server.
    #[error("{address} is unreachable: server down, wrong address or firewall")]
    Unreachable {
        /// Address of the server.
        address: String,
    },
    /// The server did not answer within the connection delay.
    #[error(
        "{address} does not answer ({seconds} s timeout exceeded): server down, \
         wrong address or port, or firewall"
    )]
    Timeout {
        /// Address of the server.
        address: String,
        /// Connection delay, in seconds.
        seconds: u64,
    },
    /// Wrong password, or account not allowed from this machine.
    #[error(
        "access denied for the account \"{username}\": wrong password, or account not \
         allowed from this machine (the server answers: {cause})"
    )]
    AccessDenied {
        /// Connection account.
        username: String,
        /// Answer of the server.
        cause: FailureCause,
    },
    /// No account of this name is allowed from this machine.
    #[error(
        "the server refuses connections from this machine: no account \"{username}\" is \
         allowed from this address (the server answers: {cause})"
    )]
    HostNotAllowed {
        /// Connection account.
        username: String,
        /// Answer of the server.
        cause: FailureCause,
    },
    /// The database chosen for the connection does not exist.
    #[error("the database \"{database}\" does not exist on {address}")]
    UnknownDatabase {
        /// Database chosen for the connection.
        database: String,
        /// Address of the server.
        address: String,
    },
    /// The account has no access to the database chosen for the connection.
    #[error("the account \"{username}\" has no access to the database \"{database}\"")]
    DatabaseAccessDenied {
        /// Connection account.
        username: String,
        /// Database chosen for the connection.
        database: String,
    },
    /// The server refuses the connection for another reason.
    #[error("{address} refuses the connection: {cause}")]
    ServerRefused {
        /// Address of the server.
        address: String,
        /// Answer of the server.
        cause: FailureCause,
    },
    /// The server does not offer TLS, which the mode of the connection
    /// requires (`TlsMode::Require` and stronger).
    #[error("{address} does not offer TLS, which the settings of the connection require")]
    TlsUnavailable {
        /// Address of the server.
        address: String,
    },
    /// The server only accepts connections over TLS, which the mode of the
    /// connection turns off (`TlsMode::Disable`).
    #[error(
        "{address} only accepts connections over TLS, which the settings of the connection \
         turn off (the server answers: {cause})"
    )]
    TlsRequired {
        /// Address of the server.
        address: String,
        /// Answer of the server.
        cause: FailureCause,
    },
    /// The certificate of the server does not pass the checks of the mode of
    /// the connection: an authority it does not know, another name...
    #[error(
        "the certificate of {address} is refused: {cause}; check the certificate of \
         authority of the connection, or the name of the host"
    )]
    TlsCertificate {
        /// Address of the server.
        address: String,
        /// Why the TLS library refuses it.
        cause: FailureCause,
    },
    /// The account uses an authentication method the driver does not know.
    #[error("the account \"{username}\" uses an unsupported authentication method ({plugin})")]
    UnsupportedAuthentication {
        /// Connection account.
        username: String,
        /// Authentication plugin of the account.
        plugin: String,
    },
    /// The file of a database does not exist.
    #[error("the file \"{location}\" does not exist")]
    FileNotFound {
        /// Location of the file, as typed.
        location: String,
    },
    /// The file is not a database of the engine.
    #[error("\"{location}\" is not a database: {cause}")]
    NotADatabase {
        /// Location of the file, as typed.
        location: String,
        /// Message of the engine.
        cause: FailureCause,
    },
    /// The file could not be opened: access refused, folder...
    #[error("cannot open \"{location}\": {cause}")]
    FileUnreadable {
        /// Location of the file, as typed.
        location: String,
        /// Message of the engine or of the system.
        cause: FailureCause,
    },
    /// The location could not be reached: a remote file, its copy.
    #[error("{error}")]
    Location {
        /// Why the location could not be reached.
        error: LocationError,
    },
    /// Any other failure, told by the driver or the system.
    #[error("cannot connect to {address}: {cause}")]
    Other {
        /// Address of the server.
        address: String,
        /// Message of the driver or of the system.
        cause: FailureCause,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_detail_and_the_hint_of_an_engine_in_the_logs() {
        let plain = FailureCause::engine(
            "23505".to_string(),
            "unique_violation".to_string(),
            "duplicate key value".to_string(),
        );
        assert_eq!(
            plain.to_string(),
            "unique_violation (23505): duplicate key value"
        );
        let noted = FailureCause::Engine(Box::new(EngineAnswer {
            code: "23505".to_string(),
            name: "unique_violation".to_string(),
            message: "duplicate key value".to_string(),
            position: Some(8),
            detail: Some("Key (k)=(1) already exists.".to_string()),
            hint: Some("Choose another key.".to_string()),
        }));
        assert_eq!(
            noted.to_string(),
            "unique_violation (23505): duplicate key value\n\
             DETAIL: Key (k)=(1) already exists.\n\
             HINT: Choose another key."
        );
    }

    #[test]
    fn sends_only_the_notes_an_engine_gives() {
        let cause =
            FailureCause::engine("1".to_string(), "SQLITE_ERROR".to_string(), "x".to_string());
        let sent = serde_json::to_value(&cause).unwrap();
        assert_eq!(
            sent,
            serde_json::json!({"source": "engine", "code": "1", "name": "SQLITE_ERROR", "message": "x"})
        );
        let read: FailureCause = serde_json::from_value(sent).unwrap();
        assert_eq!(read, cause);
    }
}
