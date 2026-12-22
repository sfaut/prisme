//! Fixture of ClickHouse: each development server of `compose.yaml`
//! (`test_servers`), in a database of its own per test.

use prisme_connectors::api::{Engine, FileDatabase, Namespace, OpenOptions, Session, Target};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Scheme};
use prisme_connectors::test_servers::{CLICKHOUSE_SERVERS, Server};

use super::suite::Fixture;

/// A ClickHouse development server.
pub(super) struct Clickhouse(Server);

/// The three development servers.
pub(super) fn fixtures() -> impl Iterator<Item = Clickhouse> {
    CLICKHOUSE_SERVERS.into_iter().map(Clickhouse)
}

impl Fixture for Clickhouse {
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
                let source = self.0.source(&target.settings.database_name);
                let mut session = drivers::of(Engine::Clickhouse)
                    .open(&source, OpenOptions::default())
                    .await
                    .unwrap();
                for sql in [
                    format!("DROP DATABASE IF EXISTS {other} SYNC"),
                    format!("CREATE DATABASE {other}"),
                ] {
                    run(session.as_mut(), &sql).await;
                }
                test(source, Namespace::single(&other)).await;
                run(session.as_mut(), &format!("DROP DATABASE {other} SYNC")).await;
                session.close().await;
            })
            .await;
    }

    /// Never asked: a server holds no databases in files.
    fn new_database(&self, folder: &std::path::Path, alias: &str) -> FileDatabase {
        FileDatabase {
            alias: alias.to_string(),
            location: Location {
                scheme: Scheme::File,
                address: folder.join(alias).to_string_lossy().into_owned(),
            },
        }
    }

    /// One block per second, as the server refuses a longer one.
    fn long_statement(&self) -> &'static str {
        "SELECT sleepEachRow(1) FROM numbers(30) SETTINGS max_block_size = 1"
    }

    fn noticed_statement(&self) -> Option<&'static str> {
        None
    }

    /// None is needed: the server counts the rows of each part.
    fn analyze_statement(&self) -> &'static str {
        "SELECT 1"
    }

    /// Columns refuse NULL unless told, and 25.3 wants an engine.
    fn table_statement(&self) -> &'static str {
        "CREATE TABLE t (id Int32, label Nullable(String)) ENGINE = MergeTree ORDER BY id"
    }

    /// ClickHouse has no type of bytes: its `String` holds any.
    fn bytes_statement(&self) -> Option<&'static str> {
        None
    }

    fn bits_table(&self) -> &'static [&'static str] {
        &[]
    }
}

/// Runs a statement that prepares a test.
async fn run(session: &mut dyn Session, sql: &str) {
    session.execute(sql).await.unwrap().discard().await;
}
