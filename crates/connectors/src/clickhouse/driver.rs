//! ClickHouse as an engine of Prisme: what it can do, and how a session
//! opens on a server (`ServerEngine`, under the driver of the family,
//! `server::ServerDriver`): the session, within `server::CONNECT_TIMEOUT`,
//! then its database, its initialisation statements, its time zone and its
//! read-only mode.

use prisme_dialects::Dialect;
use prisme_dialects::write_kinds::kinds_of;

use super::failure;
use super::link::Link;
use super::session::{ClickhouseSession, traced_rows};
use super::values::{literal, quoted_name};
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, Namespace, NamespaceLevel, OpenOptions,
    ServerRules, ServerSettings, Session, SourceInfo, TlsMode, UrlTlsValue, ZonedText,
};
use crate::catalog::ObjectKind;
use crate::failure::DriverError;
use crate::flavor::Flavor;
use crate::server::{ServerDriver, ServerEngine, ServerTarget, SideLink, within_timeout};

/// Driver of ClickHouse, through its HTTP interface.
pub(crate) static DRIVER: ServerDriver<ClickhouseServer> = ServerDriver::new();

/// ClickHouse as an engine reached over the network.
pub(crate) struct ClickhouseServer;

impl ServerEngine for ClickhouseServer {
    type Link = Link;
    type Prepared = ();

    const ENGINE: Engine = Engine::Clickhouse;

    fn capabilities() -> Capabilities {
        capabilities()
    }

    /// The database of the settings, else `default`, that of an account
    /// which names no other.
    fn namespace(settings: &ServerSettings) -> Option<Namespace> {
        let database = match settings.database_name.as_str() {
            "" => DEFAULT_DATABASE,
            database => database,
        };
        Some(Namespace::single(database))
    }

    async fn connect(target: &ServerTarget, options: &OpenOptions) -> Result<Link, ConnectorError> {
        let mut link = Link::beside(target)?;
        within_timeout(&target.settings, link.open(target.database()))
            .await?
            .map_err(|error| ConnectorError::Connect(failure::describe(target, &error)))?;
        for statement in opening_statements(target, options, &link.identity.readonly) {
            if let Err(error) = traced_rows(&link, &statement).await {
                link.close().await;
                return Err(ConnectorError::Init {
                    statement,
                    cause: error.cause(),
                });
            }
        }
        Ok(link)
    }

    async fn identity(link: &mut Link) -> Result<SourceInfo, ConnectorError> {
        let version = link.identity.version.clone();
        if version.is_empty() {
            return Err(ConnectorError::MissingVersion);
        }
        let flavor = Flavor::Clickhouse;
        Ok(SourceInfo {
            flavor,
            oldest_supported: flavor.oldest_warning(&version),
            version,
            dialect_options: DialectOptions {
                ansi_quotes: true,
                no_backslash_escapes: false,
            },
            capabilities: capabilities(),
            databases: Vec::new(),
        })
    }

    async fn prepare(_link: &mut Link) -> Result<(), ConnectorError> {
        Ok(())
    }

    fn session(
        link: Link,
        _target: ServerTarget,
        info: SourceInfo,
        _prepared: (),
    ) -> Box<dyn Session> {
        Box::new(ClickhouseSession::new(link, info))
    }
}

/// Database of an account that names no other.
const DEFAULT_DATABASE: &str = "default";

/// What ClickHouse can do.
fn capabilities() -> Capabilities {
    Capabilities {
        // Its transactions are experimental, refused by default
        // (`docs/reference/SQL-COMPARISON.md`, section 9, "Dialect").
        transactions: false,
        cancellation: true,
        parallel_sessions: true,
        shared_mode: false,
        switch_namespace: true,
        reopened_levels: 0,
        attachments: false,
        namespace_levels: vec![NamespaceLevel::Database],
        object_kinds: vec![
            ObjectKind::Function,
            ObjectKind::Role,
            ObjectKind::Table,
            ObjectKind::View,
            ObjectKind::MaterializedView,
            ObjectKind::Dictionary,
            ObjectKind::SystemTable,
        ],
        object_depths: vec![0, 1],
        server_kinds: vec![ObjectKind::Function],
        foreign_keys: false,
        triggers: false,
        case_sensitive_types: true,
        write_kinds: kinds_of(&[Dialect::Clickhouse]),
        notices: false,
        rows_estimate: true,
        execution_progress: true,
        files: None,
        // TLS has a port of its own: no mode can try it, then go in clear
        // (`docs/roadmaps/CLICKHOUSE.md`, decision 9).
        server: Some(ServerRules {
            default_port: 8123,
            tls_port: Some(8443),
            tls_modes: vec![
                TlsMode::Disable,
                TlsMode::Require,
                TlsMode::VerifyCa,
                TlsMode::VerifyFull,
            ],
            default_tls_mode: TlsMode::Disable,
            name_max_bytes: None,
            url_schemes: vec!["clickhouse".to_string()],
            // `clickhouse-client` writes the parameter alone, other clients
            // give it a value.
            url_tls_parameters: vec!["secure".to_string(), "s".to_string()],
            url_tls_values: ["", "true", "1", "false", "0"]
                .into_iter()
                .map(|value| UrlTlsValue {
                    value: value.to_string(),
                    mode: match value {
                        // The clients of ClickHouse check the certificate.
                        "" | "true" | "1" => TlsMode::VerifyFull,
                        _ => TlsMode::Disable,
                    },
                })
                .collect(),
        }),
        extensions: false,
        session_settings: Vec::new(),
    }
}

/// Statements run when a session of `target` opens, in order: its database,
/// its initialisation statements, its time zone (UTC when its timestamps are
/// written in UTC; none, that of the server), then its read-only mode, so
/// that none of them lifts it (`docs/roadmaps/CLICKHOUSE.md`, decision 18).
/// An account already limited (`readonly` of `readonly`) refuses the
/// writes by itself, and, at 1, any change of a setting.
fn opening_statements(target: &ServerTarget, options: &OpenOptions, readonly: &str) -> Vec<String> {
    let database = target
        .database()
        .map(|database| format!("USE {}", quoted_name(database)));
    let zone = match options.zoned_text {
        ZonedText::Utc => Some("UTC"),
        ZonedText::Session => options.time_zone.as_deref(),
    };
    let zone = zone
        .filter(|_| readonly != "1")
        .map(|zone| format!("SET session_timezone = {}", literal(zone)));
    let read_only = (target.read_only && readonly == "0").then(|| "SET readonly = 2".to_string());
    database
        .into_iter()
        .chain(target.init_statements.iter().cloned())
        .chain(zone)
        .chain(read_only)
        .collect()
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::api::TlsSettings;

    #[test]
    fn opens_a_session_in_order() {
        let mut target = ServerTarget::from(ServerSettings {
            host: "localhost".to_string(),
            port: 8123,
            username: "default".to_string(),
            password: SecretString::from(""),
            database_name: "shop".to_string(),
            tls: TlsSettings::default(),
        });
        target.init_statements = vec!["SET max_threads = 2".to_string()];
        target.read_only = true;
        let options = OpenOptions {
            time_zone: Some("Europe/Paris".to_string()),
            ..OpenOptions::default()
        };
        assert_eq!(
            opening_statements(&target, &options, "0"),
            [
                "USE `shop`",
                "SET max_threads = 2",
                "SET session_timezone = 'Europe/Paris'",
                "SET readonly = 2",
            ]
        );
        // An account that refuses any setting.
        assert_eq!(
            opening_statements(&target, &options, "1"),
            ["USE `shop`", "SET max_threads = 2"]
        );
    }
}
