//! Inventory of the types of each engine and of what Prisme gives each one,
//! `docs/reference/TYPE-FAMILIES.md`: the name of the type of its column and
//! its family (`TypeFamily`), read through the connector as the interface reads
//! them, on every server of `compose.yaml` and on SQLite and DuckDB
//! embedded. A type Prisme leaves in `other` shows there, beside those it
//! sorts.
//!
//! The types come from the engines themselves where they list them:
//! `pg_type` for PostgreSQL, every extension of the image created first,
//! `duckdb_types()` for DuckDB, `system.data_type_families` for ClickHouse; from the reference of their data types for
//! MySQL, MariaDB and SQLite, whose catalogs do not list them. Each one is
//! read as the column of a query (`SELECT NULL::t`, `CAST(NULL AS t)`), or of
//! an empty table of the type where no cast reaches it (MySQL, MariaDB,
//! SQLite). A type a server refuses is marked "—".
//!
//! The test is ignored, as it requires the development servers:
//! `cargo test -p prisme-connectors --test integration -- --include-ignored
//! type_families::`, after `docker compose up --detach --wait`. It writes
//! the file, committed with the change of a family.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use duckdb_neo::environment::{Environment, StorageLocation};
use indoc::indoc;
use prisme_connectors::api::{
    Engine, FileDatabase, FilesAccess, FilesSettings, OpenOptions, Session, Settings, Target,
};
use prisme_connectors::columns::TypeFamily;
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Remote, RemoteLimits, Scheme};
use prisme_connectors::sqlite::MAIN_SCHEMA;
use prisme_connectors::test_servers::{self, Server};

/// Mark of a type a server refuses.
const REFUSED: &str = "—";

/// Types of MySQL and MariaDB, from the reference of their data types
/// (<https://dev.mysql.com/doc/refman/9.4/en/data-types.html>,
/// <https://mariadb.com/docs/server/reference/data-types>).
const MYSQL_TYPES: &[&str] = &[
    "TINYINT",
    "TINYINT UNSIGNED",
    "BOOLEAN",
    "SMALLINT",
    "SMALLINT UNSIGNED",
    "MEDIUMINT",
    "MEDIUMINT UNSIGNED",
    "INT",
    "INT UNSIGNED",
    "BIGINT",
    "BIGINT UNSIGNED",
    "SERIAL",
    "DECIMAL(10,2)",
    "DECIMAL(65,30)",
    "FLOAT",
    "DOUBLE",
    "BIT(1)",
    "BIT(64)",
    "DATE",
    "TIME",
    "TIME(6)",
    "DATETIME",
    "DATETIME(6)",
    "TIMESTAMP",
    "TIMESTAMP(6)",
    "YEAR",
    "CHAR(10)",
    "CHAR(10) CHARACTER SET binary",
    "VARCHAR(10)",
    "VARCHAR(10) CHARACTER SET latin1",
    "BINARY(4)",
    "VARBINARY(4)",
    "TINYTEXT",
    "TEXT",
    "MEDIUMTEXT",
    "LONGTEXT",
    "TINYBLOB",
    "BLOB",
    "MEDIUMBLOB",
    "LONGBLOB",
    "ENUM('a','b')",
    "SET('a','b')",
    "JSON",
    "GEOMETRY",
    "POINT",
    "LINESTRING",
    "POLYGON",
    "MULTIPOINT",
    "MULTILINESTRING",
    "MULTIPOLYGON",
    "GEOMETRYCOLLECTION",
    "VECTOR(3)",
    "UUID",
    "INET4",
    "INET6",
    "XMLTYPE",
];

