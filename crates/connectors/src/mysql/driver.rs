//! MySQL and MariaDB as an engine of Prisme: what they can do, and how a
//! session opens on a server (`ServerEngine`, under the driver of the
//! family, `server::ServerDriver`): the connection, within
//! `server::CONNECT_TIMEOUT`, its initialisation queries, then the identity
//! of the server, whose flavor comes from `SELECT VERSION()`.

use std::collections::HashMap;
use std::future::Future;

use mysql_async::prelude::Queryable;
use mysql_async::{Conn, DriverError, OptsBuilder, Row, SslOpts, Value};
use prisme_dialects::Dialect;
use prisme_dialects::write_kinds::kinds_of;
use secrecy::ExposeSecret;

use super::failure;
use super::session::{MysqlSession, first_row};
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, Namespace, NamespaceLevel, OpenOptions,
    ServerRules, ServerSettings, Session, SourceInfo, TlsMode, TlsSettings, UrlTlsValue,
};
use crate::catalog::ObjectKind;
use crate::failure::FailureCause;
use crate::flavor::Flavor;
use crate::server::{
    CLIENT_NAME, ServerDriver, ServerEngine, ServerTarget, SideLink, TextRows, within_timeout,
};
use crate::sql_log;

/// Driver of MySQL and MariaDB, through `mysql_async`.
pub(crate) static DRIVER: MysqlDriver = ServerDriver::new();

/// Driver of MySQL and MariaDB.
pub(crate) type MysqlDriver = ServerDriver<MysqlServer>;

/// MySQL and MariaDB as an engine reached over the network.
pub(crate) struct MysqlServer;

impl ServerEngine for MysqlServer {
    type Link = Conn;
    type Prepared = ();

    const ENGINE: Engine = Engine::Mysql;

    fn capabilities() -> Capabilities {
        capabilities()
    }

    /// The database of the settings, if they name one.
    fn namespace(settings: &ServerSettings) -> Option<Namespace> {
        (!settings.database_name.is_empty()).then(|| Namespace::single(&settings.database_name))
    }

    fn connect(
        target: &ServerTarget,
        _options: &OpenOptions,
    ) -> impl Future<Output = Result<Conn, ConnectorError>> + Send {
        connect(target)
    }

    fn identity(
        connection: &mut Conn,
    ) -> impl Future<Output = Result<SourceInfo, ConnectorError>> + Send {
        server_info(connection)
    }

    async fn prepare(_connection: &mut Conn) -> Result<(), ConnectorError> {
        Ok(())
    }

    fn session(
        connection: Conn,
        target: ServerTarget,
        info: SourceInfo,
        (): (),
    ) -> Box<dyn Session> {
        Box::new(MysqlSession {
            connection,
            target,
            info,
        })
    }
}

/// Statement that puts a connection in read-only mode: the server then
/// refuses the writes of its transactions (`docs/roadmaps/V1.md`, section 2.4).
///
/// The standard statement, known by every version of MySQL and MariaDB. The
/// variable it sets is named `transaction_read_only` in MySQL and from
/// MariaDB 11.1 only, `tx_read_only` before: `SET SESSION
/// transaction_read_only = ON` fails on MariaDB 10.x and 11.0 (error 1193).
const READ_ONLY_STATEMENT: &str = "SET SESSION TRANSACTION READ ONLY";

/// What MySQL and MariaDB can do.
pub(super) fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        shared_mode: false,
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
        server_kinds: Vec::new(),
        foreign_keys: true,
        triggers: true,
        case_sensitive_types: false,
        // The switches of the statements of the catalog in its dialects
        // (`prisme_dialects::write_kinds`, `crates/dialects/write_kinds.yaml`).
        write_kinds: kinds_of(&[Dialect::MySql, Dialect::MariaDb]),
        notices: true,
        rows_estimate: true,
        execution_progress: true,
        files: None,
        // The URLs of MySQL Shell and Connector/J; MariaDB reads its own
        // scheme too.
        server: Some(ServerRules {
            default_port: 3306,
            tls_port: None,
            tls_modes: TlsMode::ALL.to_vec(),
            default_tls_mode: TlsMode::Prefer,
            name_max_bytes: None,
            url_schemes: vec!["mysql".to_string(), "mariadb".to_string()],
            url_tls_parameters: vec!["ssl-mode".to_string()],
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

/// Opens a connection to the server, within `server::CONNECT_TIMEOUT` at
/// most (`server::within_timeout`), named by its attribute `program_name`
/// (`server::CLIENT_NAME`), then runs the target's initialisation queries
/// on it, in order, and the statement of the read-only mode last
/// (`connection_statements`).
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
    let opened = within_timeout(settings, Conn::new(options(ssl_opts(&settings.tls)))).await?;
    // `prefer` goes in clear when the server does not offer TLS.
    let opened = match opened {
        Err(mysql_async::Error::Driver(DriverError::NoClientSslFlagFromServer))
            if settings.tls.mode == TlsMode::Prefer =>
        {
            within_timeout(settings, Conn::new(options(None))).await?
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

impl SideLink for Conn {
    type Error = mysql_async::Error;

    fn open(target: &ServerTarget) -> impl Future<Output = Result<Self, ConnectorError>> + Send {
        connect(target)
    }

    async fn rows(&mut self, sql: &str) -> Result<TextRows, Self::Error> {
        let rows: Vec<Row> = self.query(sql).await?;
        Ok(rows
            .into_iter()
            .map(|row| row.unwrap().into_iter().map(text_of).collect())
            .collect())
    }

    async fn close(self) {
        // The connection is given up: a failure to disconnect changes
        // nothing.
        let _ = self.disconnect().await;
    }
}

/// Text of a value of the text protocol, which sends every value as its
/// bytes; `None` for `NULL`.
fn text_of(value: Value) -> Option<String> {
    match value {
        Value::NULL => None,
        Value::Bytes(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        other => Some(other.as_sql(true)),
    }
}

/// Reads the server's identity on an open connection: its flavor, which
/// `SELECT VERSION()` tells, and the lexical modes of its session.
pub(super) async fn server_info(connection: &mut Conn) -> Result<SourceInfo, ConnectorError> {
    let sql = "SELECT VERSION(), @@SESSION.sql_mode";
    let row: Option<(String, String)> =
        sql_log::traced(sql, connection.query_first(sql), first_row).await?;
    let (version, sql_mode) = row.ok_or(ConnectorError::MissingVersion)?;
    let flavor = detect_flavor(&version);
    Ok(SourceInfo {
        flavor,
        oldest_supported: flavor.oldest_warning(&version),
        version,
        // `ANSI_QUOTES` (directly, or through `ANSI`) makes double quotes
        // delimit identifiers; `NO_BACKSLASH_ESCAPES` makes the backslash an
        // ordinary character in strings.
        dialect_options: DialectOptions {
            ansi_quotes: has_mode(&sql_mode, "ANSI_QUOTES"),
            no_backslash_escapes: has_mode(&sql_mode, "NO_BACKSLASH_ESCAPES"),
        },
        capabilities: capabilities(),
        databases: Vec::new(),
    })
}

/// Does `sql_mode` contain the mode `name`? The server expands the combined
/// modes into their components in `@@sql_mode` (`ANSI` gives `ANSI_QUOTES`,
/// among others).
fn has_mode(sql_mode: &str, name: &str) -> bool {
    sql_mode
        .split(',')
        .any(|mode| mode.trim().eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::api::{Settings, Target};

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
