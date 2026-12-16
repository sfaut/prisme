//! PostgreSQL as an engine of Prisme: what it can do, and how a session
//! opens on a server (`Driver`): the connection, within
//! `server::CONNECT_TIMEOUT`, on the database of its namespace
//! (`docs/ROADMAP-POSTGRESQL.md`, decision 8), then its initialisation
//! statements, the schema of its namespace, its time zone and its
//! read-only mode, then the identity of the server and the types of the
//! database (`values::TYPES_QUERY`).

use std::path::Path;

use futures_util::future::BoxFuture;
use prisme_dialects::classify::WriteKind;

use super::failure;
use super::session::PostgresqlSession;
use super::values::{TYPES_QUERY, Types};
use super::wire::Wire;
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Driver, Engine, FileFormat, Namespace,
    NamespaceLevel, OpenOptions, ServerRules, Session, Settings, SourceInfo, Target, UrlTlsValue,
    ZonedText,
};
use crate::catalog::ObjectKind;
use crate::flavor::Flavor;
use crate::quoting::{literal, quoted_name};
use crate::server::{self, CONNECT_TIMEOUT, ServerTarget};
use crate::sql_log;

pub static DRIVER: PostgresqlDriver = PostgresqlDriver;

/// Statement that puts a connection in read-only mode: its transactions
/// then refuse the writes, temporary tables and `nextval()` included
/// (`docs/ROADMAP-POSTGRESQL.md`, decisions 23 and 33).
const READ_ONLY_STATEMENT: &str = "SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY";

/// Query of the digits of the currency of the session, after its point
/// (`docs/ROADMAP-POSTGRESQL.md`, decision 32).
const MONEY_SCALE_QUERY: &str = "SELECT scale(1::money::numeric)";

/// Schema a namespace of a settings without one opens on: the first of the
/// default `search_path` (`"$user", public`) that exists in a new database.
pub(super) const DEFAULT_SCHEMA: &str = "public";

/// Driver of PostgreSQL, through Prisme's client of its protocol
/// (`wire.rs`).
pub struct PostgresqlDriver;

impl Driver for PostgresqlDriver {
    fn engine(&self) -> Engine {
        Engine::Postgresql
    }

    /// The database of the settings, else that of the account, as the
    /// server takes it; and its schema `public`.
    fn namespace(&self, target: &Target) -> Option<Namespace> {
        match &target.settings {
            Settings::Server(server) => {
                let database = if server.database_name.is_empty() {
                    &server.username
                } else {
                    &server.database_name
                };
                Some(Namespace(vec![
                    database.clone(),
                    DEFAULT_SCHEMA.to_string(),
                ]))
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
            let mut wire = connect(&target, &[]).await?;
            let info = server_info(&mut wire).await;
            wire.close().await;
            Ok(info?.0)
        })
    }

    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
        Box::pin(async move {
            let target = ServerTarget::of(target, &options)?;
            let mut wire = connect(&target, &session_statements(&options)).await?;
            let opened = async {
                let (info, money_scale) = server_info(&mut wire).await?;
                let mut types = Types::default();
                types.add(rows(&mut wire, TYPES_QUERY).await?);
                Ok::<_, ConnectorError>((info, money_scale, types))
            };
            let (info, money_scale, types) = match opened.await {
                Ok(opened) => opened,
                Err(error) => {
                    wire.close().await;
                    return Err(error);
                }
            };
            Ok(Box::new(PostgresqlSession::new(
                wire,
                target,
                info,
                money_scale,
                types,
            )) as Box<dyn Session>)
        })
    }
}

/// What PostgreSQL can do.
pub(super) fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        switch_namespace: true,
        // The database is bound to the connection.
        reopened_levels: 1,
        attachments: false,
        namespace_levels: vec![NamespaceLevel::Database, NamespaceLevel::Schema],
        object_kinds: OBJECT_KINDS.to_vec(),
        object_depths: vec![0, 1, 2],
        // ATTACH, the secrets and DuckDB's settings belong to the engines in
        // files; PostgreSQL has no events nor `RENAME TABLE` (a table is
        // renamed by `ALTER TABLE`), and ends a session or stops the server
        // through functions, never through statements of their own.
        write_kinds: WriteKind::ALL
            .into_iter()
            .filter(|kind| {
                !matches!(
                    kind,
                    WriteKind::RenameTable
                        | WriteKind::RenameTemporaryTable
                        | WriteKind::Attach
                        | WriteKind::PersistentSecrets
                        | WriteKind::SecuritySettings
                        | WriteKind::CreateEvent
                        | WriteKind::AlterEvent
                        | WriteKind::DropEvent
                        | WriteKind::Sessions
                        | WriteKind::ServerControl
                )
            })
            .collect(),
        notices: true,
        rows_estimate: true,
        // `pg_stat_progress_*`: step 7 of docs/ROADMAP-POSTGRESQL.md.
        execution_progress: false,
        files: None,
        // The server cuts a longer name of a database or of an account
        // without an error (`ProcessStartupPacket`, `backend_startup.c`).
        // `allow` of libpq, in clear first, has no mode of Prisme.
        server: Some(ServerRules {
            default_port: 5432,
            name_max_bytes: Some(63),
            url_schemes: vec!["postgresql".to_string()],
            url_tls_parameter: "sslmode".to_string(),
            url_tls_values: UrlTlsValue::of_modes([
                "disable",
                "prefer",
                "require",
                "verify-ca",
                "verify-full",
            ]),
        }),
        extensions: true,
        session_settings: Vec::new(),
    }
}

