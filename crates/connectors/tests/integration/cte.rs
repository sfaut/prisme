//! The CTE export of the interface (`web/src/components/result/cte.ts`) run on real
//! servers: each reference file of `tests/fixtures/export/cte/` must give back
//! the names and the cells of its input, with the types expected for its
//! dialect, on each development server of that dialect (`compose.yaml`). The
//! files written for the `ANSI_QUOTES` and `NO_BACKSLASH_ESCAPES` modes run on
//! a session in these modes. SQLite has a reference of its own
//! (`input-sqlite.json`), loaded into a table of its declared types, then read
//! back from the table and from its CTE.
//!
//! PostgreSQL has a reference of its own too (`input-postgresql.json`):
//! its CTE casts each value to the type of its column, which the table it
//! fills and the CTE alone must both give back, names of the types
//! included. So does ClickHouse (`input-clickhouse.json`).
//!
//! The tests of MySQL, MariaDB, PostgreSQL and ClickHouse are ignored by default, as they
//! require these servers started (`docker compose up --detach --wait`). To
//! run them:
//! `cargo test -p prisme-connectors --test integration cte:: --
//! --include-ignored`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use prisme_connectors::api::{
    Engine, FileDatabase, FilesSettings, OpenOptions, Session, Settings, Target,
};
use prisme_connectors::columns::{Cell, TypeFamily};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Remote, RemoteLimits, Scheme};
use prisme_connectors::server::ServerTarget;
use prisme_connectors::sqlite::MAIN_SCHEMA;
use prisme_connectors::test_servers;
use serde::Deserialize;

/// Input of the reference files: names and rows of a result, the types
/// each dialect reads back, and the cells of the columns that read back in
/// another form, by name (bits as bytes).
#[derive(Deserialize)]
struct Reference {
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
    read_back: ReadBack,
    read_back_cells: BTreeMap<String, Vec<Cell>>,
}

impl Reference {
    /// Rows a CTE of the reference gives back.
    fn read_back_rows(&self) -> Vec<Vec<Cell>> {
        let mut rows = self.rows.clone();
        for (name, cells) in &self.read_back_cells {
            let column = self
                .columns
                .iter()
                .position(|column| column == name)
                .unwrap();
            for (row, cell) in rows.iter_mut().zip(cells) {
                row[column] = cell.clone();
            }
        }
        rows
    }
}

/// Families of the columns read back from the CTE, per dialect.
#[derive(Deserialize)]
struct ReadBack {
    mysql: Vec<TypeFamily>,
    mariadb: Vec<TypeFamily>,
}

/// Reference of SQLite: names, declared types and rows of a table, as the
/// connector gives them, and the families read back from the table and from
/// its CTE.
#[derive(Deserialize)]
struct SqliteReference {
    columns: Vec<String>,
    declared: Vec<String>,
    families: Vec<TypeFamily>,
    read_back: Vec<TypeFamily>,
    rows: Vec<Vec<Cell>>,
}

/// Reference of an engine whose CTE casts its values: names, declared types and rows of a table, as
/// the connector gives them, with the families of the columns.
#[derive(Deserialize)]
struct TypedReference {
    columns: Vec<String>,
    declared: Vec<String>,
    families: Vec<TypeFamily>,
    rows: Vec<Vec<Cell>>,
}

/// Folder of the reference files, shared with the interface's tests.
fn references() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/export/cte")
}

/// Input of the reference files.
fn reference() -> Reference {
    let input = std::fs::read_to_string(references().join("input.json")).unwrap();
    serde_json::from_str(&input).unwrap()
}

/// Query of a reference file, its final separator left out.
fn query(file: &str) -> String {
    let sql = std::fs::read_to_string(references().join(file)).unwrap();
    sql.trim_end().strip_suffix(';').unwrap().to_string()
}

/// Runs a reference file and checks what it gives back.
async fn reads_back(
    session: &mut dyn Session,
    file: &str,
    reference: &Reference,
    families: &[TypeFamily],
) {
    let (names, read, rows) = result(session, &query(file)).await;
    assert_eq!(names, reference.columns, "{file}");
    assert_eq!(read, families, "{file}");
    assert_eq!(rows, reference.read_back_rows(), "{file}");
}

