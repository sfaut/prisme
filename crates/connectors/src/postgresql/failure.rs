//! Errors of the PostgreSQL connector, in the neutral form of
//! `ConnectorError`: why a connection could not open, said by what to
//! check (`docs/roadmaps/POSTGRESQL.md`, decision 27), and the answers of
//! the server on an open connection, with their code named
//! (`FailureCause::Engine`, `sqlstate.rs`).
//!
//! Measured on the six versions (`docs/reference/SQL-COMPARISON.md`, section 8,
//! "Connections: TLS, authentication, cancellation"): a wrong password
//! answers 28P01, and so does an unknown account under a rule
//! `scram-sha-256` or `md5` of `pg_hba.conf`; an unknown account under
//! `trust` answers 28000 "role ... does not exist"; a rule of `pg_hba.conf`
//! that refuses the connection answers 28000 "pg_hba.conf rejects
//! connection", which ends by "SSL off" (12, 13) or "no encryption" (from
//! 14) when only a connection over TLS would be accepted.

use super::wire::{OpenError, ServerError, WireError};
use crate::api::ConnectorError;
use crate::failure::{ConnectFailure, FailureCause};
use crate::server::{self, ServerTarget};
use crate::tls;

/// SQLSTATE of a wrong password (`invalid_password`).
const INVALID_PASSWORD: &str = "28P01";

/// SQLSTATE of a refused account, by `pg_hba.conf` or because it does not
/// exist (`invalid_authorization_specification`).
const INVALID_AUTHORIZATION: &str = "28000";

/// SQLSTATE of an unknown database (`invalid_catalog_name`).
const UNKNOWN_DATABASE: &str = "3D000";

/// SQLSTATE of an account without the right to connect to the database
/// (`insufficient_privilege`).
const INSUFFICIENT_PRIVILEGE: &str = "42501";

/// Failure of a connection to the server of `target`.
pub(super) fn describe(target: &ServerTarget, error: OpenError) -> ConnectFailure {
    let settings = &target.settings;
    let address = settings.address();
    match error {
        OpenError::TlsUnavailable => ConnectFailure::TlsUnavailable { address },
        OpenError::Authority(error) => ConnectFailure::TlsCertificate {
            address,
            cause: FailureCause::Driver {
                message: error.to_string(),
            },
        },
        OpenError::Unsupported(method) => ConnectFailure::UnsupportedAuthentication {
            username: settings.username.clone(),
            plugin: method,
        },
        OpenError::Wire(WireError::Io(io)) => match tls::refused_certificate(&io) {
            Some(refusal) => ConnectFailure::TlsCertificate {
                address,
                cause: FailureCause::Driver {
                    message: refusal.to_string(),
                },
            },
            None => {
                let cause = FailureCause::System {
                    message: io.to_string(),
                };
                server::network_failure(settings, &io, cause)
            }
        },
        OpenError::Wire(WireError::Server(answer)) => refusal(target, &answer),
        OpenError::Wire(error) => ConnectFailure::Other {
            address,
            cause: error.cause(),
        },
    }
}

/// Failure of a connection that the server refused by `answer`.
fn refusal(target: &ServerTarget, answer: &ServerError) -> ConnectFailure {
    let settings = &target.settings;
    let username = settings.username.clone();
    let database = || {
        target
            .database()
            .filter(|database| !database.is_empty())
            .unwrap_or(&settings.username)
            .to_string()
    };
    let cause = answer.cause();
    match answer.code.as_str() {
        INVALID_PASSWORD => ConnectFailure::AccessDenied { username, cause },
        INVALID_AUTHORIZATION if answer.message.contains("pg_hba.conf") => {
            // The connection went in clear, that a rule `hostssl` refuses.
            let in_clear =
                answer.message.ends_with("SSL off") || answer.message.ends_with("no encryption");
            if in_clear {
                ConnectFailure::TlsRequired {
                    address: settings.address(),
                    cause,
                }
            } else {
                ConnectFailure::HostNotAllowed { username, cause }
            }
        }
        INVALID_AUTHORIZATION => ConnectFailure::AccessDenied { username, cause },
        UNKNOWN_DATABASE => ConnectFailure::UnknownDatabase {
            database: database(),
            address: settings.address(),
        },
        INSUFFICIENT_PRIVILEGE => ConnectFailure::DatabaseAccessDenied {
            username,
            database: database(),
        },
        _ => ConnectFailure::ServerRefused {
            address: settings.address(),
            cause,
        },
    }
}

impl From<WireError> for ConnectorError {
    /// A failure on an open connection: failed statement, lost
    /// connection...
    fn from(error: WireError) -> Self {
        Self::Query(error.cause())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use secrecy::SecretString;

    use super::*;
    use crate::api::{ServerSettings, TlsSettings};

    fn target() -> ServerTarget {
        ServerTarget::from(ServerSettings {
            host: "db.example".to_string(),
            port: 5432,
            username: "app".to_string(),
            password: SecretString::from("x"),
            database_name: "shop".to_string(),
            tls: TlsSettings::default(),
        })
    }

    fn answer(code: &str, message: &str) -> OpenError {
        OpenError::Wire(WireError::Server(Box::new(ServerError {
            severity: "FATAL".to_string(),
            code: code.to_string(),
            message: message.to_string(),
            ..ServerError::default()
        })))
    }

    #[test]
    fn says_what_to_check_for_each_refusal() {
        let failure = |error| describe(&target(), error);
        assert!(matches!(
            failure(answer(
                "28P01",
                "password authentication failed for user \"app\""
            )),
            ConnectFailure::AccessDenied { .. }
        ));
        assert!(matches!(
            failure(answer("28000", "role \"app\" does not exist")),
            ConnectFailure::AccessDenied { .. }
        ));
        assert!(matches!(
            failure(answer(
                "28000",
                "pg_hba.conf rejects connection for host \"172.17.0.1\", user \"app\", database \"shop\", no encryption"
            )),
            ConnectFailure::TlsRequired { .. }
        ));
        assert!(matches!(
            failure(answer(
                "28000",
                "no pg_hba.conf entry for host \"172.17.0.1\", user \"app\", database \"shop\", SSL off"
            )),
            ConnectFailure::TlsRequired { .. }
        ));
        assert!(matches!(
            failure(answer(
                "28000",
                "pg_hba.conf rejects connection for host \"172.17.0.1\", user \"app\", database \"shop\", SSL encryption"
            )),
            ConnectFailure::HostNotAllowed { .. }
        ));
        assert_eq!(
            failure(answer("3D000", "database \"shop\" does not exist")),
            ConnectFailure::UnknownDatabase {
                database: "shop".to_string(),
                address: "db.example:5432".to_string(),
            }
        );
        assert!(matches!(
            failure(answer("42501", "permission denied for database \"shop\"")),
            ConnectFailure::DatabaseAccessDenied { .. }
        ));
        assert!(matches!(
            failure(answer("53300", "sorry, too many clients already")),
            ConnectFailure::ServerRefused { .. }
        ));
        assert_eq!(
            failure(OpenError::TlsUnavailable),
            ConnectFailure::TlsUnavailable {
                address: "db.example:5432".to_string()
            }
        );
        assert!(matches!(
            failure(OpenError::Unsupported("GSSAPI".to_string())),
            ConnectFailure::UnsupportedAuthentication { .. }
        ));
        assert_eq!(
            failure(OpenError::Wire(WireError::Io(io::Error::from(
                io::ErrorKind::ConnectionRefused
            )))),
            ConnectFailure::Refused {
                address: "db.example:5432".to_string()
            }
        );
    }
}
