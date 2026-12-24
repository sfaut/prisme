//! Fixture of MySQL and MariaDB: each development server of `compose.yaml`
//! (`test_servers`), in a database of its own per test.

use prisme_connectors::api::{Engine, FileDatabase, Namespace, OpenOptions, Session, Target};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Scheme};
use prisme_connectors::test_servers::{SERVERS, Server};

use super::suite::Fixture;

/// The six development servers.
pub(super) fn fixtures() -> impl Iterator<Item = Server> {
    SERVERS.into_iter()
}

impl Fixture for Server {
    fn name(&self) -> String {
        self.name.to_string()
    }

    fn flavor(&self) -> Flavor {
        self.flavor
    }

    async fn with_source(&self, name: &str, test: impl AsyncFnOnce(Target, Namespace)) {
        let other = format!("test_{name}_other");
        self.with_database(name, async |target| {
            let source = self.source(&target.settings.database_name);
            let mut session = drivers::of(Engine::Mysql)
                .open(&source, OpenOptions::default())
                .await
                .unwrap();
            for sql in [
                format!("DROP DATABASE IF EXISTS {other}"),
                format!("CREATE DATABASE {other}"),
            ] {
                run(session.as_mut(), &sql).await;
            }
            test(source, Namespace::single(&other)).await;
            run(session.as_mut(), &format!("DROP DATABASE {other}")).await;
            session.close().await;
        })
        .await;
    }

    /// Never asked: MySQL holds no databases in files.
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
        "SELECT SLEEP(30)"
    }

    /// Warning 1292: a text cast to an integer is truncated.
    fn noticed_statement(&self) -> Option<&'static str> {
        Some("SELECT CAST('x' AS SIGNED)")
    }

    fn analyze_statement(&self) -> &'static str {
        "ANALYZE TABLE t"
    }

    /// Bit-value and hexadecimal literals are byte strings
    /// (`docs/reference/SQL-COMPARISON.md`, section 3.21).
    fn bytes_statement(&self) -> Option<&'static str> {
        Some(
            "SELECT 0b0, 0b1, 0b111, 0xFF, CAST('abc' AS BINARY), _utf8mb4'abc' COLLATE utf8mb4_bin",
        )
    }

    fn bits_table(&self) -> &'static [&'static str] {
        &["CREATE TABLE b (v BIT(8))", "INSERT INTO b VALUES (7)"]
    }
}

/// Runs a statement that prepares or ends a test.
async fn run(session: &mut dyn Session, sql: &str) {
    session.execute(sql).await.unwrap().discard().await;
}
