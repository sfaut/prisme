//! Measures of PostgreSQL through `tokio-postgres`, before its connector is
//! written (`docs/roadmaps/POSTGRESQL.md`, step 0). Each measure runs the
//! driver as the connector would, on every server of `SERVERS`, and prints a
//! Markdown table, one column per version: the text of each type through
//! the simple protocol, the types and origins of the columns a `prepare`
//! describes, the transaction state, the cancellation and the end of a
//! session, the counts of the writes, the notices, the fields of the errors,
//! the read-only mode. The results go to `docs/reference/SQL-COMPARISON.md`,
//! section "PostgreSQL through Prisme".
//!
//! The servers are the containers of the version research
//! (`docs/guides/DEVELOPER.md`, section "Containers of the version research"),
//! started first. From the root of the repository:
//! `cargo run --release --manifest-path bench/postgresql/Cargo.toml --target-dir target/postgresql-measures [measure]`

use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::sync::mpsc;
use tokio_postgres::error::ErrorPosition;
use tokio_postgres::{AsyncMessage, Client, NoTls, SimpleQueryMessage};

mod catalog;
mod dialect;
mod encodings;
mod pgbouncer;
mod protocol;
mod tls;

use protocol::{Options, Wire};
use tls::Mode;

/// Servers measured: their version, and the port of their container on
/// `127.0.0.1`.
const SERVERS: [(&str, u16); 6] = [
    ("12.22", 5412),
    ("13.23", 5413),
    ("14.25", 5414),
    ("15.20", 5415),
    ("18.7", 5418),
    ("19.0", 5419),
];

/// A connection to a server, with the notices it received.
struct Session {
    client: Client,
    notices: mpsc::UnboundedReceiver<String>,
}

/// Opens a connection to the server of `port`, on the database `postgres`,
/// as the account `postgres` (authentication `trust`); the notices of the
/// server are kept, as the connector would keep them.
async fn connect(port: u16) -> Session {
    connect_to(port, "postgres").await
}