/// Adds the `ANSI_QUOTES` and `NO_BACKSLASH_ESCAPES` modes to the session.
async fn set_modes(session: &mut dyn Session) {
    let sql =
        "SET SESSION sql_mode = CONCAT(@@SESSION.sql_mode, ',ANSI_QUOTES,NO_BACKSLASH_ESCAPES')";
    let (_, _, rows) = result(session, sql).await;
    assert!(rows.is_empty());
}

/// Session on the database of `target`, on its development server.
async fn open(server: &test_servers::Server, target: &ServerTarget) -> Box<dyn Session> {
    let source = server.source(&target.settings.database_name);
    drivers::of(Engine::Mysql)
        .open(&source, OpenOptions::default())
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn mysql_reads_back_the_cte() {
    let reference = reference();
    for server in test_servers::of(Flavor::MySql) {
        server
            .with_database("cte", async |target| {
                let mut session = open(&server, &target).await;

                // MySQL reads `VALUES ROW` from 8.0.19 only (README): the oldest
                // server, 8.0.11, refuses the CTE.
                if server.name == "mysql-oldest" {
                    let sql = query("expected-mysql.sql");
                    assert!(session.execute(&sql).await.is_err());
                    session.close().await;
                    return;
                }
                let families = &reference.read_back.mysql;
                reads_back(session.as_mut(), "expected-mysql.sql", &reference, families).await;
                set_modes(session.as_mut()).await;
                reads_back(
                    session.as_mut(),
                    "expected-mysql-modes.sql",
                    &reference,
                    families,
                )
                .await;
                session.close().await;
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn mariadb_reads_back_the_cte() {
    let reference = reference();
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("cte", async |target| {
                let mut session = open(&server, &target).await;

                let families = &reference.read_back.mariadb;
                reads_back(
                    session.as_mut(),
                    "expected-mariadb.sql",
                    &reference,
                    families,
                )
                .await;
                set_modes(session.as_mut()).await;
                reads_back(
                    session.as_mut(),
                    "expected-mariadb-modes.sql",
                    &reference,
                    families,
                )
                .await;
                session.close().await;
            })
            .await;
    }
}

/// Runs `sql` on a session: names, families and rows of its result.
async fn result(
    session: &mut dyn Session,
    sql: &str,
) -> (Vec<String>, Vec<TypeFamily>, Vec<Vec<Cell>>) {
    let mut stream = session.execute(sql).await.unwrap();
    let names = stream
        .columns()
        .iter()
        .map(|column| column.name.clone())
        .collect();
    let families = stream
        .columns()
        .iter()
        .map(|column| column.type_info.family)
        .collect();
    let mut rows = Vec::new();
    while let Some(row) = stream.next_row().await.unwrap() {
        rows.push(row);
    }
    stream.discard().await;
    (names, families, rows)
}

#[tokio::test]
async fn sqlite_reads_back_the_cte() {
    let input = std::fs::read_to_string(references().join("input-sqlite.json")).unwrap();
    let reference: SqliteReference = serde_json::from_str(&input).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let main = folder.path().join("main.db");
    std::fs::File::create(&main).unwrap();
    let target = Target {
        engine: Engine::Sqlite,
        settings: Settings::Files(FilesSettings {
            optimize: false,
            access: prisme_connectors::api::FilesAccess::default(),
            databases: vec![FileDatabase {
                alias: MAIN_SCHEMA.to_string(),
                location: Location {
                    scheme: Scheme::File,
                    address: main.to_string_lossy().into_owned(),
                },
            }],
            remote: Remote {
                cache_dir: folder.path().join("cache"),
                limits: RemoteLimits::default(),
            },
        }),
        init_statements: Vec::new(),
    };
    let mut session = drivers::of(Engine::Sqlite)
        .open(&target, OpenOptions::default())
        .await
        .unwrap();
    let cte = query("expected-sqlite.sql");

    // The rows of the reference are those of a table of the declared types.
    let columns: Vec<String> = reference
        .columns
        .iter()
        .zip(&reference.declared)
        .map(|(name, declared)| format!("\"{name}\" {declared}"))
        .collect();
    let create = format!("CREATE TABLE source ({})", columns.join(", "));
    result(session.as_mut(), &create).await;
    let insert = format!("INSERT INTO source SELECT * FROM ({cte})");
    result(session.as_mut(), &insert).await;
    let table = result(session.as_mut(), "SELECT * FROM source ORDER BY rowid").await;
    assert_eq!(
        table,
        (
            reference.columns.clone(),
            reference.families,
            reference.rows.clone()
        )
    );

    // Its CTE gives them back.
    let read = result(session.as_mut(), &cte).await;
    assert_eq!(
        read,
        (reference.columns, reference.read_back, reference.rows)
    );
    session.close().await;
}

/// A result: names, types (names and families) and rows.
type TypedResult = (Vec<String>, Vec<(String, TypeFamily)>, Vec<Vec<Cell>>);

/// Runs `sql` on a session: names, types (names and families) and rows of
/// its result.
async fn typed_result(session: &mut dyn Session, sql: &str) -> TypedResult {
    let mut stream = session.execute(sql).await.unwrap();
    let names = stream
        .columns()
        .iter()
        .map(|column| column.name.clone())
        .collect();
    let types = stream
        .columns()
        .iter()
        .map(|column| (column.type_info.name.clone(), column.type_info.family))
        .collect();
    let mut rows = Vec::new();
    while let Some(row) = stream.next_row().await.unwrap() {
        rows.push(row);
    }
    stream.discard().await;
    (names, types, rows)
}

impl TypedReference {
    /// Reads the reference `file`.
    fn read(file: &str) -> Self {
        let input = std::fs::read_to_string(references().join(file)).unwrap();
        serde_json::from_str(&input).unwrap()
    }

    /// Its columns as a table declares them, their names quoted.
    fn declarations(&self) -> String {
        let columns: Vec<String> = self
            .columns
            .iter()
            .zip(&self.declared)
            .map(|(name, declared)| format!("\"{name}\" {declared}"))
            .collect();
        columns.join(", ")
    }

    /// The result that gives it back, as `typed_result` reads it.
    fn result(&self) -> TypedResult {
        let families = self.families.iter().copied();
        let types = self.declared.iter().cloned().zip(families).collect();
        (self.columns.clone(), types, self.rows.clone())
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn clickhouse_reads_back_the_cte() {
    let reference = TypedReference::read("input-clickhouse.json");
    let expected = reference.result();
    let cte = query("expected-clickhouse.sql");
    for server in test_servers::of(Flavor::Clickhouse) {
        server
            .with_database("cte", async |target| {
                let source = server.source(&target.settings.database_name);
                let mut session = drivers::of(Engine::Clickhouse)
                    .open(&source, OpenOptions::default())
                    .await
                    .unwrap();
                // A table of the declared types, filled by the CTE.
                let create = format!(
                    "CREATE TABLE source ({}) ENGINE = Memory",
                    reference.declarations()
                );
                typed_result(session.as_mut(), &create).await;
                typed_result(session.as_mut(), &format!("INSERT INTO source {cte}")).await;
                // Then its CTE alone.
                for sql in ["SELECT * FROM source", &cte] {
                    assert_eq!(
                        typed_result(session.as_mut(), sql).await,
                        expected,
                        "{}: {sql}",
                        server.name
                    );
                }
                session.close().await;
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn postgresql_reads_back_the_cte() {
    let reference = TypedReference::read("input-postgresql.json");
    let expected = reference.result();
    let cte = query("expected-postgresql.sql");
    for server in test_servers::of(Flavor::Postgresql) {
        server
            .with_database("cte", async |target| {
                let source = server.source(&target.settings.database_name);
                let mut session = drivers::of(Engine::Postgresql)
                    .open(&source, OpenOptions::default())
                    .await
                    .unwrap();
                // The rows of the reference are those of a table of the
                // declared types, filled by the CTE.
                let create = format!(
                    "CREATE TABLE source (n serial, {})",
                    reference.declarations()
                );
                typed_result(session.as_mut(), &create).await;
                let names: Vec<String> = reference
                    .columns
                    .iter()
                    .map(|name| format!("\"{name}\""))
                    .collect();
                let names = names.join(", ");
                let insert = format!("INSERT INTO source ({names}) {cte}");
                typed_result(session.as_mut(), &insert).await;
                let table = format!("SELECT {names} FROM source ORDER BY n");
                assert_eq!(
                    typed_result(session.as_mut(), &table).await,
                    expected,
                    "{}",
                    server.name
                );

                // Its CTE alone gives them back, with the same types.
                assert_eq!(
                    typed_result(session.as_mut(), &cte).await,
                    expected,
                    "{}",
                    server.name
                );
                session.close().await;
            })
            .await;
    }
}
