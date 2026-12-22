//! The engines reached over the network (MySQL and MariaDB, PostgreSQL, ClickHouse):
//! what their connectors share, whatever their protocol. The settings of a
//! connection to a server (`ServerTarget`), the delay to open it
//! (`CONNECT_TIMEOUT`, `within_timeout`), the failures of the network sorted
//! into their neutral form (`ConnectFailure`), for the user to know what to
//! check; the driver written once over what each engine gives
//! (`ServerEngine`, `ServerDriver`), and the connection a connector opens
//! beside a session (`SideConnection`, over the `SideLink` of its engine).
//!
//! The pendant of `files`, for the engines held in files. An engine opens
//! its connections with its own library or client, and reads its rows with
//! its own protocol.

use std::future::Future;
use std::io;
use std::time::Duration;

use crate::api::{ConnectorError, Namespace, OpenOptions, ServerSettings, Settings, Target};
use crate::failure::{ConnectFailure, FailureCause};

mod driver;
mod side;

pub(crate) use driver::{ServerDriver, ServerEngine};
pub(crate) use side::{SideConnection, SideLink, TextRows};

/// Maximum delay to open a connection to a server.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Name of Prisme on the servers it connects to, so that their lists of
/// sessions name it: the `program_name` of MySQL and MariaDB, the
/// `application_name` of PostgreSQL, the `http_user_agent` of ClickHouse.
pub const CLIENT_NAME: &str = "Prisme";

/// Settings of the connections of a session to a server: those of its
/// source, with the namespace asked, its initialisation statements, and its
/// read-only mode.
#[derive(Clone)]
pub struct ServerTarget {
    /// Server and account, as the source keeps them.
    pub settings: ServerSettings,
    /// Namespace each connection opens on, whole, from its outermost level:
    /// the one asked (`OpenOptions::namespace`), else the database of the
    /// settings; empty, none. The database of a server is its first level
    /// (`ServerTarget::database`), the schema its second one for an engine
    /// that has schemas.
    pub namespace: Namespace,
    /// Statements run when each connection opens, in order
    /// (`SET NAMES utf8mb4`, `SET SESSION sql_mode = ...`).
    pub init_statements: Vec<String>,
    /// Does each connection refuse the writes, set by its engine after the
    /// initialisation statements, so that they cannot switch it off?
    pub read_only: bool,
}

impl ServerTarget {
    /// Settings of the connections to the server of `target`, set by
    /// `options`: the namespace asked instead of the database of the
    /// settings, and the read-only mode.
    ///
    /// # Errors
    ///
    /// Fails for a source held in files.
    pub fn of(target: &Target, options: &OpenOptions) -> Result<Self, ConnectorError> {
        let Settings::Server(server) = &target.settings else {
            return Err(ConnectorError::Unsupported("a source held in files"));
        };
        Ok(Self {
            namespace: options
                .namespace
                .clone()
                .unwrap_or_else(|| settings_namespace(server)),
            settings: server.clone(),
            init_statements: target.init_statements.clone(),
            read_only: options.read_only,
        })
    }

    /// Database each connection opens on, the first level of its
    /// namespace; `None`, none.
    pub fn database(&self) -> Option<&str> {
        self.namespace.0.first().map(String::as_str)
    }

    /// Connections to the same server, on the same namespace, without the
    /// initialisation statements nor the read-only mode: those that a
    /// connector opens beside a session, to stop its statement or to read
    /// its progress.
    pub fn bare(&self) -> Self {
        Self {
            settings: self.settings.clone(),
            namespace: self.namespace.clone(),
            init_statements: Vec::new(),
            read_only: false,
        }
    }
}

/// Namespace of the database of `settings`, empty when they name none.
fn settings_namespace(settings: &ServerSettings) -> Namespace {
    if settings.database_name.is_empty() {
        Namespace::default()
    } else {
        Namespace::single(&settings.database_name)
    }
}

impl From<ServerSettings> for ServerTarget {
    /// Connections to the server of `settings`, on their database, without
    /// initialisation statements, open to the writes.
    fn from(settings: ServerSettings) -> Self {
        Self {
            namespace: settings_namespace(&settings),
            settings,
            init_statements: Vec::new(),
            read_only: false,
        }
    }
}