/// Opens a connection to the database `database` of the server of `port`.
async fn connect_to(port: u16, database: &str) -> Session {
    let config = format!(
        "host=127.0.0.1 port={port} user=postgres dbname={database} application_name=Prisme"
    );
    let (client, mut connection) = tokio_postgres::connect(&config, NoTls)
        .await
        .unwrap_or_else(|error| panic!("server on port {port}: {error}"));
    let (sender, notices) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut messages = futures_util::stream::poll_fn(move |cx| connection.poll_message(cx));
        while let Some(message) = messages.next().await {
            match message {
                Ok(AsyncMessage::Notice(notice)) => {
                    let _ = sender.send(format!(
                        "{} {}: {}",
                        notice.severity(),
                        notice.code().code(),
                        notice.message()
                    ));
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });
    Session { client, notices }
}

/// Text of an error of the driver: the SQLSTATE code and message of the
/// server, or the message of the driver.
fn error_text(error: &tokio_postgres::Error) -> String {
    match error.as_db_error() {
        Some(db) => format!("error {} {}", db.code().code(), db.message()),
        None => format!("error {error}"),
    }
}

/// Values of the first row of the result of `sql`, through the simple
/// protocol, joined by ` | `; `NULL` for a null value.
async fn first_row(client: &Client, sql: &str) -> String {
    match client.simple_query(sql).await {
        Ok(messages) => messages
            .iter()
            .find_map(|message| match message {
                SimpleQueryMessage::Row(row) => Some(
                    (0..row.len())
                        .map(|index| match row.try_get(index) {
                            Ok(Some(text)) => text.to_string(),
                            Ok(None) => "NULL".to_string(),
                            Err(error) => format!("unreadable: {error}"),
                        })
                        .collect::<Vec<_>>()
                        .join(" | "),
                ),
                _ => None,
            })
            .unwrap_or_else(|| "no row".to_string()),
        Err(error) => error_text(&error),
    }
}

/// Counts of the commands of the result of `sql`, through the simple
/// protocol (`CommandComplete`), joined by `, `.
async fn counts(client: &Client, sql: &str) -> String {
    match client.simple_query(sql).await {
        Ok(messages) => messages
            .iter()
            .filter_map(|message| match message {
                SimpleQueryMessage::CommandComplete(count) => Some(count.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Err(error) => error_text(&error),
    }
}

/// Escapes a cell of a Markdown table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', "\\n")
}

/// Prints a Markdown table: its first column `label`, then one column per
/// server, a row per case.
fn table(label: &str, rows: &[(String, Vec<String>)]) {
    let versions: Vec<&str> = SERVERS.iter().map(|(version, _)| *version).collect();
    println!("| {label} | {} |", versions.join(" | "));
    println!("|---|{}", "---|".repeat(versions.len()));
    for (case, values) in rows {
        let values: Vec<String> = values.iter().map(|value| cell(value)).collect();
        println!("| {} | {} |", cell(case), values.join(" | "));
    }
    println!();
}

/// Runs `measure` on every server, then prints its rows as a table: for
/// each case, the value on each server.
async fn on_every_server<F, Fut>(title: &str, label: &str, cases: &[&str], measure: F)
where
    F: Fn(u16, Vec<String>) -> Fut,
    Fut: std::future::Future<Output = Vec<String>>,
{
    println!("## {title}\n");
    let mut columns = Vec::new();
    for (_, port) in SERVERS {
        let cases = cases.iter().map(|case| case.to_string()).collect();
        columns.push(measure(port, cases).await);
    }
    let rows: Vec<(String, Vec<String>)> = cases
        .iter()
        .enumerate()
        .map(|(index, case)| {
            let values = columns
                .iter()
                .map(|column| column.get(index).cloned().unwrap_or_default())
                .collect();
            (case.to_string(), values)
        })
        .collect();
    table(label, &rows);
}

/// Expressions whose text the simple protocol gives, one per type.
const VALUES: &[&str] = &[
    "2147483647::int4",
    "9223372036854775807::int8",
    "12345678901234567890.123456789::numeric",
    "'NaN'::numeric",
    "'Infinity'::numeric",
    "1e20::float8",
    "0.1::float8",
    "1e-7::float8",
    "1.5e300::float8",
    "'NaN'::float8",
    "'-Infinity'::float8",
    "0.1::float4",
    "12.34::money",
    "true",
    "'texte é'::text",
    "'\\xDEADBEEF'::bytea",
    "'2026-12-13'::date",
    "'2026-12-13 BC'::date",
    "'infinity'::date",
    "'14:45:30.123456'::time",
    "'14:45:30+01'::timetz",
    "'2026-12-13 14:45:30.5'::timestamp",
    "'2026-12-13 14:45:30+01'::timestamptz",
    "'1 year 2 mons 3 days 04:05:06'::interval",
    "'a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11'::uuid",
    "'{\"b\": 1, \"a\": [1, 2]}'::json",
    "'{\"b\": 1, \"a\": [1, 2]}'::jsonb",
    "'<a>1</a>'::xml",
    "'192.168.0.1/24'::inet",
    "'192.168.0.0/24'::cidr",
    "'08:00:2b:01:02:03'::macaddr",
    "'08:00:2b:01:02:03:04:05'::macaddr8",
    "B'101'::bit(3)",
    "B'10'::varbit",
    "ARRAY[1, 2, NULL]",
    "ARRAY[[1, 2], [3, 4]]",
    "'[0:1]={1,2}'::int[]",
    "ARRAY['a b', 'c\"d', 'e,f', NULL, '']",
    "ROW(1, 'a b', NULL)",
    "int4range(1, 10)",
    "'[2026-01-01, 2026-12-31)'::daterange",
    "'{[1,3), [5,8)}'::int4multirange",
    "'a fat cat'::tsvector",
    "'fat & cat'::tsquery",
    "'(1,2)'::point",
    "'((0,0),(1,1),(1,0))'::polygon",
    "'pg_class'::regclass",
    "'pg_class'::regclass::oid",
    "'16/B374D848'::pg_lsn",
    "NULL::int4",
];

/// Text of each type through the simple protocol.
async fn value_texts() {
    on_every_server(
        "Text of the values, simple protocol",
        "Expression",
        VALUES,
        |port, cases| async move {
            let session = connect(port).await;
            let mut values = Vec::new();
            for expression in cases {
                values.push(first_row(&session.client, &format!("SELECT {expression}")).await);
            }
            values
        },
    )
    .await;
}

/// Statements described by a `prepare` (extended protocol): the type of
/// each column, and its origin (table OID and column number), before the
/// statement runs through the simple protocol.
const DESCRIBED: &[&str] = &[
    "SELECT a, b, a + 1 AS c, now() FROM measures_origin",
    "SELECT o.a AS renamed FROM measures_origin o",
    "SELECT * FROM measures_view",
    "SELECT 1::int4, 'x'::text, NULL",
    "SELECT ROW(1, 'a'), ARRAY[1], int4range(1, 2)",
    "SELECT d FROM measures_origin2",
    "SELECT 'a'::measures_mood",
    "TABLE measures_origin",
    "VALUES (1, 'a')",
    "SHOW TimeZone",
    "EXPLAIN SELECT 1",
    "INSERT INTO measures_origin VALUES (9, 'z') RETURNING a",
    "CREATE TABLE measures_never (a int)",
    "VACUUM measures_origin",
    "BEGIN",
    "SELECT 1; SELECT 2",
    "SELECT $1",
    "SELECT '$1'",
];

/// Columns a `prepare` describes, for each statement of `DESCRIBED`.
async fn described_columns() {
    on_every_server(
        "Columns described by prepare",
        "Statement",
        DESCRIBED,
        |port, cases| async move {
            let session = connect(port).await;
            session
                .client
                .batch_execute(
                    "DROP VIEW IF EXISTS measures_view;
                     DROP TABLE IF EXISTS measures_origin, measures_origin2;
                     DROP DOMAIN IF EXISTS measures_positive;
                     DROP TYPE IF EXISTS measures_mood;
                     CREATE TABLE measures_origin (a int4 NOT NULL, b text);
                     CREATE VIEW measures_view AS SELECT a, upper(b) AS u FROM measures_origin;
                     CREATE DOMAIN measures_positive AS int4 CHECK (VALUE > 0);
                     CREATE TABLE measures_origin2 (d measures_positive);
                     CREATE TYPE measures_mood AS ENUM ('a', 'b');",
                )
                .await
                .expect("tables of the measure");
            let mut values = Vec::new();
            for sql in cases {
                values.push(match session.client.prepare(&sql).await {
                    Ok(statement) if statement.columns().is_empty() => "no column".to_string(),
                    Ok(statement) => {
                        let mut columns = Vec::new();
                        for column in statement.columns() {
                            let origin = match (column.table_oid(), column.column_id()) {
                                (Some(table), Some(number)) => format!(
                                    "{}.{number}",
                                    first_row(
                                        &session.client,
                                        &format!("SELECT {table}::regclass")
                                    )
                                    .await
                                ),
                                _ => "-".to_string(),
                            };
                            columns.push(format!(
                                "{} {} (oid {}, {origin})",
                                column.name(),
                                column.type_().name(),
                                column.type_().oid()
                            ));
                        }
                        columns.join("; ")
                    }
                    Err(error) => error_text(&error),
                });
            }
            values
        },
    )
    .await;
}

/// Expression that tells, by its value or its error, whether a transaction
/// is open: `now()` is the start of the transaction, `statement_timestamp()`
/// that of the statement, the same outside of a transaction.
const IN_TRANSACTION: &str = "SELECT now() <> statement_timestamp()";

/// Transaction state read by `IN_TRANSACTION` after each step of a
/// transaction that fails.
async fn transaction_state() {
    let steps = [
        "(none)",
        "BEGIN",
        "SELECT 1",
        "SELECT 1 / 0",
        "SELECT 1 (after the error)",
        "ROLLBACK",
        "BEGIN; SELECT 1 / 0 (one text)",
        "ROLLBACK",
        "START TRANSACTION READ ONLY",
        "COMMIT",
    ];
    on_every_server(
        "Transaction state, by now() <> statement_timestamp()",
        "After",
        &steps,
        |port, cases| async move {
            let session = connect(port).await;
            let mut values = Vec::new();
            for step in cases {
                let sql = match step.as_str() {
                    "(none)" => None,
                    "SELECT 1 (after the error)" => Some("SELECT 1"),
                    "BEGIN; SELECT 1 / 0 (one text)" => Some("BEGIN; SELECT 1 / 0"),
                    other => Some(other),
                };
                let answer = match sql {
                    Some(sql) => match session.client.simple_query(sql).await {
                        Ok(_) => "ok".to_string(),
                        Err(error) => error_text(&error),
                    },
                    None => "-".to_string(),
                };
                tokio::time::sleep(Duration::from_millis(2)).await;
                let state = first_row(&session.client, IN_TRANSACTION).await;
                values.push(format!("{answer}; state: {state}"));
            }
            values
        },
    )
    .await;
}

/// Cancellation of a running statement through `CancelToken`, then the end
/// of a session by `pg_terminate_backend` from a second connection.
async fn cancellation() {
    let cases = [
        "pg_sleep(5) cancelled after 300 ms: answer",
        "time to the answer",
        "SELECT 1 after the cancellation",
        "transaction state after a cancellation inside BEGIN",
        "pg_terminate_backend: answer of the running statement",
        "client closed after the termination",
    ];
    on_every_server(
        "Cancellation and termination",
        "Measure",
        &cases,
        |port, _| async move {
            let mut values = Vec::new();
            let session = connect(port).await;
            let token = session.client.cancel_token();
            let canceller = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                token.cancel_query(NoTls).await
            });
            let start = Instant::now();
            let answer = session.client.simple_query("SELECT pg_sleep(5)").await;
            let elapsed = start.elapsed();
            let cancel = canceller.await.expect("canceller");
            values.push(match answer {
                Ok(_) => "ok".to_string(),
                Err(error) => format!("{}; cancel: {cancel:?}", error_text(&error)),
            });
            values.push(format!("{} ms", elapsed.as_millis()));
            values.push(first_row(&session.client, "SELECT 1").await);

            session.client.simple_query("BEGIN").await.expect("BEGIN");
            let token = session.client.cancel_token();
            let canceller = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                token.cancel_query(NoTls).await
            });
            let _ = session.client.simple_query("SELECT pg_sleep(5)").await;
            let _ = canceller.await;
            values.push(first_row(&session.client, IN_TRANSACTION).await);
            let _ = session.client.simple_query("ROLLBACK").await;

            let pid = first_row(&session.client, "SELECT pg_backend_pid()").await;
            let other = connect(port).await;
            let terminator = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                first_row(
                    &other.client,
                    &format!("SELECT pg_terminate_backend({pid})"),
                )
                .await
            });
            let answer = session.client.simple_query("SELECT pg_sleep(5)").await;
            let _ = terminator.await;
            values.push(match answer {
                Ok(_) => "ok".to_string(),
                Err(error) => error_text(&error),
            });
            values.push(session.client.is_closed().to_string());
            values
        },
    )
    .await;
}

