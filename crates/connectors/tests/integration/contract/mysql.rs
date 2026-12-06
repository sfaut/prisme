//! Fixture of MySQL and MariaDB: each development server of `compose.yaml`
//! (`test_servers`), in a database of its own per test.

use prisme_connectors::api::{FileDatabase, Namespace, Target};
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Scheme};
use prisme_connectors::mysql::{connect, execute};
use prisme_connectors::test_servers::{SERVERS, Server};

use super::suite::Fixture;

/// The six development servers.
pub fn fixtures() -> impl Iterator<Item = Server> {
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
            let mut connection = connect(&target).await.unwrap();
            for sql in [
                format!("DROP DATABASE IF EXISTS {other}"),
                format!("CREATE DATABASE {other}"),
            ] {
                execute(&mut connection, &sql)
                    .await
                    .unwrap()
                    .discard()
                    .await;
            }
            test(
                self.source(&target.settings.database_name),
                Namespace::single(&other),
            )
            .await;
            let sql = format!("DROP DATABASE {other}");
            execute(&mut connection, &sql)
                .await
                .unwrap()
                .discard()
                .await;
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
}
