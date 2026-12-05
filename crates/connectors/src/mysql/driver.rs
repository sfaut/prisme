//! MySQL and MariaDB as an engine of Prisme: what they can do, and how a
//! session opens on a server (`Driver`): the connection, within
//! `CONNECT_TIMEOUT`, its initialisation queries, then the identity of the
//! server, whose flavor comes from `SELECT VERSION()`.

use std::time::Duration;

use futures_util::future::BoxFuture;
use mysql_async::Conn;
use mysql_async::OptsBuilder;
use mysql_async::prelude::Queryable;
use prisme_dialects::classify::WriteKind;
use secrecy::{ExposeSecret, SecretString};

use super::failure::{self, MysqlError};
use super::session::{MysqlSession, first_row};
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Driver, Engine, Namespace, NamespaceLevel,
    OpenOptions, Session, Settings, SourceInfo, Target,
};
use crate::catalog::ObjectKind;
use crate::failure::FailureCause;
use crate::flavor::Flavor;
use crate::sql_log;

/// Maximum delay to open a connection to the server.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Connection settings for a MySQL or MariaDB server.
#[derive(Clone)]
pub struct MysqlTarget {
    /// Host name or IP address of the server.
    pub host: String,
    /// TCP port of the server (usually 3306).
    pub port: u16,
    /// Connection account.
    pub username: String,
    /// Password of the account, never shown in a log.
    pub password: SecretString,
    /// Database selected on connection. Empty string: none.
    pub database_name: String,
    /// Queries run when each connection opens, in order
    /// (`SET NAMES utf8mb4`, `SET SESSION sql_mode = ...`).
    pub init_statements: Vec<String>,
}

/// Identity of a server, obtained on connection; the server and the
/// interface see it as a `SourceInfo` (`driver::source_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// MySQL or MariaDB.
    pub flavor: Flavor,
    /// Raw result of `SELECT VERSION()`, for example `8.1.0` or `11.3.2-MariaDB-1:11.3.2+maria~ubu2204`.
    pub version: String,
    /// Is the `ANSI_QUOTES` mode active on the session (directly, or through
    /// the `ANSI` mode)? Double quotes then delimit identifiers, no longer
    /// strings.
    pub ansi_quotes: bool,
    /// Is the `NO_BACKSLASH_ESCAPES` mode active on the session? The backslash
    /// is then an ordinary character in strings, no longer an escape.
    pub no_backslash_escapes: bool,
    /// Oldest version of the flavor that Prisme supports
    /// (`Flavor::oldest_supported`), only when the server is older: it then
    /// gets a warning. `None` for a supported server.
    pub oldest_supported: Option<String>,
}

pub static DRIVER: MysqlDriver = MysqlDriver;

/// Statement that puts a connection in read-only mode: the server then
/// refuses the writes of its transactions (`docs/V1.md`, section 2.4).
///
/// The standard statement, known by every version of MySQL and MariaDB. The
/// variable it sets is named `transaction_read_only` in MySQL and from
/// MariaDB 11.1 only, `tx_read_only` before: `SET SESSION
/// transaction_read_only = ON` fails on MariaDB 10.x and 11.0 (error 1193).
const READ_ONLY_STATEMENT: &str = "SET SESSION TRANSACTION READ ONLY";

/// Driver of MySQL and MariaDB, through `mysql_async`.
pub struct MysqlDriver;

impl Driver for MysqlDriver {
    fn engine(&self) -> Engine {
        Engine::Mysql
    }

    fn namespace(&self, target: &Target) -> Option<Namespace> {
        match &target.settings {
            Settings::Server(server) => {
                (!server.database_name.is_empty()).then(|| Namespace::single(&server.database_name))
            }
            Settings::Files(_) => None,
        }
    }

    fn capabilities(&self) -> Capabilities {
        capabilities()
    }

    fn probe<'a>(
        &'a self,
        target: &'a Target,
    ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>> {
        Box::pin(async move {
            let target = mysql_target(target, &OpenOptions::default())?;
            let mut connection = connect(&target).await?;
            let info = server_info(&mut connection).await;
            // The identity is read: a failure to disconnect changes nothing.
            let _ = connection.disconnect().await;
            Ok(source_info(info?))
        })
    }

    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
        Box::pin(async move {
            let target = mysql_target(target, &options)?;
            let mut connection = connect(&target).await?;
            let info = match server_info(&mut connection).await {
                Ok(info) => source_info(info),
                Err(error) => {
                    let _ = connection.disconnect().await;
                    return Err(error.into());
                }
            };
            let session = MysqlSession {
                connection,
                target,
                info,
            };
            Ok(Box::new(session) as Box<dyn Session>)
        })
    }
}