/// Statements whose count of rows `CommandComplete` gives.
const OUTCOMES: &[&str] = &[
    "CREATE TABLE measures_outcome (a int PRIMARY KEY, b text)",
    "INSERT INTO measures_outcome VALUES (1, 'a'), (2, 'b'), (3, 'c')",
    "UPDATE measures_outcome SET b = 'x' WHERE a > 1",
    "UPDATE measures_outcome SET b = 'x' WHERE a > 10",
    "MERGE INTO measures_outcome t USING (VALUES (3), (4)) s(a) ON t.a = s.a WHEN MATCHED THEN UPDATE SET b = 'm' WHEN NOT MATCHED THEN INSERT VALUES (s.a, 'n')",
    "INSERT INTO measures_outcome VALUES (5, 'e') RETURNING a",
    "SELECT * FROM measures_outcome",
    "DELETE FROM measures_outcome WHERE a = 1",
    "SELECT 1; SELECT 2, 3",
    "TRUNCATE measures_outcome",
    "DROP TABLE measures_outcome",
];

/// Count of each statement of `OUTCOMES`, as the simple protocol gives it.
async fn write_outcomes() {
    on_every_server(
        "Counts of CommandComplete",
        "Statement",
        OUTCOMES,
        |port, cases| async move {
            let session = connect(port).await;
            let _ = session
                .client
                .batch_execute("DROP TABLE IF EXISTS measures_outcome")
                .await;
            let mut values = Vec::new();
            for sql in cases {
                values.push(counts(&session.client, &sql).await);
            }
            values
        },
    )
    .await;
}

