//! PostgreSQL as an engine of Prisme: what it can do, and how a session
//! opens on a server (`ServerEngine`, under the driver of the family,
//! `server::ServerDriver`): the connection, within
//! `server::CONNECT_TIMEOUT`, on the database of its namespace
//! (`docs/roadmaps/POSTGRESQL.md`, decision 8), then its initialisation
//! statements, the schema of its namespace, its time zone and its
//! read-only mode, then the identity of the server and the types of the
//! database (`values::TYPES_QUERY`).

use std::future::Future;

use prisme_dialects::Dialect;
use prisme_dialects::write_kinds::kinds_of;

use super::failure;
use super::session::PostgresqlSession;
use super::values::{TYPES_QUERY, Types};
use super::wire::Wire;
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, Namespace, NamespaceLevel, OpenOptions,
    ServerRules, ServerSettings, Session, SourceInfo, TlsMode, UrlTlsValue, ZonedText,
};
use crate::catalog::ObjectKind;
use crate::flavor::{Flavor, version_numbers};
use crate::quoting::{literal, quoted_name};
use crate::server::{ServerDriver, ServerEngine, ServerTarget, SideLink, TextRows, within_timeout};
use crate::sql_log;

/// Driver of PostgreSQL, through Prisme's client of its protocol
/// (`wire.rs`).
pub(crate) static DRIVER: PostgresqlDriver = ServerDriver::new();

/// Driver of PostgreSQL.
pub(crate) type PostgresqlDriver = ServerDriver<PostgresqlServer>;

/// PostgreSQL as an engine reached over the network.
pub(crate) struct PostgresqlServer;

impl ServerEngine for PostgresqlServer {
    type Link = Wire;
    /// The digits of the currency of the session after its point, and the
    /// types of the database.
    type Prepared = (usize, Types);

    const ENGINE: Engine = Engine::Postgresql;

    fn capabilities() -> Capabilities {
        capabilities()
    }

    /// The database of the settings, else that of the account, as the
    /// server takes it; and its schema `public`.
    fn namespace(settings: &ServerSettings) -> Option<Namespace> {
        let database = if settings.database_name.is_empty() {
            &settings.username
        } else {
            &settings.database_name
        };
        Some(Namespace(vec![
            database.clone(),
            DEFAULT_SCHEMA.to_string(),
        ]))
    }

    async fn connect(target: &ServerTarget, options: &OpenOptions) -> Result<Wire, ConnectorError> {
        connect(target, &session_statements(options)).await
    }

    async fn identity(wire: &mut Wire) -> Result<SourceInfo, ConnectorError> {
        server_info(wire)
    }

    async fn prepare(wire: &mut Wire) -> Result<(usize, Types), ConnectorError> {
        let scale = rows(wire, MONEY_SCALE_QUERY)
            .await?
            .first()
            .and_then(|row| row.first().cloned().flatten())
            .and_then(|scale| scale.parse().ok())
            .unwrap_or(2);
        let mut types = Types::default();
        types.add(rows(wire, TYPES_QUERY).await?);
        Ok((scale, types))
    }

    fn session(
        wire: Wire,
        target: ServerTarget,
        info: SourceInfo,
        (money_scale, types): (usize, Types),
    ) -> Box<dyn Session> {
        Box::new(PostgresqlSession::new(
            wire,
            target,
            info,
            money_scale,
            types,
        ))
    }
}

/// Statement that puts a connection in read-only mode: its transactions
/// then refuse the writes, temporary tables and `nextval()` included
/// (`docs/roadmaps/POSTGRESQL.md`, decisions 23 and 33).
const READ_ONLY_STATEMENT: &str = "SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY";

/// Query of the digits of the currency of the session, after its point
/// (`docs/roadmaps/POSTGRESQL.md`, decision 32).
const MONEY_SCALE_QUERY: &str = "SELECT scale(1::money::numeric)";

/// Schema a namespace of a settings without one opens on: the first of the
/// default `search_path` (`"$user", public`) that exists in a new database.
pub(super) const DEFAULT_SCHEMA: &str = "public";