/// What MySQL and MariaDB can do.
pub fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        switch_namespace: true,
        attachments: false,
        namespace_levels: vec![NamespaceLevel::Database],
        object_kinds: vec![
            ObjectKind::Table,
            ObjectKind::View,
            ObjectKind::SystemTable,
            ObjectKind::Procedure,
            ObjectKind::Function,
            ObjectKind::Event,
        ],
        // The kinds of the files, of the extensions and of DuckDB's settings
        // belong to the engines in files; the schemas of MySQL (its
        // databases) stay refused for now (`docs/TODO-DUCKDB.md`, decision 24).
        write_kinds: WriteKind::ALL
            .into_iter()
            .filter(|kind| {
                !matches!(
                    kind,
                    WriteKind::Attach
                        | WriteKind::Maintenance
                        | WriteKind::Schemas
                        | WriteKind::FileWrite
                        | WriteKind::Extensions
                        | WriteKind::PersistentSecrets
                        | WriteKind::SecuritySettings
                )
            })
            .collect(),
        notices: true,
        rows_estimate: true,
        execution_progress: true,
        files: None,
        extensions: false,
        session_settings: Vec::new(),
    }
}

/// Identity of a server in its neutral form.
pub fn source_info(info: ServerInfo) -> SourceInfo {
    SourceInfo {
        flavor: info.flavor,
        version: info.version,
        dialect_options: DialectOptions {
            ansi_quotes: info.ansi_quotes,
            no_backslash_escapes: info.no_backslash_escapes,
        },
        oldest_supported: info.oldest_supported,
        capabilities: capabilities(),
        databases: Vec::new(),
    }
}

/// Settings of a connection to the server of `target`, set by `options`:
/// the namespace asked instead of the database of the settings, and the
/// read-only mode after the statements of the target, so that they cannot
/// switch it off.
///
/// # Errors
///
/// Fails for a source held in files.
fn mysql_target(target: &Target, options: &OpenOptions) -> Result<MysqlTarget, ConnectorError> {
    let Settings::Server(server) = &target.settings else {
        return Err(ConnectorError::Unsupported("a source held in files"));
    };
    let mut init_statements = target.init_statements.clone();
    if options.read_only {
        init_statements.push(READ_ONLY_STATEMENT.to_string());
    }
    Ok(MysqlTarget {
        host: server.host.clone(),
        port: server.port,
        username: server.username.clone(),
        password: server.password.clone(),
        database_name: options.namespace.as_ref().map_or_else(
            || server.database_name.clone(),
            |namespace| namespace.name().to_string(),
        ),
        init_statements,
    })
}

/// Deduces the server's flavor from the result of `SELECT VERSION()`.
pub fn detect_flavor(version: &str) -> Flavor {
    if version.to_ascii_lowercase().contains("mariadb") {
        Flavor::MariaDb
    } else {
        Flavor::MySql
    }
}

/// Opens a connection to the server, within `CONNECT_TIMEOUT` at most, then
/// runs the target's initialisation queries on it, in order.
///
/// On failure, the message says what is wrong (server unreachable, access
/// denied, unknown database, initialisation query refused...) and what to
/// check.
pub async fn connect(target: &MysqlTarget) -> Result<Conn, MysqlError> {
    let database_name = Some(target.database_name.as_str()).filter(|name| !name.is_empty());
    let options = OptsBuilder::default()
        .ip_or_hostname(target.host.as_str())
        .tcp_port(target.port)
        .user(Some(target.username.as_str()))
        .pass(Some(target.password.expose_secret()))
        .db_name(database_name);
    let mut connection = match tokio::time::timeout(CONNECT_TIMEOUT, Conn::new(options)).await {
        Ok(Ok(connection)) => connection,
        Ok(Err(error)) => return Err(MysqlError::Connect(failure::describe(target, &error))),
        Err(_) => {
            return Err(MysqlError::Connect(failure::timeout(
                target,
                CONNECT_TIMEOUT,
            )));
        }
    };
    for statement in &target.init_statements {
        let sent = connection.query_drop(statement.as_str());
        if let Err(error) = sql_log::traced(statement, sent, |_| None).await {
            let _ = connection.disconnect().await;
            return Err(MysqlError::Init {
                statement: statement.clone(),
                cause: FailureCause::from(&error),
            });
        }
    }
    Ok(connection)
}

/// Reads the server's identity on an open connection.
pub async fn server_info(connection: &mut Conn) -> Result<ServerInfo, MysqlError> {
    let sql = "SELECT VERSION(), @@SESSION.sql_mode";
    let row: Option<(String, String)> =
        sql_log::traced(sql, connection.query_first(sql), first_row).await?;
    let (version, sql_mode) = row.ok_or(MysqlError::MissingVersion)?;
    let flavor = detect_flavor(&version);
    Ok(ServerInfo {
        flavor,
        ansi_quotes: has_mode(&sql_mode, "ANSI_QUOTES"),
        no_backslash_escapes: has_mode(&sql_mode, "NO_BACKSLASH_ESCAPES"),
        oldest_supported: (!is_supported(flavor, &version))
            .then(|| flavor.oldest_supported().to_string()),
        version,
    })
}