/// Statements that send notices, read once each statement has ended.
const NOTICES: &[&str] = &[
    "DO $$ BEGIN RAISE NOTICE 'hello %', 1; END $$",
    "DO $$ BEGIN RAISE WARNING 'careful'; END $$",
    "DROP TABLE IF EXISTS measures_missing",
    "SET client_min_messages = warning",
    "DO $$ BEGIN RAISE NOTICE 'hidden'; END $$",
    "RESET client_min_messages",
    "SELECT 1",
];

/// Notices of each statement of `NOTICES`, received from the connection.
async fn notices() {
    on_every_server(
        "Notices, received asynchronously",
        "Statement",
        NOTICES,
        |port, cases| async move {
            let mut session = connect(port).await;
            let mut values = Vec::new();
            for sql in cases {
                let answer = match session.client.simple_query(&sql).await {
                    Ok(_) => String::new(),
                    Err(error) => format!("{}; ", error_text(&error)),
                };
                // The notices come before the end of the statement: they
                // are in the channel once its answer has come.
                tokio::time::sleep(Duration::from_millis(20)).await;
                let mut received = Vec::new();
                while let Ok(notice) = session.notices.try_recv() {
                    received.push(notice);
                }
                values.push(format!(
                    "{answer}{}",
                    if received.is_empty() {
                        "none".to_string()
                    } else {
                        received.join(" / ")
                    }
                ));
            }
            values
        },
    )
    .await;
}

