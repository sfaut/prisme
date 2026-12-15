//! Errors of the MySQL / MariaDB connector, in the neutral form of
//! `ConnectorError`: connection failures to a server, and what the driver
//! or the server said about them.
//!
//! The driver returns technical errors ("Input/output error: os error
//! 10061", "Server error: ERROR 1045..."). `describe` turns them into a
//! `ConnectFailure` that says what is wrong and what to check, and
//! `FailureCause::from` sorts them by the author of their text
//! (`crate::failure`).

use crate::api::ConnectorError;
use crate::failure::{ConnectFailure, FailureCause};
use crate::server::{self, ServerTarget};
use crate::tls;
use mysql_async::{DriverError, IoError};

/// MySQL error code: access denied (password, or account unknown for this host).
const ER_ACCESS_DENIED: u16 = 1045;

/// MySQL error code: the account has no access to the requested database.
const ER_DB_ACCESS_DENIED: u16 = 1044;

/// MySQL error code: unknown database.
const ER_BAD_DB: u16 = 1049;

/// MySQL error code: connection refused for this host.
const ER_HOST_NOT_PRIVILEGED: u16 = 1130;

/// MySQL error code: statement stopped by `KILL QUERY`, the same in
/// MariaDB.
const ER_QUERY_INTERRUPTED: u16 = 1317;

/// MySQL error code: a connection in clear refused by a server that requires
/// TLS (`require_secure_transport`), the same in MariaDB.
const ER_SECURE_TRANSPORT_REQUIRED: u16 = 3159;

impl crate::failure::DriverError for mysql_async::Error {
    fn cause(&self) -> FailureCause {
        FailureCause::from(self)
    }

    /// Stopped by `KILL QUERY` (`kill_query`).
    fn interrupted(&self) -> bool {
        matches!(self, mysql_async::Error::Server(server) if server.code == ER_QUERY_INTERRUPTED)
    }

    /// Never: a server holds no file that Prisme opens.
    fn not_a_database(&self) -> bool {
        false
    }
}

impl From<&mysql_async::Error> for FailureCause {
    /// Sorts a driver error by the author of its text.
    fn from(error: &mysql_async::Error) -> Self {
        match error {
            mysql_async::Error::Server(server) => Self::Server {
                number: server.code,
                sqlstate: server.state.clone(),
                message: server.message.clone(),
            },
            mysql_async::Error::Io(IoError::Io(io)) => Self::System {
                message: io.to_string(),
            },
            _ => Self::Driver {
                message: error.to_string(),
            },
        }
    }
}

/// Failure of a connection to the server of `target`, reported by the
/// driver.
pub(super) fn describe(target: &ServerTarget, error: &mysql_async::Error) -> ConnectFailure {
    let settings = &target.settings;
    let database = || target.database().unwrap_or_default().to_string();
    let address = settings.address();
    let cause = FailureCause::from(error);
    match error {
        mysql_async::Error::Io(IoError::Io(io)) => match tls::refused_certificate(io) {
            Some(refusal) => ConnectFailure::TlsCertificate {
                address,
                cause: FailureCause::Driver {
                    message: refusal.to_string(),
                },
            },
            None => server::network_failure(settings, io, cause),
        },
        mysql_async::Error::Server(server) => match server.code {
            ER_ACCESS_DENIED => ConnectFailure::AccessDenied {
                username: settings.username.clone(),
                cause,
            },
            ER_HOST_NOT_PRIVILEGED => ConnectFailure::HostNotAllowed {
                username: settings.username.clone(),
                cause,
            },
            ER_BAD_DB => ConnectFailure::UnknownDatabase {
                database: database(),
                address,
            },
            ER_DB_ACCESS_DENIED => ConnectFailure::DatabaseAccessDenied {
                username: settings.username.clone(),
                database: database(),
            },
            ER_SECURE_TRANSPORT_REQUIRED => ConnectFailure::TlsRequired { address, cause },
            _ => ConnectFailure::ServerRefused { address, cause },
        },
        mysql_async::Error::Driver(DriverError::NoClientSslFlagFromServer) => {
            ConnectFailure::TlsUnavailable { address }
        }
        mysql_async::Error::Driver(DriverError::UnknownAuthPlugin { name }) => {
            ConnectFailure::UnsupportedAuthentication {
                username: settings.username.clone(),
                plugin: name.clone(),
            }
        }
        _ => ConnectFailure::Other { address, cause },
    }
}