/// Is `version`, as `SELECT VERSION()` gives it, at least the oldest version
/// of `flavor` that Prisme supports?
pub fn is_supported(flavor: Flavor, version: &str) -> bool {
    version_numbers(version) >= version_numbers(flavor.oldest_supported())
}

/// Numbers of a version (`10.11.11-MariaDB` gives `[10, 11, 11]`), to compare
/// two versions; missing numbers count as 0.
fn version_numbers(version: &str) -> [u32; 3] {
    let mut parts = version
        .split(|character: char| !character.is_ascii_digit())
        .take_while(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0));
    [
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ]
}

/// Does `sql_mode` contain the mode `name`? The server expands the combined
/// modes into their components in `@@sql_mode` (`ANSI` gives `ANSI_QUOTES`,
/// among others).
fn has_mode(sql_mode: &str, name: &str) -> bool {
    sql_mode
        .split(',')
        .any(|mode| mode.trim().eq_ignore_ascii_case(name))
}

/// Connects to the server, reads its identity, then disconnects.
pub async fn probe(target: &MysqlTarget) -> Result<ServerInfo, MysqlError> {
    let mut connection = connect(target).await?;
    let info = server_info(&mut connection).await?;
    connection.disconnect().await?;
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ServerSettings;

    #[test]
    fn detects_ansi_quotes_in_sql_mode() {
        assert!(has_mode(
            "REAL_AS_FLOAT,PIPES_AS_CONCAT,ANSI_QUOTES,IGNORE_SPACE,ANSI",
            "ANSI_QUOTES"
        ));
        assert!(has_mode("ANSI_QUOTES", "ANSI_QUOTES"));
        assert!(!has_mode(
            "STRICT_TRANS_TABLES,NO_ENGINE_SUBSTITUTION",
            "ANSI_QUOTES"
        ));
        assert!(!has_mode("", "ANSI_QUOTES"));
    }

    #[test]
    fn detects_no_backslash_escapes_in_sql_mode() {
        assert!(has_mode(
            "STRICT_TRANS_TABLES,NO_BACKSLASH_ESCAPES",
            "NO_BACKSLASH_ESCAPES"
        ));
        assert!(!has_mode(
            "STRICT_TRANS_TABLES,NO_ENGINE_SUBSTITUTION",
            "NO_BACKSLASH_ESCAPES"
        ));
    }

    #[test]
    fn detects_mariadb() {
        assert_eq!(
            detect_flavor("11.3.2-MariaDB-1:11.3.2+maria~ubu2204"),
            Flavor::MariaDb
        );
        assert_eq!(detect_flavor("10.6.18-mariadb-log"), Flavor::MariaDb);
    }

    #[test]
    fn detects_mysql() {
        assert_eq!(detect_flavor("8.1.0"), Flavor::MySql);
        assert_eq!(detect_flavor("5.7.44-log"), Flavor::MySql);
    }

    #[test]
    fn supports_the_versions_from_the_oldest_supported_one() {
        assert!(is_supported(Flavor::MySql, "8.0.11"));
        assert!(is_supported(Flavor::MySql, "8.4.11-log"));
        assert!(!is_supported(Flavor::MySql, "8.0.4-rc"));
        assert!(!is_supported(Flavor::MySql, "5.7.44"));
        assert!(is_supported(
            Flavor::MariaDb,
            "10.6.3-MariaDB-1:10.6.3+maria~focal"
        ));
        assert!(is_supported(Flavor::MariaDb, "11.4.2-MariaDB"));
        assert!(!is_supported(Flavor::MariaDb, "10.6.2-MariaDB"));
        assert!(!is_supported(Flavor::MariaDb, "10.5.29-MariaDB"));
    }

    fn target() -> Target {
        Target {
            engine: Engine::Mysql,
            settings: Settings::Server(ServerSettings {
                host: "localhost".to_string(),
                port: 3306,
                username: "app".to_string(),
                password: SecretString::from(""),
                database_name: "shop".to_string(),
            }),
            init_statements: vec!["SET NAMES utf8mb4".to_string()],
        }
    }

    #[test]
    fn read_only_comes_last_and_only_when_asked() {
        let read_only = OpenOptions {
            read_only: true,
            ..OpenOptions::default()
        };
        assert_eq!(
            mysql_target(&target(), &read_only).unwrap().init_statements,
            ["SET NAMES utf8mb4", READ_ONLY_STATEMENT]
        );
        assert_eq!(
            mysql_target(&target(), &OpenOptions::default())
                .unwrap()
                .init_statements,
            ["SET NAMES utf8mb4"]
        );
    }

    #[test]
    fn opens_on_the_namespace_asked_or_on_the_database_of_the_settings() {
        let elsewhere = OpenOptions {
            namespace: Some(Namespace::single("xlist")),
            ..OpenOptions::default()
        };
        assert_eq!(
            mysql_target(&target(), &elsewhere).unwrap().database_name,
            "xlist"
        );
        assert_eq!(
            mysql_target(&target(), &OpenOptions::default())
                .unwrap()
                .database_name,
            "shop"
        );
    }
}