/// Statements that fail, for the fields of their error.
const ERRORS: &[&str] = &[
    "SELEC 1",
    "SELECT nope",
    "SELECT 'é', 'ü', nope",
    "SELECT 1\nFROM nowhere",
    "INSERT INTO measures_unique VALUES (1)",
    "SELECT 1 / 0",
    "SELECT measures_fail()",
];

/// Code, message, detail, hint and position of the error of each statement
/// of `ERRORS`.
async fn error_fields() {
    on_every_server(
        "Fields of the errors",
        "Statement",
        ERRORS,
        |port, cases| async move {
            let session = connect(port).await;
            session
                .client
                .batch_execute(
                    "DROP TABLE IF EXISTS measures_unique;
                     CREATE TABLE measures_unique (a int PRIMARY KEY);
                     INSERT INTO measures_unique VALUES (1);
                     CREATE OR REPLACE FUNCTION measures_fail() RETURNS int LANGUAGE plpgsql AS
                     $$ BEGIN RETURN (SELECT nope FROM measures_unique); END $$;",
                )
                .await
                .expect("tables of the measure");
            let mut values = Vec::new();
            for sql in cases {
                values.push(match session.client.simple_query(&sql).await {
                    Ok(_) => "ok".to_string(),
                    Err(error) => match error.as_db_error() {
                        Some(db) => {
                            let position = match db.position() {
                                Some(ErrorPosition::Original(at)) => format!("position {at}"),
                                Some(ErrorPosition::Internal { position, query }) => {
                                    format!("internal position {position} in \"{query}\"")
                                }
                                None => "no position".to_string(),
                            };
                            format!(
                                "{} {}; detail: {}; hint: {}; {position}; where: {}",
                                db.code().code(),
                                db.message(),
                                db.detail().unwrap_or("-"),
                                db.hint().unwrap_or("-"),
                                db.where_().unwrap_or("-")
                            )
                        }
                        None => error_text(&error),
                    },
                });
            }
            values
        },
    )
    .await;
}

/// Statements run one after the other on a session made read-only, each
/// with its answer.
const READ_ONLY: &[&str] = &[
    "SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY",
    "CREATE TABLE measures_ro (a int)",
    "CREATE TEMPORARY TABLE measures_ro_temp (a int)",
    "INSERT INTO measures_ro_temp VALUES (1)",
    "SELECT nextval('measures_ro_sequence')",
    "BEGIN READ WRITE; CREATE TABLE measures_ro (a int); ROLLBACK",
    "SELECT set_config('default_transaction_read_only', 'off', false)",
    "CREATE TABLE measures_ro (a int)",
    "DROP TABLE measures_ro",
    "SET default_transaction_read_only = on",
    "SET default_transaction_read_only = off",
    "SHOW default_transaction_read_only",
];

/// Answers of the statements of `READ_ONLY`, in order.
async fn read_only() {
    on_every_server(
        "Read-only session",
        "Statement",
        READ_ONLY,
        |port, cases| async move {
            let session = connect(port).await;
            let _ = session
                .client
                .batch_execute(
                    "DROP TABLE IF EXISTS measures_ro;
                     CREATE SEQUENCE IF NOT EXISTS measures_ro_sequence;",
                )
                .await;
            let mut values = Vec::new();
            for sql in cases {
                values.push(match session.client.simple_query(&sql).await {
                    Ok(messages) => messages
                        .iter()
                        .find_map(|message| match message {
                            SimpleQueryMessage::Row(row) => row.get(0).map(str::to_string),
                            _ => None,
                        })
                        .unwrap_or_else(|| "ok".to_string()),
                    Err(error) => error_text(&error),
                });
            }
            values
        },
    )
    .await;
}