impl From<mysql_async::Error> for ConnectorError {
    /// A failure on an open connection: failed statement, lost
    /// connection...
    fn from(error: mysql_async::Error) -> Self {
        Self::Query(FailureCause::from(&error))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};

    use mysql_async::ServerError;
    use secrecy::SecretString;

    use super::*;
    use crate::api::{ServerSettings, TlsSettings};

    fn target() -> ServerTarget {
        ServerTarget::from(ServerSettings {
            host: "192.168.0.4".to_string(),
            port: 3307,
            username: "root".to_string(),
            password: SecretString::from("x"),
            database_name: "shop".to_string(),
            tls: TlsSettings::default(),
        })
    }

    fn io_error(kind: ErrorKind) -> mysql_async::Error {
        mysql_async::Error::Io(IoError::Io(io::Error::from(kind)))
    }

    fn server_error(code: u16) -> mysql_async::Error {
        mysql_async::Error::Server(ServerError {
            code,
            message: "server message".to_string(),
            state: "28000".to_string(),
        })
    }

    #[test]
    fn explains_network_failures() {
        let address = "192.168.0.4:3307".to_string();
        assert_eq!(
            describe(&target(), &io_error(ErrorKind::ConnectionRefused)),
            ConnectFailure::Refused {
                address: address.clone()
            }
        );
        assert_eq!(
            describe(&target(), &io_error(ErrorKind::TimedOut)),
            ConnectFailure::Unreachable {
                address: address.clone()
            }
        );
        let failure = server::timeout(&target().settings, std::time::Duration::from_secs(10));
        assert_eq!(
            failure,
            ConnectFailure::Timeout {
                address,
                seconds: 10
            }
        );
        assert!(
            failure
                .to_string()
                .starts_with("192.168.0.4:3307 does not answer (10 s timeout exceeded)")
        );
    }

    #[test]
    fn explains_server_refusals() {
        let denied = describe(&target(), &server_error(ER_ACCESS_DENIED));
        assert_eq!(
            denied,
            ConnectFailure::AccessDenied {
                username: "root".to_string(),
                cause: FailureCause::Server {
                    number: ER_ACCESS_DENIED,
                    sqlstate: "28000".to_string(),
                    message: "server message".to_string(),
                },
            }
        );
        assert!(
            denied
                .to_string()
                .starts_with("access denied for the account \"root\"")
        );
        assert!(
            describe(&target(), &server_error(ER_HOST_NOT_PRIVILEGED))
                .to_string()
                .starts_with("the server refuses connections from this machine")
        );
        assert_eq!(
            describe(&target(), &server_error(ER_BAD_DB)).to_string(),
            "the database \"shop\" does not exist on 192.168.0.4:3307"
        );
    }

    #[test]
    fn sorts_the_causes_by_author() {
        assert!(matches!(
            FailureCause::from(&io_error(ErrorKind::BrokenPipe)),
            FailureCause::System { .. }
        ));
        assert!(matches!(
            FailureCause::from(&mysql_async::Error::Driver(DriverError::ConnectionClosed)),
            FailureCause::Driver { .. }
        ));
    }

    #[test]
    fn tells_a_statement_stopped_by_kill_query() {
        use crate::failure::DriverError;

        assert!(server_error(ER_QUERY_INTERRUPTED).interrupted());
        assert!(!server_error(1045).interrupted());
        assert!(!server_error(ER_QUERY_INTERRUPTED).not_a_database());
    }
}