impl ServerSettings {
    /// Address of the server, as `host:port`.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Failure when the server of `settings` does not answer within `timeout`.
pub fn timeout(settings: &ServerSettings, timeout: Duration) -> ConnectFailure {
    ConnectFailure::Timeout {
        address: settings.address(),
        seconds: timeout.as_secs(),
    }
}

/// What `opening` gives, the opening of a connection to the server of
/// `settings`, if it ends within `CONNECT_TIMEOUT`.
///
/// # Errors
///
/// `Connect` with `ConnectFailure::Timeout` past that delay.
pub async fn within_timeout<T>(
    settings: &ServerSettings,
    opening: impl Future<Output = T>,
) -> Result<T, ConnectorError> {
    tokio::time::timeout(CONNECT_TIMEOUT, opening)
        .await
        .map_err(|_| ConnectorError::Connect(timeout(settings, CONNECT_TIMEOUT)))
}

/// Failure of a connection to the server of `settings`, from the error of
/// the network `error`: refused, unreachable, or another one, explained by
/// `cause`.
pub fn network_failure(
    settings: &ServerSettings,
    error: &io::Error,
    cause: FailureCause,
) -> ConnectFailure {
    let address = settings.address();
    match error.kind() {
        io::ErrorKind::ConnectionRefused => ConnectFailure::Refused { address },
        io::ErrorKind::TimedOut
        | io::ErrorKind::HostUnreachable
        | io::ErrorKind::NetworkUnreachable => ConnectFailure::Unreachable { address },
        _ => ConnectFailure::Other { address, cause },
    }
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::api::TlsSettings;

    fn settings() -> ServerSettings {
        ServerSettings {
            host: "192.168.0.4".to_string(),
            port: 3307,
            username: "root".to_string(),
            password: SecretString::from("x"),
            database_name: "shop".to_string(),
            tls: TlsSettings::default(),
        }
    }

    #[test]
    fn sorts_the_failures_of_the_network() {
        let cause = || FailureCause::System {
            message: "os error".to_string(),
        };
        let failure = |kind| network_failure(&settings(), &io::Error::from(kind), cause());
        let address = "192.168.0.4:3307".to_string();
        assert_eq!(
            failure(io::ErrorKind::ConnectionRefused),
            ConnectFailure::Refused {
                address: address.clone()
            }
        );
        assert_eq!(
            failure(io::ErrorKind::TimedOut),
            ConnectFailure::Unreachable {
                address: address.clone()
            }
        );
        assert_eq!(
            failure(io::ErrorKind::BrokenPipe),
            ConnectFailure::Other {
                address,
                cause: cause()
            }
        );
    }

    #[test]
    fn opens_on_the_namespace_asked() {
        let target = Target {
            engine: crate::api::Engine::Mysql,
            settings: Settings::Server(settings()),
            init_statements: vec!["SET NAMES utf8mb4".to_string()],
        };
        let opened = ServerTarget::of(&target, &OpenOptions::default()).unwrap();
        assert_eq!(opened.database(), Some("shop"));
        assert_eq!(opened.init_statements, ["SET NAMES utf8mb4"]);
        assert!(!opened.read_only);

        let path = Namespace(vec!["sales".to_string(), "public".to_string()]);
        let options = OpenOptions {
            namespace: Some(path.clone()),
            read_only: true,
            ..OpenOptions::default()
        };
        let opened = ServerTarget::of(&target, &options).unwrap();
        assert_eq!(opened.namespace, path);
        assert_eq!(opened.database(), Some("sales"));
        assert_eq!(opened.settings.database_name, "shop");
        assert!(opened.read_only);

        let bare = opened.bare();
        assert_eq!(bare.namespace, path);
        assert!(bare.init_statements.is_empty());
        assert!(!bare.read_only);
    }

    #[test]
    fn opens_on_no_database_when_the_settings_name_none() {
        let mut settings = settings();
        settings.database_name.clear();
        assert_eq!(ServerTarget::from(settings).database(), None);
    }
}