/// Identity of each server: `version()`, `server_version_num`, encoding
/// and settings the values depend on.
async fn identity() {
    let cases = [
        "SELECT version()",
        "SHOW server_version_num",
        "SHOW server_encoding",
        "SHOW client_encoding",
        "SHOW standard_conforming_strings",
        "SHOW TimeZone",
        "SHOW DateStyle",
        "SHOW IntervalStyle",
        "SHOW extra_float_digits",
        "SHOW password_encryption",
        "SHOW ssl",
        "SELECT current_setting('application_name')",
    ];
    on_every_server("Identity", "Statement", &cases, |port, cases| async move {
        let session = connect(port).await;
        let mut values = Vec::new();
        for sql in cases {
            values.push(first_row(&session.client, &sql).await);
        }
        values
    })
    .await;
}

/// Statements run by the prototype of the way (c), each with its count,
/// error and transaction state.
const EXTENDED: &[&str] = &[
    "SHOW TimeZone",
    "EXPLAIN SELECT 1",
    "VACUUM measures_origin",
    "CREATE DATABASE measures_db",
    "DROP DATABASE measures_db",
    "LISTEN measures_channel",
    "DO $$ BEGIN RAISE NOTICE 'x'; END $$",
    "BEGIN",
    "SELECT 1 / 0",
    "SELECT 1",
    "ROLLBACK",
    "SELECT 1; SELECT 2",
    "COPY (SELECT 1) TO STDOUT",
    "",
];

/// Times a statement takes, in microseconds per statement, over `RUNS`
/// runs, by way: the simple protocol alone, (a) `prepare` then the simple
/// protocol then the query of the transaction state, (c) one round trip of
/// the prototype.
const RUNS: u32 = 1000;

/// Rows of the large result read by each way.
const LARGE: &str =
    "SELECT i, md5(i::text), now() + i * interval '1 second' FROM generate_series(1, 1000000) i";

/// The prototype of the way (c) against the way (a): the same text of the
/// values, the statements it runs, the time of a statement and of a large
/// result, the text of `money`.
async fn protocols() {
    let mut cases: Vec<String> = VALUES
        .iter()
        .map(|expression| format!("same text: {expression}"))
        .collect();
    cases.extend(EXTENDED.iter().map(|sql| format!("(c) runs: {sql}")));
    cases.extend([
        format!("small statement, simple protocol alone, µs ({RUNS} runs)"),
        "small statement, (a) prepare + simple + state, µs".to_string(),
        "small statement, (c) one round trip with state, µs".to_string(),
        "1,000,000 rows, (a) prepare + simple stream, ms".to_string(),
        "1,000,000 rows, (c) extended as text, ms".to_string(),
        "money: scale(1::money::numeric)".to_string(),
        "money: texts, lc_monetary en_US.utf8".to_string(),
        "money: plain decimals read from them".to_string(),
        "money: texts, lc_monetary C".to_string(),
        "money: plain decimals read from them (C)".to_string(),
    ]);
    let cases: Vec<&str> = cases.iter().map(String::as_str).collect();
    on_every_server("Protocols: (a) prepare then simple, (c) prototype", "Measure", &cases, |port, _| async move {
        let session = connect(port).await;
        let mut wire = Wire::connect(port).await;
        let mut values = Vec::new();
        for expression in VALUES {
            let sql = format!("SELECT {expression}");
            let simple = first_row(&session.client, &sql).await;
            let answer = wire.run(&sql).await;
            let extended = match (&answer.error, answer.rows.first()) {
                (Some(error), _) => error.clone(),
                (None, Some(row)) => row.iter().map(|value| value.clone().unwrap_or_else(|| "NULL".to_string())).collect::<Vec<_>>().join(" | "),
                (None, None) => "no row".to_string(),
            };
            values.push(if simple == extended { "same".to_string() } else { format!("simple {simple}; extended {extended}") });
        }
        let _ = session.client.batch_execute("CREATE TABLE IF NOT EXISTS measures_origin (a int4 NOT NULL, b text)").await;
        for sql in EXTENDED {
            let answer = wire.run(sql).await;
            values.push(format!(
                "{}; columns {}; rows {}; state {}",
                answer.error.clone().or(answer.tag.clone()).unwrap_or_else(|| "no tag".to_string()),
                answer.columns.iter().map(|column| format!("{} ({}, {}.{})", column.name, column.type_oid, column.table_oid, column.column_id)).collect::<Vec<_>>().join(", "),
                answer.rows.len(),
                answer.status
            ));
        }
        let small = "SELECT a, b FROM measures_origin WHERE a = 1";
        let start = Instant::now();
        for _ in 0..RUNS {
            session.client.simple_query(small).await.expect("simple");
        }
        values.push(format!("{:.0}", start.elapsed().as_micros() as f64 / f64::from(RUNS)));
        let start = Instant::now();
        for _ in 0..RUNS {
            session.client.prepare(small).await.expect("prepare");
            session.client.simple_query(small).await.expect("simple");
            session.client.simple_query(IN_TRANSACTION).await.expect("state");
        }
        values.push(format!("{:.0}", start.elapsed().as_micros() as f64 / f64::from(RUNS)));
        let start = Instant::now();
        for _ in 0..RUNS {
            wire.run(small).await;
        }
        values.push(format!("{:.0}", start.elapsed().as_micros() as f64 / f64::from(RUNS)));

        let start = Instant::now();
        session.client.prepare(LARGE).await.expect("prepare");
        let stream = session.client.simple_query_raw(LARGE).await.expect("stream");
        futures_util::pin_mut!(stream);
        let (mut rows, mut bytes) = (0usize, 0usize);
        while let Some(message) = stream.next().await {
            if let SimpleQueryMessage::Row(row) = message.expect("row") {
                rows += 1;
                for index in 0..row.len() {
                    bytes += row.get(index).map_or(0, str::len);
                }
            }
        }
        values.push(format!("{} ({rows} rows, {bytes} bytes)", start.elapsed().as_millis()));
        let start = Instant::now();
        let (rows, bytes) = wire.count(LARGE).await;
        values.push(format!("{} ({rows} rows, {bytes} bytes)", start.elapsed().as_millis()));

        let money = "SELECT 1234.5::money, (-5)::money, 0::money, 9::money, (-1000)::money, 0.01::money";
        let scale: usize = first_row(&session.client, "SELECT scale(1::money::numeric)").await.parse().expect("scale");
        values.push(scale.to_string());
        for locale in ["en_US.utf8", "C"] {
            let _ = session.client.batch_execute(&format!("SET lc_monetary = '{locale}'")).await;
            let texts = first_row(&session.client, money).await;
            let decimals: Vec<String> = texts.split(" | ").map(|text| protocol::money_decimal(text, scale)).collect();
            values.push(texts);
            values.push(decimals.join(" | "));
        }
        values
    })
    .await;
}