/// Declared types of SQLite: the examples of its rules of affinity
/// (<https://www.sqlite.org/datatype3.html>, section 3.1.1), and the names
/// other engines give their types, which SQLite takes as they are.
const SQLITE_TYPES: &[&str] = &[
    "",
    "INTEGER",
    "INT",
    "TINYINT",
    "SMALLINT",
    "MEDIUMINT",
    "BIGINT",
    "UNSIGNED BIG INT",
    "INT2",
    "INT8",
    "CHARACTER(20)",
    "VARCHAR(255)",
    "VARYING CHARACTER(255)",
    "NCHAR(55)",
    "NATIVE CHARACTER(70)",
    "NVARCHAR(100)",
    "TEXT",
    "CLOB",
    "BLOB",
    "REAL",
    "DOUBLE",
    "DOUBLE PRECISION",
    "FLOAT",
    "NUMERIC",
    "DECIMAL(10,5)",
    "BOOLEAN",
    "DATE",
    "DATETIME",
    "TIME",
    "TIMESTAMP",
    "JSON",
    "JSONB",
    "UUID",
    "BIT",
    "ENUM",
    "INTERVAL",
    "GEOMETRY",
    "POINT",
    "ANY",
];

/// Nested and parameterised types of DuckDB, that `duckdb_types()` names
/// without their parameters.
const DUCKDB_NESTED_TYPES: &[&str] = &[
    "DECIMAL(10,2)",
    "INTEGER[]",
    "INTEGER[3]",
    "STRUCT(a INTEGER, b VARCHAR)",
    "MAP(VARCHAR, INTEGER)",
    "UNION(n INTEGER, s VARCHAR)",
    "ENUM('a', 'b')",
    "BIT",
];

/// Types of PostgreSQL that `pg_type` lists without them: an array, and the
/// types the test creates (enumeration, composite, domain).
const POSTGRESQL_CREATED_TYPES: &[&str] = &["integer[]", "mood", "pair", "positive"];

/// What a server gives the column of one type: its name and its family,
/// `None` when the server refuses the type.
type Given = Option<(String, TypeFamily)>;

/// Inventory of one engine: the types written, then what each server gives
/// each of them.
struct Inventory {
    /// Engine, as the title of its section.
    engine: &'static str,
    /// How the types were read.
    method: &'static str,
    /// Servers, in the order of their columns.
    servers: Vec<String>,
    /// Types written, each with what each server gives it.
    types: Vec<(String, Vec<Given>)>,
}

/// Runs a statement whose result is not read; `false` when it fails.
async fn run(session: &mut dyn Session, sql: &str) -> bool {
    match session.execute(sql).await {
        Ok(mut stream) => {
            while let Ok(Some(_)) = stream.next_row().await {}
            stream.discard().await;
            true
        }
        Err(_) => false,
    }
}

/// Name and family of the first column of `sql`, `None` when it fails.
async fn column(session: &mut dyn Session, sql: &str) -> Given {
    let mut stream = session.execute(sql).await.ok()?;
    let given = stream
        .columns()
        .first()
        .map(|column| (column.type_info.name.clone(), column.type_info.family));
    while let Ok(Some(_)) = stream.next_row().await {}
    stream.discard().await;
    given
}

/// Name and family of the column of an empty table of the type `written`.
async fn table_column(session: &mut dyn Session, written: &str) -> Given {
    run(session, "DROP TABLE IF EXISTS probe").await;
    if !run(session, &format!("CREATE TABLE probe (c {written})")).await {
        return None;
    }
    column(session, "SELECT c FROM probe").await
}

/// Session on a server, in its database `database`.
async fn open_server(server: &Server, database: &str) -> Box<dyn Session> {
    drivers::of(server.flavor.engine())
        .open(&server.source(database), OpenOptions::default())
        .await
        .unwrap()
}

/// Session on the database file `name` of `folder`, for an engine of files.
async fn open_files(engine: Engine, folder: &Path, name: &str) -> Box<dyn Session> {
    let path = folder.join(name);
    let address = path.to_string_lossy().into_owned();
    if engine == Engine::Duckdb {
        // An empty file is no DuckDB database: the library creates it.
        drop(
            Environment::new()
                .unwrap()
                .open(StorageLocation::OnDisk(address.clone()))
                .unwrap(),
        );
    } else {
        std::fs::File::create(&path).unwrap();
    }
    let target = Target {
        engine,
        settings: Settings::Files(FilesSettings {
            databases: vec![FileDatabase {
                alias: MAIN_SCHEMA.to_string(),
                location: Location {
                    scheme: Scheme::File,
                    address,
                },
            }],
            optimize: false,
            access: FilesAccess::default(),
            remote: Remote {
                cache_dir: folder.join("cache"),
                limits: RemoteLimits::default(),
            },
        }),
        init_statements: Vec::new(),
    };
    drivers::of(engine)
        .open(&target, OpenOptions::default())
        .await
        .unwrap()
}