/// Kinds of objects of PostgreSQL, by level, in the order of the interface
/// (`docs/ROADMAP-POSTGRESQL.md`, decision 18): the server, a database, a
/// schema.
const OBJECT_KINDS: [ObjectKind; 33] = [
    ObjectKind::Database,
    ObjectKind::Role,
    ObjectKind::Tablespace,
    ObjectKind::Extension,
    ObjectKind::EventTrigger,
    ObjectKind::Publication,
    ObjectKind::Subscription,
    ObjectKind::ForeignDataWrapper,
    ObjectKind::ForeignServer,
    ObjectKind::UserMapping,
    ObjectKind::Language,
    ObjectKind::Cast,
    ObjectKind::Table,
    ObjectKind::PartitionedTable,
    ObjectKind::View,
    ObjectKind::MaterializedView,
    ObjectKind::ForeignTable,
    ObjectKind::Sequence,
    ObjectKind::Function,
    ObjectKind::Procedure,
    ObjectKind::Aggregate,
    ObjectKind::WindowFunction,
    ObjectKind::Type,
    ObjectKind::Collation,
    ObjectKind::Operator,
    ObjectKind::OperatorClass,
    ObjectKind::OperatorFamily,
    ObjectKind::Statistics,
    ObjectKind::TextSearchConfiguration,
    ObjectKind::TextSearchDictionary,
    ObjectKind::TextSearchParser,
    ObjectKind::TextSearchTemplate,
    ObjectKind::Conversion,
];

/// Statements of the options of a session, run after the initialisation
/// statements of its target: its time zone (`docs/ROADMAP-DUCKDB.md`,
/// decision 41, through `SET TimeZone`), UTC when its timestamps with a
/// time zone are written in UTC; none, that of the server.
fn session_statements(options: &OpenOptions) -> Vec<String> {
    let zone = match options.zoned_text {
        ZonedText::Utc => Some("UTC"),
        ZonedText::Session => options.time_zone.as_deref(),
    };
    zone.map(|zone| format!("SET TimeZone = {}", literal(zone)))
        .into_iter()
        .collect()
}

/// Statements run when a connection of `target` opens: those of the
/// target, the schema of its namespace, those of the options of the
/// session (`session`), then the statement of the read-only mode, so that
/// none of them switches it off.
fn connection_statements(target: &ServerTarget, session: &[String]) -> Vec<String> {
    let schema = target.namespace.0.get(1).map(|schema| search_path(schema));
    let read_only = target.read_only.then(|| READ_ONLY_STATEMENT.to_string());
    target
        .init_statements
        .iter()
        .cloned()
        .chain(schema)
        .chain(session.iter().cloned())
        .chain(read_only)
        .collect()
}

/// Statement that makes `schema` the current one, `public` after it
/// (`docs/ROADMAP-POSTGRESQL.md`, decision 10).
pub(super) fn search_path(schema: &str) -> String {
    if schema == DEFAULT_SCHEMA {
        format!("SET search_path TO {}", quoted_name(schema))
    } else {
        format!(
            "SET search_path TO {}, {}",
            quoted_name(schema),
            quoted_name(DEFAULT_SCHEMA)
        )
    }
}

/// Opens a connection to the server of `target`, within `CONNECT_TIMEOUT`
/// at most, on the database of its namespace, then runs its statements
/// (`connection_statements`), in order.
///
/// On failure, the message says what is wrong (server unreachable, access
/// denied, unknown database, TLS required, initialisation statement
/// refused...) and what to check.
pub(super) async fn connect(
    target: &ServerTarget,
    session: &[String],
) -> Result<Wire, ConnectorError> {
    let settings = &target.settings;
    let opened = tokio::time::timeout(CONNECT_TIMEOUT, Wire::open(settings, target.database()))
        .await
        .map_err(|_| ConnectorError::Connect(server::timeout(settings, CONNECT_TIMEOUT)))?;
    let mut wire =
        opened.map_err(|error| ConnectorError::Connect(failure::describe(target, error)))?;
    for statement in connection_statements(target, session) {
        let run = wire.query(&statement);
        if let Err(error) = sql_log::traced(&statement, run, |_| None).await {
            wire.close().await;
            return Err(ConnectorError::Init {
                statement,
                cause: error.cause(),
            });
        }
    }
    Ok(wire)
}