/// Ways of opening a connection measured by `connections`: a label, then
/// the account, its password, the use of TLS, the name checked against the
/// certificate, and whether the certificate of authority is given.
const CONNECTIONS: &[(&str, &str, &str, Mode, &str, bool)] = &[
    (
        "postgres, trust, without TLS",
        "postgres",
        "",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "postgres, require",
        "postgres",
        "",
        Mode::Require,
        "127.0.0.1",
        false,
    ),
    (
        "postgres, verify-ca",
        "postgres",
        "",
        Mode::VerifyCa,
        "127.0.0.1",
        true,
    ),
    (
        "postgres, verify-ca, wrong name",
        "postgres",
        "",
        Mode::VerifyCa,
        "wrong.example",
        true,
    ),
    (
        "postgres, verify-full",
        "postgres",
        "",
        Mode::VerifyFull,
        "127.0.0.1",
        true,
    ),
    (
        "postgres, verify-full, name localhost",
        "postgres",
        "",
        Mode::VerifyFull,
        "localhost",
        true,
    ),
    (
        "postgres, verify-full, wrong name",
        "postgres",
        "",
        Mode::VerifyFull,
        "wrong.example",
        true,
    ),
    (
        "postgres, verify-full, without the authority",
        "postgres",
        "",
        Mode::VerifyFull,
        "127.0.0.1",
        false,
    ),
    (
        "measures_tls (hostssl), without TLS",
        "measures_tls",
        "tls",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_tls (hostssl), require",
        "measures_tls",
        "tls",
        Mode::Require,
        "127.0.0.1",
        false,
    ),
    (
        "measures_scram, without TLS",
        "measures_scram",
        "scram",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_scram, wrong password",
        "measures_scram",
        "nope",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_scram, require",
        "measures_scram",
        "scram",
        Mode::Require,
        "127.0.0.1",
        false,
    ),
    (
        "measures_md5",
        "measures_md5",
        "md5",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_md5, wrong password",
        "measures_md5",
        "nope",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_password (clear)",
        "measures_password",
        "password",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_password, wrong password",
        "measures_password",
        "nope",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "measures_ghost (scram-sha-256, no such account)",
        "measures_ghost",
        "ghost",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
    (
        "nobody (trust, no such account)",
        "nobody",
        "",
        Mode::Disable,
        "127.0.0.1",
        false,
    ),
];

/// Certificate of authority written by `servers.sh`.
const AUTHORITY: &str = "target/postgresql-measures/tls/ca.pem";

/// Options of the prototype for a line of `CONNECTIONS` on `port`.
fn options(port: u16, line: &(&str, &str, &str, Mode, &str, bool)) -> Options {
    let (_, user, password, mode, host_name, authority) = *line;
    Options {
        port,
        host_name: host_name.to_string(),
        user: user.to_string(),
        database: "postgres".to_string(),
        password: password.to_string(),
        mode,
        authority: authority.then(|| PathBuf::from(AUTHORITY)),
    }
}

/// Cancels `SELECT pg_sleep(5)` on a connection opened as `options`, 300 ms
/// after it started, by a cancel request sent with TLS or not (`mode`):
/// the answer of the statement and its time.
async fn cancel_through(options: Options, mode: Mode) -> String {
    let mut wire = match Wire::open(options).await {
        Ok(wire) => wire,
        Err(error) => return error,
    };
    let cancel = wire.canceller(mode);
    let canceller = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        cancel.await
    });
    let start = Instant::now();
    let answer = wire.run("SELECT pg_sleep(5)").await;
    let elapsed = start.elapsed().as_millis();
    let sent = canceller.await.expect("canceller");
    format!(
        "{} after {elapsed} ms; request: {}",
        answer.error.unwrap_or_else(|| "not cancelled".to_string()),
        sent.err().unwrap_or_else(|| "sent".to_string())
    )
}

