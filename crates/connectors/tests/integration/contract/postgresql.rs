//! Fixture of PostgreSQL: each development server of `compose.yaml`
//! (`test_servers`), in a database of its own per test, the second
//! namespace being a schema of that database: a session changes its schema
//! in place, not its database (`docs/roadmaps/POSTGRESQL.md`, decision 8).

use prisme_connectors::api::{Engine, FileDatabase, Namespace, OpenOptions, Session, Target};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Scheme};
use prisme_connectors::test_servers::{POSTGRESQL_SERVERS, Server};

use super::suite::Fixture;

/// A PostgreSQL development server.
pub(super) struct Postgresql(Server);

/// The two development servers.
pub(super) fn fixtures() -> impl Iterator<Item = Postgresql> {
    POSTGRESQL_SERVERS.into_iter().map(Postgresql)
}

impl Fixture for Postgresql {
    fn name(&self) -> String {
        self.0.name.to_string()
    }

    fn flavor(&self) -> Flavor {
        self.0.flavor
    }

    async fn with_source(&self, name: &str, test: impl AsyncFnOnce(Target, Namespace)) {
        let other = format!("test_{name}_other");
        self.0
            .with_database(name, async |target| {
                let database = target.settings.database_name.clone();
                let source = self.0.source(&database);
                let mut session = drivers::of(Engine::Postgresql)
                    .open(&source, OpenOptions::default())
                    .await
                    .unwrap();
                run(session.as_mut(), &format!("CREATE SCHEMA {other}")).await;
                session.close().await;
                test(source, Namespace(vec![database, other])).await;
            })
            .await;
    }

    /// Never asked: PostgreSQL holds no databases in files.
    fn new_database(&self, folder: &std::path::Path, alias: &str) -> FileDatabase {
        FileDatabase {
            alias: alias.to_string(),
            location: Location {
                scheme: Scheme::File,
                address: folder.join(alias).to_string_lossy().into_owned(),
            },
        }
    }

    fn long_statement(&self) -> &'static str {
        "SELECT pg_sleep(30)"
    }

    /// `NOTICE 00000`: the table to drop is missing.
    fn noticed_statement(&self) -> Option<&'static str> {
        Some("DROP TABLE IF EXISTS missing_table")
    }

    fn analyze_statement(&self) -> &'static str {
        "ANALYZE t"
    }

    /// Byte strings written in hexadecimal (`\x...`), then a text of the
    /// binary collation `C`.
    fn bytes_statement(&self) -> Option<&'static str> {
        Some(
            r#"SELECT '\x00'::bytea, '\x01'::bytea, '\x07'::bytea, '\xff'::bytea, 'abc'::bytea, 'abc' COLLATE "C""#,
        )
    }

    fn bits_table(&self) -> &'static [&'static str] {
        &[
            "CREATE TABLE b (v bit(8))",
            "INSERT INTO b VALUES (B'00000111')",
        ]
    }
}

/// Runs a statement that prepares a test.
async fn run(session: &mut dyn Session, sql: &str) {
    session.execute(sql).await.unwrap().discard().await;
}