/// What PostgreSQL can do.
pub(super) fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        shared_mode: false,
        switch_namespace: true,
        // The database is bound to the connection.
        reopened_levels: 1,
        attachments: false,
        namespace_levels: vec![NamespaceLevel::Database, NamespaceLevel::Schema],
        object_kinds: OBJECT_KINDS.to_vec(),
        object_depths: vec![0, 1, 2],
        server_kinds: Vec::new(),
        foreign_keys: true,
        triggers: true,
        case_sensitive_types: false,
        // The switches of the statements of the catalog in its dialects
        // (`prisme_dialects::write_kinds`, `crates/dialects/write_kinds.yaml`).
        write_kinds: kinds_of(&[Dialect::Postgresql]),
        notices: true,
        rows_estimate: true,
        // `pg_stat_progress_*` and the waits of `pg_stat_activity`
        // (`progress.rs`).
        execution_progress: true,
        files: None,
        // The server cuts a longer name of a database or of an account
        // without an error (`ProcessStartupPacket`, `backend_startup.c`).
        // `allow` of libpq, in clear first, has no mode of Prisme.
        server: Some(ServerRules {
            default_port: 5432,
            tls_port: None,
            tls_modes: TlsMode::ALL.to_vec(),
            default_tls_mode: TlsMode::Prefer,
            name_max_bytes: Some(63),
            url_schemes: vec!["postgresql".to_string()],
            url_tls_parameters: vec!["sslmode".to_string()],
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
/// (`docs/roadmaps/POSTGRESQL.md`, decision 18): the server, a database, a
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
/// statements of its target: its time zone (`docs/roadmaps/DUCKDB.md`,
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
/// (`docs/roadmaps/POSTGRESQL.md`, decision 10).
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

/// Opens a connection to the server of `target`, within
/// `server::CONNECT_TIMEOUT` at most (`server::within_timeout`), on the
/// database of its namespace, then runs its statements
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
    let opened = within_timeout(settings, Wire::open(settings, target.database())).await?;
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

impl SideLink for Wire {
    type Error = super::wire::WireError;

    fn open(target: &ServerTarget) -> impl Future<Output = Result<Self, ConnectorError>> + Send {
        connect(target, &[])
    }

    fn rows(&mut self, sql: &str) -> impl Future<Output = Result<TextRows, Self::Error>> + Send {
        self.query(sql)
    }

    fn is_broken(&self) -> bool {
        Wire::is_broken(self)
    }

    fn close(self) -> impl Future<Output = ()> + Send {
        Wire::close(self)
    }
}

/// Runs `sql`, a query of Prisme, traced, and reads its rows.
pub(super) async fn rows(
    wire: &mut Wire,
    sql: &str,
) -> Result<Vec<Vec<Option<String>>>, ConnectorError> {
    let query = wire.query(sql);
    Ok(sql_log::traced(sql, query, |rows: &Vec<_>| Some(rows.len() as u64)).await?)
}

/// Identity of the server on an open connection: its version as it
/// reports it at connection (`server_version`), the lexical settings of
/// its strings.
pub(super) fn server_info(wire: &Wire) -> Result<SourceInfo, ConnectorError> {
    let version = wire
        .parameters
        .get("server_version")
        .cloned()
        .ok_or(ConnectorError::MissingVersion)?;
    let standard_strings = wire
        .parameters
        .get("standard_conforming_strings")
        .is_none_or(|value| value == "on");
    let flavor = Flavor::Postgresql;
    Ok(SourceInfo {
        flavor,
        oldest_supported: flavor.oldest_warning(&version),
        version,
        dialect_options: DialectOptions {
            ansi_quotes: true,
            no_backslash_escapes: standard_strings,
        },
        capabilities: capabilities(),
        databases: Vec::new(),
    })
}

/// Major version of the server, from its version as it reports it
/// (`12.22` gives 12): the catalog and the views of the progress change
/// with it.
pub(super) fn major(version: &str) -> u32 {
    version_numbers(version)[0]
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::api::{Driver, Settings, Target, TlsSettings};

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
    fn reads_the_major_version() {
        assert_eq!(major("19.0 (Debian 19.0-1.pgdg13+1)"), 19);
        assert_eq!(major("19beta1"), 19);
    }
}