/// Inventory of a flavor of MySQL, on each of its servers.
async fn mysql_inventory(flavor: Flavor, engine: &'static str) -> Inventory {
    let mut servers = Vec::new();
    let mut columns: Vec<Vec<Given>> = Vec::new();
    for server in test_servers::of(flavor) {
        servers.push(server.name.to_string());
        let mut given = Vec::new();
        server
            .with_database("type_families", async |target| {
                let mut session = open_server(&server, &target.settings.database_name).await;
                for written in MYSQL_TYPES {
                    given.push(table_column(session.as_mut(), written).await);
                }
                session.close().await;
            })
            .await;
        columns.push(given);
    }
    Inventory {
        engine,
        method: "the column of an empty table of the type",
        servers,
        types: transpose(
            MYSQL_TYPES.iter().map(ToString::to_string).collect(),
            columns,
        ),
    }
}

/// Types of PostgreSQL that `pg_type` lists, arrays and the row types of
/// the tables left out.
const PG_TYPES: &str = "SELECT format_type(t.oid, NULL) \
     FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
     WHERE t.typtype IN ('b', 'd', 'e', 'r', 'm') AND t.typisdefined \
     AND t.typname NOT LIKE '\\_%' AND n.nspname <> 'pg_toast' \
     ORDER BY 1";

/// Inventory of PostgreSQL, on each of its servers, every extension of
/// their images created first.
async fn postgresql_inventory() -> Inventory {
    let mut servers = Vec::new();
    let mut per_server: Vec<Vec<(String, Given)>> = Vec::new();
    for server in test_servers::of(Flavor::Postgresql) {
        servers.push(server.name.to_string());
        let mut given = Vec::new();
        server
            .with_database("type_families", async |target| {
                let mut session = open_server(&server, &target.settings.database_name).await;
                let extensions = texts(
                    session.as_mut(),
                    "SELECT name FROM pg_available_extensions ORDER BY 1",
                )
                .await;
                for extension in extensions {
                    run(
                        session.as_mut(),
                        &format!("CREATE EXTENSION IF NOT EXISTS \"{extension}\" CASCADE"),
                    )
                    .await;
                }
                run(
                    session.as_mut(),
                    "CREATE TYPE mood AS ENUM ('sad', 'happy')",
                )
                .await;
                run(session.as_mut(), "CREATE TYPE pair AS (a integer, b text)").await;
                run(
                    session.as_mut(),
                    "CREATE DOMAIN positive AS integer CHECK (VALUE > 0)",
                )
                .await;
                let mut types = texts(session.as_mut(), PG_TYPES).await;
                types.extend(POSTGRESQL_CREATED_TYPES.iter().map(ToString::to_string));
                for written in types {
                    let probe = column(session.as_mut(), &format!("SELECT NULL::{written}")).await;
                    given.push((written, probe));
                }
                session.close().await;
            })
            .await;
        per_server.push(given);
    }
    Inventory {
        engine: "PostgreSQL",
        method: "`SELECT NULL::t`, for each type of `pg_type` (arrays apart) once every extension of the image is created, and for an array, an enumeration, a composite and a domain created by the test (`mood`, `pair`, `positive`)",
        servers,
        types: merge(per_server),
    }
}

/// Types of ClickHouse that `system.data_type_families` names without what
/// they need: a size, a time zone, the types inside.
const CLICKHOUSE_NESTED_TYPES: &[&str] = &[
    "AggregateFunction(sum, UInt8)",
    "Array(Nullable(Int32))",
    "DateTime64(3, 'UTC')",
    "Decimal(18, 4)",
    "Decimal128(4)",
    "Decimal256(4)",
    "Decimal32(4)",
    "Decimal512(4)",
    "Decimal64(4)",
    "Enum('a' = 1)",
    "Enum16('a' = 1)",
    "Enum8('a' = 1)",
    "FixedString(4)",
    "LowCardinality(String)",
    "Map(String, UInt8)",
    "Nested(a UInt8)",
    "Nullable(String)",
    "QBit(Float32, 8)",
    "SimpleAggregateFunction(sum, UInt64)",
    "Tuple(a UInt8, b String)",
    "Variant(String, UInt64)",
];

