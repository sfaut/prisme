//! Fixture of DuckDB: a main database and a second one attached as
//! `other`, two new files of a temporary folder of their own per test,
//! created by the library (an empty file is not a DuckDB database).

use std::path::Path;

use duckdb_neo::environment::{Environment, StorageLocation};
use prisme_connectors::api::{Engine, FileDatabase, FilesSettings, Namespace, Settings, Target};
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Remote, RemoteLimits, Scheme};

use super::suite::Fixture;

/// Catalog of the second database.
const OTHER_CATALOG: &str = "other";

/// DuckDB, embedded in Prisme.
pub(super) struct Duckdb;

/// The single DuckDB of Prisme.
pub(super) fn fixtures() -> impl Iterator<Item = Duckdb> {
    std::iter::once(Duckdb)
}

/// Database `alias` of the file at `path`, created empty by the library.
fn file(alias: &str, path: &Path) -> FileDatabase {
    let address = path.to_string_lossy().into_owned();
    drop(
        Environment::new()
            .unwrap()
            .open(StorageLocation::OnDisk(address.clone()))
            .unwrap(),
    );
    FileDatabase {
        alias: alias.to_string(),
        location: Location {
            scheme: Scheme::File,
            address,
        },
    }
}

impl Fixture for Duckdb {
    fn name(&self) -> String {
        "DuckDB".to_string()
    }

    fn flavor(&self) -> Flavor {
        Flavor::Duckdb
    }

    async fn with_source(&self, _name: &str, test: impl AsyncFnOnce(Target, Namespace)) {
        let folder = tempfile::tempdir().unwrap();
        let target = Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![
                    file("shop", &folder.path().join("shop.duckdb")),
                    file(OTHER_CATALOG, &folder.path().join("other.duckdb")),
                ],
                optimize: false,
                access: prisme_connectors::api::FilesAccess::default(),
                remote: Remote {
                    cache_dir: folder.path().join("cache"),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: Vec::new(),
        };
        test(
            target,
            Namespace(vec![OTHER_CATALOG.to_string(), "main".to_string()]),
        )
        .await;
    }

    fn new_database(&self, folder: &Path, alias: &str) -> FileDatabase {
        file(alias, &folder.join(format!("{alias}.duckdb")))
    }

    fn long_statement(&self) -> &'static str {
        "SELECT count(*) FROM range(1000000000000) a, range(1000) b WHERE a.range + b.range < 0"
    }

    fn noticed_statement(&self) -> Option<&'static str> {
        None
    }

    fn analyze_statement(&self) -> &'static str {
        "ANALYZE"
    }

    /// DuckDB has no binary collation: the text is a plain one.
    fn bytes_statement(&self) -> Option<&'static str> {
        Some(r"SELECT '\x00'::BLOB, '\x01'::BLOB, '\x07'::BLOB, '\xFF'::BLOB, 'abc'::BLOB, 'abc'")
    }

    fn bits_table(&self) -> &'static [&'static str] {
        &[
            "CREATE TABLE b (v BIT)",
            "INSERT INTO b VALUES ('00000111'::BIT)",
        ]
    }
}
