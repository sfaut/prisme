//! Tests of the MySQL / MariaDB connector on the development servers of
//! `compose.yaml`, through its own functions: each test runs on every
//! server of the engines it concerns, in a database of its own. What every
//! engine promises is tested by the contract suite
//! (`tests/integration/contract/`).
//!
//! Ignored by default, as they require these servers started
//! (`docker compose up --detach --wait`). To run them:
//! `cargo test -p prisme-connectors --lib mysql::tests -- --include-ignored`.

use std::time::{Duration, Instant};

use prisme_dialects::Dialect;
use prisme_dialects::classify::classify;

use super::catalog;
use super::driver::{DRIVER, connect, probe};
use super::session::{in_transaction, kill_query, read_warnings};
use super::statement::execute;
use crate::api::{ConnectorError, Driver, OpenOptions, TlsMode};
use crate::catalog::ObjectKind;
use crate::columns::TypeFamily;
use crate::failure::ConnectFailure;
use crate::flavor::Flavor;
use crate::outcome::{NoticeLevel, OutcomeCounts, StatementOutcome};
use crate::test_servers::SERVERS;

/// Open connection to a server.
type Connection = mysql_async::Conn;

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn probe_detects_the_flavor_of_supported_servers() {
    for server in SERVERS {
        let info = probe(&server.target("")).await.unwrap();

        assert_eq!(info.flavor, server.flavor, "{}", server.name);
        assert_eq!(info.oldest_supported, None, "{}", server.name);
        // The oldest server is the oldest version Prisme supports.
        if server.name.ends_with("-oldest") {
            assert_eq!(
                info.version.split('-').next(),
                Some(server.flavor.oldest_supported()),
                "{}",
                server.name
            );
        }
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn streams_rows_and_reports_writes() {
    for server in SERVERS {
        server
            .with_database("streams_rows", async |target| {
                let mut connection = connect(&target).await.unwrap();

                let mut stream = execute(
                    &mut connection,
                    "CREATE TABLE t (id INT, label VARCHAR(20), data VARBINARY(4))",
                )
                .await
                .unwrap();
                assert!(stream.column_names().is_empty());
                assert_eq!(stream.next_row().await.unwrap(), None);
                drop(stream);

                let insert = outcome_of(
                    &mut connection,
                    "INSERT INTO t VALUES (1, 'clé €', 0xFF00), (2, NULL, NULL)",
                )
                .await;
                assert_eq!(insert.counts.inserted, Some(2));

                let mut stream =
                    execute(&mut connection, "SELECT id, label, data FROM t ORDER BY id")
                        .await
                        .unwrap();
                assert_eq!(stream.column_names(), ["id", "label", "data"]);
                assert_eq!(
                    stream.next_row().await.unwrap(),
                    Some(vec![
                        Some("1".to_string()),
                        Some("clé €".to_string()),
                        Some("0xFF00".to_string()),
                    ])
                );
                assert_eq!(
                    stream.next_row().await.unwrap(),
                    Some(vec![Some("2".to_string()), None, None])
                );
                assert_eq!(stream.next_row().await.unwrap(), None);
            })
            .await;
    }
}

/// Runs the statement `sql` and returns its outcome, its verb taken from its
/// classification as Prisme does.
async fn outcome_of(connection: &mut Connection, sql: &str) -> StatementOutcome {
    let verb = classify(sql, Dialect::MySql).verb();
    let stream = execute(connection, sql).await.unwrap();
    let outcome = stream.outcome(verb);
    stream.discard().await;
    outcome
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn names_prisme_in_the_attributes_of_its_connections() {
    // MariaDB keeps the attributes only with its performance_schema, off by
    // default. Over TLS, mysql_async does not send them
    // (docs/upstream/mysql-async-connect-attributes-over-tls.md).
    for server in crate::test_servers::of(Flavor::MySql) {
        let mut connection = connect(&with_tls(&server, TlsMode::Disable)).await.unwrap();
        let mut stream = execute(
            &mut connection,
            "SELECT ATTR_VALUE FROM performance_schema.session_connect_attrs \
             WHERE PROCESSLIST_ID = CONNECTION_ID() AND ATTR_NAME = 'program_name'",
        )
        .await
        .unwrap();
        let row = stream.next_row().await.unwrap();
        assert_eq!(
            row,
            Some(vec![Some(crate::server::CLIENT_NAME.to_string())]),
            "{}",
            server.name
        );
        stream.discard().await;
    }
}

/// Cipher of the TLS of `connection`, empty in clear.
async fn cipher(connection: &mut Connection) -> String {
    let mut stream = execute(connection, "SHOW SESSION STATUS LIKE 'Ssl_cipher'")
        .await
        .unwrap();
    let row = stream.next_row().await.unwrap().unwrap();
    stream.discard().await;
    row[1].clone().unwrap_or_default()
}

/// Settings of a connection to `server` with the TLS mode `mode`.
fn with_tls(server: &crate::test_servers::Server, mode: TlsMode) -> crate::server::ServerTarget {
    let mut target = server.target("");
    target.settings.tls.mode = mode;
    target
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn goes_over_tls_when_the_mode_asks_and_the_server_offers_it() {
    for server in SERVERS {
        for mode in [TlsMode::Disable, TlsMode::Prefer, TlsMode::Require] {
            let opened = connect(&with_tls(&server, mode)).await;
            if mode == TlsMode::Require && !server.tls {
                assert!(
                    matches!(
                        opened,
                        Err(ConnectorError::Connect(
                            ConnectFailure::TlsUnavailable { .. }
                        ))
                    ),
                    "{} {mode:?}",
                    server.name
                );
                continue;
            }
            let mut connection = opened.unwrap();
            let secured = !cipher(&mut connection).await.is_empty();
            let expected = mode != TlsMode::Disable && server.tls;
            assert_eq!(secured, expected, "{} {mode:?}", server.name);
        }
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn refuses_a_certificate_signed_by_an_unknown_authority() {
    // The certificates of the servers are signed by an authority of their
    // own, known neither to the driver nor through the test authority.
    let authority = include_str!("../../../../tests/fixtures/tls/authority.pem");
    for server in SERVERS.into_iter().filter(|server| server.tls) {
        for (mode, authority) in [
            (TlsMode::VerifyFull, ""),
            (TlsMode::VerifyCa, ""),
            (TlsMode::VerifyCa, authority),
        ] {
            let mut target = with_tls(&server, mode);
            target.settings.tls.authority = authority.to_string();
            let refused = connect(&target).await;
            assert!(
                matches!(
                    refused,
                    Err(ConnectorError::Connect(
                        ConnectFailure::TlsCertificate { .. }
                    ))
                ),
                "{} {mode:?}",
                server.name
            );
        }
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn writes_floating_point_numbers_in_plain_decimal() {
    for server in SERVERS {
        let mut connection = connect(&server.target("")).await.unwrap();
        let mut stream = execute(
            &mut connection,
            "SELECT 1e20, 1.5e-7, 123456789012345678e0, PI() + 0e0, 100e0, \
             CAST(1e20 AS DECIMAL(30, 2)), CAST(1e20 AS CHAR)",
        )
        .await
        .unwrap();
        let row = stream.next_row().await.unwrap().unwrap();
        assert_eq!(
            row,
            [
                "100000000000000000000",
                "0.00000015",
                "123456789012345680",
                "3.141592653589793",
                "100",
                // A DECIMAL keeps its scale, a text its writing.
                "100000000000000000000.00",
                "1e20",
            ]
            .map(|text| Some(text.to_string())),
            "{}",
            server.name
        );
        stream.discard().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reads_a_vector_as_a_list() {
    // MySQL has vectors from 9.0: the oldest server has none.
    for server in SERVERS
        .into_iter()
        .filter(|server| server.flavor == Flavor::MySql && server.name != "mysql-oldest")
    {
        let mut connection = connect(&server.target("")).await.unwrap();
        let mut stream = execute(
            &mut connection,
            "SELECT STRING_TO_VECTOR('[1, 2.5, -3.1, 1e20]'), STRING_TO_VECTOR('[0]')",
        )
        .await
        .unwrap();
        // An expression is a vector of the largest dimension, `VECTOR(16383)`;
        // a column of a table has its own (`docs/TYPE-FAMILIES.md`).
        let families: Vec<_> = super::statement::columns_of(&stream)
            .iter()
            .map(|column| column.type_info.family)
            .collect();
        assert_eq!(families, [TypeFamily::List; 2], "{}", server.name);
        let row = stream.next_row().await.unwrap().unwrap();
        assert_eq!(
            row,
            ["[1, 2.5, -3.1, 100000000000000000000]", "[0]"].map(|text| Some(text.to_string())),
            "{}",
            server.name
        );
        stream.discard().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reports_the_outcome_of_writes() {
    for server in SERVERS {
        server
            .with_database("outcome", async |target| {
                let mut connection = connect(&target).await.unwrap();
                let name = server.name;
                execute(
                    &mut connection,
                    "CREATE TABLE t (id INT AUTO_INCREMENT PRIMARY KEY, a INT, s VARCHAR(3))",
                )
                .await
                .unwrap()
                .discard()
                .await;

                let insert =
                    outcome_of(&mut connection, "INSERT INTO t (a) VALUES (1), (2), (3)").await;
                assert_eq!(insert.affected, Some(3), "{name}");
                assert_eq!(insert.counts.inserted, Some(3), "{name}");
                // The first id of the rows inserted.
                assert_eq!(insert.inserted_id.as_deref(), Some("1"), "{name}");

                let ignore = outcome_of(
                    &mut connection,
                    "INSERT IGNORE INTO t (id, a) VALUES (1, 9), (10, 10)",
                )
                .await;
                assert_eq!(
                    (ignore.counts.inserted, ignore.counts.ignored),
                    (Some(1), Some(1)),
                    "{name}"
                );
                assert_eq!(ignore.warnings, Some(1), "{name}");

                // (1, 1) already holds a = 1, (2, 7) changes it, (20, 20) is new.
                let upsert = outcome_of(
                    &mut connection,
                    concat!(
                        "INSERT INTO t (id, a) VALUES (1, 1), (2, 7), (20, 20) ",
                        "ON DUPLICATE KEY UPDATE a = VALUES(a)",
                    ),
                )
                .await;
                assert_eq!(
                    (
                        upsert.counts.inserted,
                        upsert.counts.changed,
                        upsert.counts.unchanged
                    ),
                    (Some(1), Some(1), Some(1)),
                    "{name}"
                );
                let single = outcome_of(
                    &mut connection,
                    "INSERT INTO t (id, a) VALUES (3, 8) ON DUPLICATE KEY UPDATE a = 8",
                )
                .await;
                assert_eq!(
                    (
                        single.counts.inserted,
                        single.counts.changed,
                        single.counts.unchanged
                    ),
                    (Some(0), Some(1), Some(0)),
                    "{name}"
                );
                let same = outcome_of(
                    &mut connection,
                    "INSERT INTO t (id, a) VALUES (3, 8) ON DUPLICATE KEY UPDATE a = 8",
                )
                .await;
                assert_eq!(same.affected, Some(0), "{name}");
                assert_eq!(same.counts.unchanged, Some(1), "{name}");
                let new = outcome_of(
                    &mut connection,
                    "INSERT INTO t (id, a) VALUES (40, 1) ON DUPLICATE KEY UPDATE a = 1",
                )
                .await;
                assert_eq!(new.affected, Some(1), "{name}");
                assert_eq!(new.counts.inserted, Some(1), "{name}");
                // An id written by the statement is reported too.
                assert_eq!(new.inserted_id.as_deref(), Some("40"), "{name}");

                let replace = outcome_of(
                    &mut connection,
                    "REPLACE INTO t (id, a) VALUES (3, 30), (30, 30)",
                )
                .await;
                assert_eq!(replace.affected, Some(3), "{name}");
                assert_eq!(
                    (replace.counts.inserted, replace.counts.replaced),
                    (Some(1), Some(1)),
                    "{name}"
                );

                let update = outcome_of(&mut connection, "UPDATE t SET a = 1 WHERE id <= 3").await;
                assert_eq!(
                    (
                        update.counts.matched,
                        update.counts.changed,
                        update.counts.unchanged
                    ),
                    (Some(3), Some(2), Some(1)),
                    "{name}"
                );
                assert_eq!(update.inserted_id, None, "{name}");

                let delete = outcome_of(&mut connection, "DELETE FROM t WHERE id >= 20").await;
                assert_eq!(
                    delete.counts,
                    OutcomeCounts {
                        deleted: Some(3),
                        ..OutcomeCounts::default()
                    },
                    "{name}"
                );

                let truncated = outcome_of(
                    &mut connection,
                    "INSERT IGNORE INTO t (s) VALUES ('abcdef')",
                )
                .await;
                assert_eq!(truncated.warnings, Some(1), "{name}");
                assert!(truncated.lacks_notices(), "{name}");
                let notices = read_warnings(&mut connection).await.unwrap();
                assert_eq!(notices.len(), 1, "{name}");
                assert_eq!(notices[0].level, NoticeLevel::Warning, "{name}");
                assert_eq!(notices[0].code, "1265", "{name}");
                assert!(notices[0].message.contains("'s'"), "{name}");

                let note = outcome_of(&mut connection, "DROP TABLE IF EXISTS missing").await;
                assert_eq!(note.warnings, Some(1), "{name}");
                assert_eq!(note.counts, OutcomeCounts::default(), "{name}");
                let notices = read_warnings(&mut connection).await.unwrap();
                assert_eq!(notices[0].level, NoticeLevel::Note, "{name}");
                assert_eq!(notices[0].code, "1051", "{name}");
                // A statement without warnings clears them.
                outcome_of(&mut connection, "DELETE FROM t WHERE id = 0").await;
                assert_eq!(read_warnings(&mut connection).await.unwrap(), [], "{name}");
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn kill_query_interrupts_and_keeps_the_connection() {
    for server in SERVERS {
        server
            .with_database("kill_query", async |target| {
                let mut connection = connect(&target).await.unwrap();
                let connection_id = connection.id();

                let killer = {
                    let target = target.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(1)).await;
                        kill_query(&target, connection_id).await.unwrap();
                    })
                };
                let started = Instant::now();
                // Interrupted, SLEEP() returns 1 or an error depending on the moment: only the duration counts.
                if let Ok(stream) = execute(&mut connection, "SELECT SLEEP(30)").await {
                    stream.discard().await;
                }
                killer.await.unwrap();
                assert!(started.elapsed() < Duration::from_secs(10));

                let mut stream = execute(&mut connection, "SELECT 1").await.unwrap();
                assert_eq!(
                    stream.next_row().await.unwrap(),
                    Some(vec![Some("1".to_string())])
                );
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reads_the_catalog_schema_by_schema() {
    for server in SERVERS {
        server
            .with_database("catalog", async |target| {
                let mut connection = connect(&target).await.unwrap();
                for sql in [
            "CREATE TABLE p (id INT PRIMARY KEY) COMMENT 'Parents'",
            "CREATE TABLE t (id INT AUTO_INCREMENT PRIMARY KEY,
                label VARCHAR(20) NULL COMMENT 'Shown label', p_id INT,
                INDEX idx_label (label) COMMENT 'By label',
                CONSTRAINT fk_p FOREIGN KEY (p_id) REFERENCES p (id))",
            "CREATE VIEW v AS SELECT id FROM t",
            "CREATE TRIGGER t_bi BEFORE INSERT ON t FOR EACH ROW SET NEW.label = UPPER(NEW.label)",
            "CREATE PROCEDURE do_nothing() COMMENT 'Does nothing' BEGIN END",
            "CREATE FUNCTION one() RETURNS INT DETERMINISTIC RETURN 1",
            "CREATE EVENT e_daily ON SCHEDULE EVERY 1 DAY COMMENT 'Daily' DO SELECT 1",
            "CREATE EVENT e_paused ON SCHEDULE EVERY 1 DAY DISABLE DO SELECT 1",
        ] {
            execute(&mut connection, sql).await.unwrap().discard().await;
        }
        let mariadb = server.flavor == Flavor::MariaDb;
        if mariadb {
            let sql = format!("ALTER DATABASE `{}` COMMENT 'Catalog'", target.settings.database_name);
            execute(&mut connection, &sql).await.unwrap().discard().await;
        }

                let schemas = catalog::commented_schemas(&mut connection, mariadb)
                    .await
                    .unwrap();
                // A database has a comment in MariaDB only.
                let comment = if mariadb { "Catalog" } else { "" };
                assert!(
                    schemas.contains(&(target.settings.database_name.clone(), comment.to_string())),
                    "{}",
                    server.name
                );

                let objects = catalog::objects(&mut connection, &target.settings.database_name)
                    .await
                    .unwrap();
                let kinds: Vec<_> = objects
                    .iter()
                    .map(|object| {
                        (
                            object.name.as_str(),
                            object.kind,
                            object.rows,
                            object.enabled,
                        )
                    })
                    .collect();
                // Empty tables are estimated at 0 rows; a view has no estimate.
                assert_eq!(
                    kinds,
                    [
                        ("p", ObjectKind::Table, Some(0), None),
                        ("t", ObjectKind::Table, Some(0), None),
                        ("v", ObjectKind::View, None, None),
                        ("do_nothing", ObjectKind::Procedure, None, None),
                        ("one", ObjectKind::Function, None, None),
                        ("e_daily", ObjectKind::Event, None, Some(true)),
                        ("e_paused", ObjectKind::Event, None, Some(false)),
                    ]
                );

                let comments: Vec<_> = objects
                    .iter()
                    .map(|object| (object.name.as_str(), object.comment.as_str()))
                    .collect();
                // A view and a function without COMMENT have none.
                assert_eq!(
                    comments,
                    [
                        ("p", "Parents"),
                        ("t", ""),
                        ("v", ""),
                        ("do_nothing", "Does nothing"),
                        ("one", ""),
                        ("e_daily", "Daily"),
                        ("e_paused", ""),
                    ],
                    "{}",
                    server.name
                );

                let details = catalog::details(&mut connection, &target.settings.database_name)
                    .await
                    .unwrap();
                let t = details.iter().find(|table| table.table == "t").unwrap();
                assert_eq!(t.columns[1].comment, "Shown label");
                assert_eq!(t.columns[0].comment, "");
                let idx_label = t.indexes.iter().find(|index| index.name == "idx_label");
                assert_eq!(idx_label.unwrap().comment, "By label");
                assert_eq!(t.columns[0].name, "id");
                assert_eq!(t.columns[0].key, "PRI");
                assert!(t.columns[0].auto_increment);
                assert!(!t.columns[1].auto_increment);
                assert_eq!(t.columns[1].column_type, "varchar(20)");
                assert!(t.columns[1].nullable);
                let indexes: Vec<_> = t.indexes.iter().map(|index| index.name.as_str()).collect();
                assert_eq!(indexes, ["PRIMARY", "fk_p", "idx_label"]);
                assert_eq!(t.foreign_keys[0].name, "fk_p");
                // The navigator finds the references of a table by this database.
                assert_eq!(t.foreign_keys[0].referenced_schema, target.settings.database_name);
                assert_eq!(t.foreign_keys[0].referenced_table, "p");
                assert_eq!(t.foreign_keys[0].referenced_columns, ["id"]);
                assert_eq!(t.triggers[0].name, "t_bi");
                assert_eq!(
                    (t.triggers[0].timing.as_str(), t.triggers[0].event.as_str()),
                    ("BEFORE", "INSERT")
                );
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_an_open_transaction() {
    for server in SERVERS {
        server
            .with_database("open_transaction", async |target| {
                let mut connection = connect(&target).await.unwrap();
                let mut run = async |sql: &str| {
                    if let Ok(stream) = execute(&mut connection, sql).await {
                        stream.discard().await;
                    }
                    in_transaction(&mut connection, false).await.unwrap()
                };

                assert!(!run("CREATE TABLE t (a INT)").await);
                assert!(run("START TRANSACTION").await);
                assert!(run("INSERT INTO t VALUES (1)").await);
                // An error leaves the transaction open.
                assert!(run("SELECT * FROM missing").await);
                assert!(!run("COMMIT").await);
                assert!(run("BEGIN").await);
                // A statement that commits implicitly ends it, even when it fails.
                assert!(!run("CREATE TABLE t (a INT)").await);
                assert!(!run("SET autocommit = 0").await);
                assert!(run("SELECT * FROM t").await);
                assert!(!run("ROLLBACK").await);
            })
            .await;
    }
}

/// Table, column and primary key of the origin of each column of a query.
async fn origins(connection: &mut Connection, sql: &str) -> Vec<Option<(String, String, bool)>> {
    let stream = execute(connection, sql).await.unwrap();
    let origins = stream
        .column_types()
        .into_iter()
        .map(|column| column.origin.map(|o| (o.table, o.column, o.primary_key)))
        .collect();
    stream.discard().await;
    origins
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_the_origin_of_the_columns_of_a_result() {
    let origin = |table: &str, column: &str, primary_key| {
        Some((table.to_string(), column.to_string(), primary_key))
    };
    for server in SERVERS {
        server
            .with_database("column_origins", async |target| {
                let mut connection = connect(&target).await.unwrap();
                for sql in [
                    "CREATE TABLE p (id INT PRIMARY KEY)",
                    "CREATE TABLE f (id INT PRIMARY KEY, p_id INT, amount INT, KEY (amount),
                     FOREIGN KEY (p_id) REFERENCES p (id))",
                    "CREATE TABLE c (a INT, b INT, PRIMARY KEY (a, b))",
                    "CREATE VIEW w AS SELECT id, p_id FROM f",
                ] {
                    execute(&mut connection, sql).await.unwrap().discard().await;
                }

                assert_eq!(
                    origins(&mut connection, "SELECT id, p_id, amount FROM f").await,
                    [
                        origin("f", "id", true),
                        origin("f", "p_id", false),
                        origin("f", "amount", false),
                    ],
                    "{}",
                    server.name
                );
                assert_eq!(
                    origins(&mut connection, "SELECT id AS x FROM f").await,
                    [origin("f", "id", true)],
                    "{}",
                    server.name
                );
                assert_eq!(
                    origins(&mut connection, "SELECT a, b FROM c").await,
                    [origin("c", "a", true), origin("c", "b", true)],
                    "{}",
                    server.name
                );
                assert_eq!(
                    origins(
                        &mut connection,
                        "SELECT f.id, p.id FROM f JOIN p ON p.id = f.p_id"
                    )
                    .await,
                    [origin("f", "id", true), origin("p", "id", true)],
                    "{}",
                    server.name
                );
                assert_eq!(
                    origins(&mut connection, "SELECT id FROM w").await,
                    [origin("w", "id", true)],
                    "{}",
                    server.name
                );
                let derived = match server.flavor {
                    Flavor::MySql => "f",
                    Flavor::MariaDb => "d",
                    Flavor::Postgresql | Flavor::Sqlite | Flavor::Duckdb => {
                        unreachable!("a server of MySQL or MariaDB")
                    }
                };
                assert_eq!(
                    origins(&mut connection, "SELECT id FROM (SELECT id FROM f) AS d").await,
                    [origin(derived, "id", true)],
                    "{}",
                    server.name
                );
                for sql in [
                    "SELECT id + 1 AS x FROM f",
                    "SELECT id FROM f UNION ALL SELECT id FROM f",
                ] {
                    assert_eq!(
                        origins(&mut connection, sql).await,
                        [None],
                        "{}",
                        server.name
                    );
                }

                let stream = execute(&mut connection, "SELECT id FROM f").await.unwrap();
                let schema = stream.column_types()[0].origin.clone().unwrap().schema;
                stream.discard().await;
                assert_eq!(schema, target.settings.database_name, "{}", server.name);
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_a_connection_the_server_closed() {
    for server in SERVERS {
        server
            .with_database("closed_connection", async |target| {
                let mut connection = connect(&target).await.unwrap();
                for sql in ["SET SESSION completion_type = 2", "START TRANSACTION"] {
                    execute(&mut connection, sql).await.unwrap().discard().await;
                }
                assert!(in_transaction(&mut connection, true).await.unwrap());
                // The server closes the connection after the COMMIT.
                execute(&mut connection, "COMMIT")
                    .await
                    .unwrap()
                    .discard()
                    .await;
                assert!(in_transaction(&mut connection, true).await.is_err());
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn read_only_session_refuses_writes() {
    // Every server, MariaDB before 11.1 included: MariaDB 10.6 knows
    // `tx_read_only`, not `transaction_read_only`.
    for server in SERVERS {
        server
            .with_database("read_only_session", async |target| {
                let mut writer = connect(&target).await.unwrap();
                execute(&mut writer, "CREATE TABLE t (a INT)")
                    .await
                    .unwrap()
                    .discard()
                    .await;

                let source = server.source(&target.settings.database_name);
                let read_only = OpenOptions {
                    read_only: true,
                    ..OpenOptions::default()
                };
                let mut reader = DRIVER.open(&source, read_only).await.unwrap();
                reader
                    .execute("SELECT a FROM t")
                    .await
                    .unwrap()
                    .discard()
                    .await;
                let Err(error) = reader.execute("INSERT INTO t VALUES (1)").await else {
                    panic!("the write went through a read-only session");
                };
                assert!(error.to_string().contains("READ ONLY"), "{error}");
                reader.close().await;
            })
            .await;
    }
}
