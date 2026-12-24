//! Errors of the ClickHouse connector, in the neutral form of
//! `ConnectorError`: why a connection could not open, said by what to
//! check, and the exceptions of the server on an open session, with their
//! code named (`FailureCause::Engine`).
//!
//! Measured on five versions (`docs/reference/SQL-COMPARISON.md`, section 9,
//! "Connections: TLS and accounts"): a wrong password, an unknown account, a
//! host refused and an expired account get the same answer, 516; an unknown
//! database, 81. TLS has its own port: a connection over TLS to the port in
//! clear reads an answer that is not TLS.

use super::http::{HttpError, SettingsError};
use crate::api::ConnectorError;
use crate::failure::{ConnectFailure, DriverError, FailureCause};
use crate::server::{self, CONNECT_TIMEOUT, ServerTarget};
use crate::tls;

/// Code of a database that does not exist (`UNKNOWN_DATABASE`).
const UNKNOWN_DATABASE: u32 = 81;

/// Codes of a refused account: `UNKNOWN_USER`, `WRONG_PASSWORD`,
/// `REQUIRED_PASSWORD`, and `AUTHENTICATION_FAILED`, which the server
/// answers in their place.
const REFUSED_ACCOUNT: [u32; 4] = [192, 193, 194, 516];

/// Failure of settings that make no client for the server of `target`.
pub(super) fn unusable(target: &ServerTarget, error: &SettingsError) -> ConnectFailure {
    let address = target.settings.address();
    let cause = FailureCause::Driver {
        message: error.to_string(),
    };
    match error {
        SettingsError::Authority(_) => ConnectFailure::TlsCertificate { address, cause },
        SettingsError::Unusable(_) | SettingsError::Library(_) => {
            ConnectFailure::Other { address, cause }
        }
    }
}

/// Failure of a connection to the server of `target`.
pub(super) fn describe(target: &ServerTarget, error: &HttpError) -> ConnectFailure {
    let settings = &target.settings;
    let address = settings.address();
    let cause = error.cause();
    match error {
        HttpError::Server(exception) if exception.code == UNKNOWN_DATABASE => {
            ConnectFailure::UnknownDatabase {
                database: target.database().unwrap_or_default().to_string(),
                address,
            }
        }
        HttpError::Server(exception) if REFUSED_ACCOUNT.contains(&exception.code) => {
            ConnectFailure::AccessDenied {
                username: settings.username.clone(),
                cause,
            }
        }
        HttpError::Server(_) | HttpError::Refused { .. } => {
            ConnectFailure::ServerRefused { address, cause }
        }
        HttpError::Network(network) if network.is_timeout() => {
            server::timeout(settings, CONNECT_TIMEOUT)
        }
        HttpError::Network(_) => match error.io() {
            Some(io) => match tls::refused_certificate(io) {
                Some(refusal) => ConnectFailure::TlsCertificate {
                    address,
                    cause: FailureCause::Driver {
                        message: refusal.to_string(),
                    },
                },
                None if tls::not_tls(io) => ConnectFailure::TlsUnavailable { address },
                None => server::network_failure(settings, io, cause),
            },
            None => ConnectFailure::Other { address, cause },
        },
        HttpError::Ended => ConnectFailure::Other { address, cause },
    }
}

impl From<HttpError> for ConnectorError {
    /// A failure on an open session: failed statement, lost connection...
    fn from(error: HttpError) -> Self {
        Self::Query(error.cause())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clickhouse::http::Exception;
    use crate::failure::EngineAnswer;

    fn answer(code: u32, name: &str) -> HttpError {
        HttpError::Server(Box::new(Exception {
            code,
            name: name.to_string(),
            message: "message".to_string(),
            position: None,
        }))
    }

    #[test]
    fn says_what_to_check_for_each_refusal() {
        let target = crate::server::ServerTarget::from(crate::api::ServerSettings {
            host: "db.example".to_string(),
            port: 8123,
            username: "app".to_string(),
            password: secrecy::SecretString::from("x"),
            database_name: "shop".to_string(),
            tls: tls::TlsSettings::default(),
        });
        assert_eq!(
            describe(&target, &answer(81, "UNKNOWN_DATABASE")),
            ConnectFailure::UnknownDatabase {
                database: "shop".to_string(),
                address: "db.example:8123".to_string(),
            }
        );
        assert!(matches!(
            describe(&target, &answer(516, "AUTHENTICATION_FAILED")),
            ConnectFailure::AccessDenied { .. }
        ));
        let port = HttpError::Refused {
            status: 400,
            text: "You must use port 8123 for HTTP".to_string(),
        };
        assert!(matches!(
            describe(&target, &port),
            ConnectFailure::ServerRefused { .. }
        ));
    }

    #[test]
    fn names_the_code_of_an_exception() {
        let ConnectorError::Query(FailureCause::Engine(told)) =
            ConnectorError::from(answer(60, "UNKNOWN_TABLE"))
        else {
            panic!("an answer of the engine");
        };
        let EngineAnswer { code, name, .. } = *told;
        assert_eq!((code.as_str(), name.as_str()), ("60", "UNKNOWN_TABLE"));
    }
}