/// Runs `sql`, a query of Prisme, traced, and reads its rows.
pub(super) async fn rows(
    wire: &mut Wire,
    sql: &str,
) -> Result<Vec<Vec<Option<String>>>, ConnectorError> {
    let query = wire.query(sql);
    Ok(sql_log::traced(sql, query, |rows: &Vec<_>| Some(rows.len() as u64)).await?)
}

/// Identity of the server on an open connection, and the digits of the
/// currency of its session: its version as it reports it at connection
/// (`server_version`), the lexical settings of its strings.
pub(super) async fn server_info(wire: &mut Wire) -> Result<(SourceInfo, usize), ConnectorError> {
    let version = wire
        .parameters
        .get("server_version")
        .cloned()
        .ok_or(ConnectorError::MissingVersion)?;
    let standard_strings = wire
        .parameters
        .get("standard_conforming_strings")
        .is_none_or(|value| value == "on");
    let scale = rows(wire, MONEY_SCALE_QUERY)
        .await?
        .first()
        .and_then(|row| row.first().cloned().flatten())
        .and_then(|scale| scale.parse().ok())
        .unwrap_or(2);
    let flavor = Flavor::Postgresql;
    let info = SourceInfo {
        flavor,
        oldest_supported: (!is_supported(&version)).then(|| flavor.oldest_supported().to_string()),
        version,
        dialect_options: DialectOptions {
            ansi_quotes: true,
            no_backslash_escapes: standard_strings,
        },
        capabilities: capabilities(),
        databases: Vec::new(),
    };
    Ok((info, scale))
}

/// Is `version`, as the server reports it (`12.22`, `19.0 (Debian
/// 19.0-1.pgdg13+1)`), at least the oldest version Prisme supports?
pub(super) fn is_supported(version: &str) -> bool {
    version_numbers(version) >= version_numbers(Flavor::Postgresql.oldest_supported())
}

/// Numbers of a version (`12.22` gives `[12, 22]`), to compare two
/// versions; missing numbers count as 0.
pub(super) fn version_numbers(version: &str) -> [u32; 2] {
    let mut parts = version
        .split(|character: char| !character.is_ascii_digit())
        .take_while(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0));
    [parts.next().unwrap_or(0), parts.next().unwrap_or(0)]
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::api::{ServerSettings, TlsSettings};

    fn target(database: &str) -> Target {
        Target {
            engine: Engine::Postgresql,
            settings: Settings::Server(ServerSettings {
                host: "localhost".to_string(),
                port: 5432,
                username: "app".to_string(),
                password: SecretString::from(""),
                database_name: database.to_string(),
                tls: TlsSettings::default(),
            }),
            init_statements: vec!["SET work_mem = '64MB'".to_string()],
        }
    }

    #[test]
    fn opens_on_the_database_of_the_settings_else_of_the_account() {
        let namespace = |database| DRIVER.namespace(&target(database)).unwrap().0;
        assert_eq!(namespace("shop"), ["shop", "public"]);
        assert_eq!(namespace(""), ["app", "public"]);
    }

    #[test]
    fn runs_the_statements_of_a_session_in_order() {
        let statements = |options: OpenOptions| {
            let target = ServerTarget::of(&target("shop"), &options).unwrap();
            connection_statements(&target, &session_statements(&options))
        };
        assert_eq!(
            statements(OpenOptions::default()),
            ["SET work_mem = '64MB'"]
        );
        let all = OpenOptions {
            read_only: true,
            namespace: Some(Namespace(vec!["shop".to_string(), "sales".to_string()])),
            time_zone: Some("Europe/Paris".to_string()),
            ..OpenOptions::default()
        };
        assert_eq!(
            statements(all),
            [
                "SET work_mem = '64MB'",
                "SET search_path TO \"sales\", \"public\"",
                "SET TimeZone = 'Europe/Paris'",
                READ_ONLY_STATEMENT,
            ]
        );
        let utc = OpenOptions {
            time_zone: Some("Europe/Paris".to_string()),
            zoned_text: ZonedText::Utc,
            ..OpenOptions::default()
        };
        assert_eq!(
            statements(utc),
            ["SET work_mem = '64MB'", "SET TimeZone = 'UTC'"]
        );
    }

    #[test]
    fn puts_public_after_the_schema_of_the_namespace() {
        assert_eq!(search_path("public"), "SET search_path TO \"public\"");
        assert_eq!(
            search_path("a\"b"),
            "SET search_path TO \"a\"\"b\", \"public\""
        );
    }

    #[test]
    fn supports_the_versions_from_the_oldest_supported_one() {
        assert!(is_supported("12.0"));
        assert!(is_supported("12.22"));
        assert!(is_supported("19.0 (Debian 19.0-1.pgdg13+1)"));
        assert!(!is_supported("11.22"));
        assert!(!is_supported("9.6.24"));
        assert_eq!(version_numbers("19beta1"), [19, 0]);
    }
}