/// Inventory of ClickHouse, on each of its servers.
async fn clickhouse_inventory() -> Inventory {
    let mut servers = Vec::new();
    let mut per_server: Vec<Vec<(String, Given)>> = Vec::new();
    for server in test_servers::of(Flavor::Clickhouse) {
        servers.push(server.name.to_string());
        let mut session = open_server(&server, "").await;
        let bare = |written: &str| {
            let nested = |nested: &&&str| nested.starts_with(&format!("{written}("));
            CLICKHOUSE_NESTED_TYPES.iter().find(nested).is_none()
        };
        let listed = "SELECT name FROM system.data_type_families WHERE alias_to = '' ORDER BY name";
        let mut types = texts(session.as_mut(), listed).await;
        types.retain(|written| bare(written) || written.starts_with("DateTime64"));
        types.extend(CLICKHOUSE_NESTED_TYPES.iter().map(ToString::to_string));
        let mut given = Vec::new();
        for written in types {
            let sql = format!(
                "SELECT c FROM null('c {}') LIMIT 0",
                written.replace('\'', "\\'")
            );
            let probe = column(session.as_mut(), &sql).await;
            given.push((written, probe));
        }
        session.close().await;
        per_server.push(given);
    }
    Inventory {
        engine: "ClickHouse",
        method: "`SELECT c FROM null('c t')`, for each type of `system.data_type_families` (aliases apart), those that take parameters or other types with an example of them",
        servers,
        types: merge(per_server),
    }
}

/// Inventory of SQLite, embedded.
async fn sqlite_inventory() -> Inventory {
    let folder = tempfile::tempdir().unwrap();
    let mut session = open_files(Engine::Sqlite, folder.path(), "types.db").await;
    let mut given = Vec::new();
    for written in SQLITE_TYPES {
        given.push(table_column(session.as_mut(), written).await);
    }
    session.close().await;
    Inventory {
        engine: "SQLite",
        method: "the column of an empty table of the declared type (empty: none)",
        servers: vec!["embedded".to_string()],
        types: transpose(
            SQLITE_TYPES.iter().map(ToString::to_string).collect(),
            vec![given],
        ),
    }
}

/// Inventory of DuckDB, embedded.
async fn duckdb_inventory() -> Inventory {
    let folder = tempfile::tempdir().unwrap();
    let mut session = open_files(Engine::Duckdb, folder.path(), "types.duckdb").await;
    let mut types = texts(
        session.as_mut(),
        "SELECT DISTINCT type_name FROM duckdb_types() ORDER BY 1",
    )
    .await;
    types.extend(DUCKDB_NESTED_TYPES.iter().map(ToString::to_string));
    let mut given = Vec::new();
    for written in &types {
        given.push(column(session.as_mut(), &format!("SELECT CAST(NULL AS {written})")).await);
    }
    session.close().await;
    Inventory {
        engine: "DuckDB",
        method: "`SELECT CAST(NULL AS t)`, for each name of `duckdb_types()` and for nested and parameterised types",
        servers: vec!["embedded".to_string()],
        types: transpose(types, vec![given]),
    }
}

/// Texts of the first column of `sql`.
async fn texts(session: &mut dyn Session, sql: &str) -> Vec<String> {
    let mut stream = session.execute(sql).await.unwrap();
    let mut texts = Vec::new();
    while let Some(row) = stream.next_row().await.unwrap() {
        texts.extend(row.into_iter().next().flatten());
    }
    stream.discard().await;
    texts
}

/// Types with what each server gives them, from the columns of the
/// servers, in the order of `types`.
fn transpose(types: Vec<String>, columns: Vec<Vec<Given>>) -> Vec<(String, Vec<Given>)> {
    types
        .into_iter()
        .enumerate()
        .map(|(index, written)| {
            let given = columns.iter().map(|column| column[index].clone()).collect();
            (written, given)
        })
        .collect()
}