/// The ways of opening a connection of `CONNECTIONS`, then the
/// cancellations with and without TLS, through the prototype.
async fn connections() {
    let mut cases: Vec<&str> = CONNECTIONS.iter().map(|line| line.0).collect();
    cases.extend([
        "cancel a TLS session, request with TLS",
        "cancel a TLS session, request without TLS",
        "cancel a session of measures_tls (hostssl), request without TLS",
    ]);
    on_every_server("Connections: TLS, authentication, cancellation", "Connection", &cases, |port, _| async move {
        let mut values = Vec::new();
        for line in CONNECTIONS {
            values.push(match Wire::open(options(port, line)).await {
                Ok(mut wire) => {
                    let answer = wire
                        .run("SELECT ssl, version, cipher FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
                        .await;
                    let ssl = answer
                        .rows
                        .first()
                        .map(|row| row.iter().map(|value| value.clone().unwrap_or_else(|| "NULL".to_string())).collect::<Vec<_>>().join(" "))
                        .unwrap_or_default();
                    format!("ok, {}; ssl: {ssl}", wire.authentication)
                }
                Err(error) => error,
            });
        }
        let tls = options(port, &CONNECTIONS[1]);
        values.push(cancel_through(tls.clone(), Mode::Require).await);
        values.push(cancel_through(tls, Mode::Disable).await);
        values.push(cancel_through(options(port, &CONNECTIONS[9]), Mode::Disable).await);
        values
    })
    .await;
}

#[tokio::main]
async fn main() {
    let measure = std::env::args().nth(1);
    let all = measure.is_none();
    let wants = |name: &str| all || measure.as_deref() == Some(name);
    if wants("identity") {
        identity().await;
    }
    if wants("values") {
        value_texts().await;
    }
    if wants("columns") {
        described_columns().await;
    }
    if wants("transactions") {
        transaction_state().await;
    }
    if wants("cancellation") {
        cancellation().await;
    }
    if wants("outcomes") {
        write_outcomes().await;
    }
    if wants("notices") {
        notices().await;
    }
    if wants("errors") {
        error_fields().await;
    }
    if wants("read-only") {
        read_only().await;
    }
    if wants("protocols") {
        protocols().await;
    }
    if wants("connections") {
        connections().await;
    }
    if wants("corpus") {
        dialect::corpus().await;
    }
    if wants("keywords") {
        dialect::keywords().await;
    }
    if wants("catalogs") {
        catalog::columns().await;
    }
    if wants("inventory") {
        catalog::inventory().await;
    }
    if wants("postgis") {
        catalog::postgis().await;
    }
    if wants("encodings") {
        encodings::encodings().await;
    }
    if wants("pgbouncer") {
        pgbouncer::pgbouncer().await;
    }
}
