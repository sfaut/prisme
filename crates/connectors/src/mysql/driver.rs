//! MySQL and MariaDB as an engine of Prisme: what they can do, and how a
//! session opens on a server (`Driver`): the connection, within
//! `server::CONNECT_TIMEOUT`, its initialisation queries, then the identity
//! of the server, whose flavor comes from `SELECT VERSION()`.

use std::collections::HashMap;
use std::path::Path;

use futures_util::future::BoxFuture;
use mysql_async::Conn;
use mysql_async::prelude::Queryable;
use mysql_async::{DriverError, OptsBuilder, SslOpts};
use prisme_dialects::classify::WriteKind;
use secrecy::ExposeSecret;

use super::failure;
use super::session::{MysqlSession, first_row};
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Driver, Engine, FileFormat, Namespace,
    NamespaceLevel, OpenOptions, ServerRules, Session, Settings, SourceInfo, Target, TlsMode,
    TlsSettings, UrlTlsValue,
};
use crate::catalog::ObjectKind;
use crate::failure::FailureCause;
use crate::flavor::Flavor;
use crate::server::{self, CLIENT_NAME, CONNECT_TIMEOUT, ServerTarget};
use crate::sql_log;

/// Identity of a server, obtained on connection; the server and the
/// interface see it as a `SourceInfo` (`driver::source_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ServerInfo {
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

    fn file_reading(
        &self,
        _path: &Path,
        _format: FileFormat,
    ) -> Result<Vec<String>, ConnectorError> {
        Err(ConnectorError::Unsupported(
            "the reading of a file, on an engine that reads none,",
        ))
    }

    fn probe<'a>(
        &'a self,
        target: &'a Target,
    ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>> {
        Box::pin(async move {
            let target = ServerTarget::of(target, &OpenOptions::default())?;
            Ok(source_info(probe(&target).await?))
        })
    }

    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
        Box::pin(async move {
            let target = ServerTarget::of(target, &options)?;
            let mut connection = connect(&target).await?;
            let info = match server_info(&mut connection).await {
                Ok(info) => source_info(info),
                Err(error) => {
                    let _ = connection.disconnect().await;
                    return Err(error);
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
pub(super) fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        switch_namespace: true,
        reopened_levels: 0,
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
        object_depths: vec![1],
        // ATTACH, the secrets and DuckDB's settings belong to the engines in
        // files; the schemas are the databases. A trigger is not changed in
        // place, and a replica is configured, never created
        // (`mysql/classify.rs` in the dialects).
        write_kinds: WriteKind::ALL
            .into_iter()
            .filter(|kind| {
                !matches!(
                    kind,
                    WriteKind::Attach
                        | WriteKind::PersistentSecrets
                        | WriteKind::SecuritySettings
                        | WriteKind::AlterTrigger
                        | WriteKind::CreateReplication
                )
            })
            .collect(),
        notices: true,
        rows_estimate: true,
        execution_progress: true,
        files: None,
        // The URLs of MySQL Shell and Connector/J; MariaDB reads its own
        // scheme too.
        server: Some(ServerRules {
            default_port: 3306,
            name_max_bytes: None,
            url_schemes: vec!["mysql".to_string(), "mariadb".to_string()],
            url_tls_parameter: "ssl-mode".to_string(),
            url_tls_values: UrlTlsValue::of_modes([
                "DISABLED",
                "PREFERRED",
                "REQUIRED",
                "VERIFY_CA",
                "VERIFY_IDENTITY",
            ]),
        }),
        extensions: false,
        session_settings: Vec::new(),
    }
}

/// Identity of a server in its neutral form.
pub(super) fn source_info(info: ServerInfo) -> SourceInfo {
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

/// Statements run when a connection of `target` opens: those of the
/// target, then the statement of the read-only mode, so that they cannot
/// switch it off.
fn connection_statements(target: &ServerTarget) -> impl Iterator<Item = &str> {
    let read_only = target.read_only.then_some(READ_ONLY_STATEMENT);
    target
        .init_statements
        .iter()
        .map(String::as_str)
        .chain(read_only)
}

/// Deduces the server's flavor from the result of `SELECT VERSION()`.
pub(super) fn detect_flavor(version: &str) -> Flavor {
    if version.to_ascii_lowercase().contains("mariadb") {
        Flavor::MariaDb
    } else {
        Flavor::MySql
    }
}

/// TLS options of the driver for the settings `tls`: none to go in clear;
/// for the modes that do not check the server, any certificate; for the
/// others, the certificates of authority of the settings in place of those
/// known to the driver (webpki-roots), and with `verify-ca` any name.
fn ssl_opts(tls: &TlsSettings) -> Option<SslOpts> {
    let opts = SslOpts::default();
    let opts = match tls.mode {
        TlsMode::Disable => return None,
        TlsMode::Prefer | TlsMode::Require => opts.with_danger_accept_invalid_certs(true),
        TlsMode::VerifyCa => opts.with_danger_skip_domain_validation(true),
        TlsMode::VerifyFull => opts,
    };
    if tls.authority.is_empty() {
        return Some(opts);
    }
    Some(
        opts.with_root_certs(vec![tls.authority.as_bytes().to_vec().into()])
            .with_disable_built_in_roots(true),
    )
}

/// Opens a connection to the server, within `CONNECT_TIMEOUT` at most, named
/// by its attribute `program_name` (`server::CLIENT_NAME`), then runs the
/// target's initialisation queries on it, in order, and the
/// statement of the read-only mode last (`connection_statements`).
///
/// On failure, the message says what is wrong (server unreachable, access
/// denied, unknown database, initialisation query refused...) and what to
/// check.
pub(crate) async fn connect(target: &ServerTarget) -> Result<Conn, ConnectorError> {
    let settings = &target.settings;
    let options = |tls: Option<SslOpts>| {
        OptsBuilder::default()
            .ip_or_hostname(settings.host.as_str())
            .tcp_port(settings.port)
            .user(Some(settings.username.as_str()))
            .pass(Some(settings.password.expose_secret()))
            .db_name(target.database())
            .connect_attributes(HashMap::from([(
                "program_name".to_string(),
                CLIENT_NAME.to_string(),
            )]))
            .ssl_opts(tls)
    };
    let timeout = || ConnectorError::Connect(server::timeout(settings, CONNECT_TIMEOUT));
    let opened = tokio::time::timeout(CONNECT_TIMEOUT, Conn::new(options(ssl_opts(&settings.tls))))
        .await
        .map_err(|_| timeout())?;
    // `prefer` goes in clear when the server does not offer TLS.
    let opened = match opened {
        Err(mysql_async::Error::Driver(DriverError::NoClientSslFlagFromServer))
            if settings.tls.mode == TlsMode::Prefer =>
        {
            tokio::time::timeout(CONNECT_TIMEOUT, Conn::new(options(None)))
                .await
                .map_err(|_| timeout())?
        }
        opened => opened,
    };
    let mut connection =
        opened.map_err(|error| ConnectorError::Connect(failure::describe(target, &error)))?;
    for statement in connection_statements(target) {
        let sent = connection.query_drop(statement);
        if let Err(error) = sql_log::traced(statement, sent, |_| None).await {
            let _ = connection.disconnect().await;
            return Err(ConnectorError::Init {
                statement: statement.to_string(),
                cause: FailureCause::from(&error),
            });
        }
    }
    Ok(connection)
}

/// Reads the server's identity on an open connection.
pub(super) async fn server_info(connection: &mut Conn) -> Result<ServerInfo, ConnectorError> {
    let sql = "SELECT VERSION(), @@SESSION.sql_mode";
    let row: Option<(String, String)> =
        sql_log::traced(sql, connection.query_first(sql), first_row).await?;
    let (version, sql_mode) = row.ok_or(ConnectorError::MissingVersion)?;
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
pub(super) fn is_supported(flavor: Flavor, version: &str) -> bool {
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

/// Connects to the server, reads its identity, then disconnects; once the
/// identity is read, a failure to disconnect changes nothing.
pub(super) async fn probe(target: &ServerTarget) -> Result<ServerInfo, ConnectorError> {
    let mut connection = connect(target).await?;
    let info = server_info(&mut connection).await;
    let _ = connection.disconnect().await;
    info
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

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
                tls: TlsSettings::default(),
            }),
            init_statements: vec!["SET NAMES utf8mb4".to_string()],
        }
    }

    #[test]
    fn read_only_comes_last_and_only_when_asked() {
        let statements = |options| {
            let target = ServerTarget::of(&target(), &options).unwrap();
            connection_statements(&target)
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let read_only = OpenOptions {
            read_only: true,
            ..OpenOptions::default()
        };
        assert_eq!(
            statements(read_only),
            ["SET NAMES utf8mb4", READ_ONLY_STATEMENT]
        );
        assert_eq!(statements(OpenOptions::default()), ["SET NAMES utf8mb4"]);
    }
}