/// Types of every server, each with what each server gives it: `None` on a
/// server that does not list it.
fn merge(per_server: Vec<Vec<(String, Given)>>) -> Vec<(String, Vec<Given>)> {
    let names: BTreeSet<&String> = per_server.iter().flatten().map(|(name, _)| name).collect();
    names
        .into_iter()
        .map(|name| {
            let given = per_server
                .iter()
                .map(|types| {
                    types
                        .iter()
                        .find(|(written, _)| written == name)
                        .and_then(|(_, given)| given.clone())
                })
                .collect();
            (name.clone(), given)
        })
        .collect()
}

/// Name of a family, as `ts-rs` and the interface write it.
fn family_name(family: TypeFamily) -> String {
    serde_json::to_value(family)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

/// Section of one engine: its table, then the types left in `other`.
fn section(inventory: &Inventory) -> String {
    let mut text = format!(
        "## {}\n\nRead as {}.\n\n| Type written | {} |\n|---|{}\n",
        inventory.engine,
        inventory.method,
        inventory.servers.join(" | "),
        "---|".repeat(inventory.servers.len()),
    );
    let mut others = Vec::new();
    for (written, given) in &inventory.types {
        let cells: Vec<String> = given
            .iter()
            .map(|given| match given {
                Some((name, family)) => format!("`{name}` · {}", family_name(*family)),
                None => REFUSED.to_string(),
            })
            .collect();
        let written_cell = if written.is_empty() {
            "(none)".to_string()
        } else {
            format!("`{}`", written.replace('|', "\\|"))
        };
        writeln!(text, "| {written_cell} | {} |", cells.join(" | ")).unwrap();
        if given
            .iter()
            .any(|given| matches!(given, Some((_, TypeFamily::Other))))
        {
            others.push(written_cell);
        }
    }
    let count = inventory.types.len();
    if others.is_empty() {
        writeln!(text, "\n{count} types, none left in `other`.").unwrap();
    } else {
        writeln!(
            text,
            "\n{count} types, {} left in `other`: {}.",
            others.len(),
            others.join(", ")
        )
        .unwrap();
    }
    text
}

/// Head of the inventory: what it is for, then how to read it.
const HEADER: &str = indoc! {"
    # Types of the engines and their families

    Generated by `cargo test -p prisme-connectors --test integration -- --include-ignored type_families::`
    (`crates/connectors/tests/integration/type_families.rs`), on the servers of `compose.yaml` and on
    SQLite and DuckDB embedded: do not edit by hand.

    ## Why the families matter

    Each connector gives the column of a result a family (`TypeFamily`), beside the name of its type.
    The family decides what the interface does with its values:

    - the CTE and the `IN` clause of a result: a number written bare, a string, a typed date, a cast
      (`'\\x616263'::bytea`), a hexadecimal literal (`web/src/components/result/cte.ts`);
    - the CSV export: a decimal comma for the decimals and the floats (`csv.ts`);
    - the Pivoteur: the columns that can be summed, the precisions of a date (`pivot/config/measures.ts`);
    - the grid: the icon of the column (`typeIcons.ts`), the display of the `CHAR`.

    A type left in `other` loses all of them without a word: its values are written as strings and
    summed by no one. The inventory reads every type each engine knows, on every version Prisme
    supports, so that such a type shows, and that a new version of an engine that changes a type
    (`\"char\"` of PostgreSQL 15) shows in the diff of a commit. A type the engine keeps for itself
    (`xid`, `pg_lsn`, the keys of its indexes) stays in `other` on purpose.

    ## How to read it

    Each cell gives the name Prisme gives the type of the column, then its family; \"—\" marks a type
    the server refuses. Each section ends with the types left in `other`.
"};

/// Path of the inventory.
fn document() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/TYPE-FAMILIES.md")
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn writes_the_inventory_of_the_types() {
    let inventories = [
        mysql_inventory(Flavor::MySql, "MySQL").await,
        mysql_inventory(Flavor::MariaDb, "MariaDB").await,
        postgresql_inventory().await,
        clickhouse_inventory().await,
        sqlite_inventory().await,
        duckdb_inventory().await,
    ];
    let mut text = HEADER.to_string();
    for inventory in &inventories {
        text.push('\n');
        text.push_str(&section(inventory));
    }
    std::fs::write(document(), text).unwrap();
}
