//! Tests of the ClickHouse connector on the development servers of
//! `compose.yaml`, on their demo database `analytics`
//! (`servers/clickhouse/demo.sql`) or in a database of their own: what
//! ClickHouse alone has (its sessions over HTTP, its types, its mutations,
//! the details of its tables, a failure after the first rows, TLS on its
//! own port). What every engine promises is tested by the contract suite
//! (`tests/integration/contract/`).
//!
//! Ignored by default, as they require these servers started
//! (`docker compose up --detach --wait`). To run them:
//! `cargo test -p prisme-connectors --features test-servers --lib clickhouse::tests -- --include-ignored`.

use std::time::{Duration, Instant};

use indoc::indoc;
use prisme_dialects::verb::StatementVerb;

use super::driver::DRIVER;
use super::link::Link;
use super::run;
use crate::api::{
    ConnectorError, Driver, Namespace, OpenOptions, Rows, Session, Settings, TlsMode, ZonedText,
};
use crate::catalog::{ColumnExpressionKind, ObjectInfo, ObjectKind, TableDetails};
use crate::columns::TypeFamily;
use crate::failure::{ConnectFailure, FailureCause};
use crate::outcome::StatementOutcome;
use crate::server::ServerTarget;
use crate::test_servers::{CLICKHOUSE_SERVERS, Server};

/// The demo database of the servers.
const DEMO: &str = "analytics";

/// From the port in clear of a development server to its port over TLS.
const TO_TLS_PORT: u16 = 320;

/// Authority that signed the certificate of the servers, made on their
/// first start (`compose.yaml`).
const AUTHORITY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../servers/tls/authority.pem"
);

/// Opens a session on the database `database` of `server`.
async fn open(server: &Server, database: &str) -> Box<dyn Session> {
    open_with(server, database, OpenOptions::default()).await
}

/// Opens a session on the database `database` of `server`, with `options`.
async fn open_with(server: &Server, database: &str, options: OpenOptions) -> Box<dyn Session> {
    DRIVER
        .open(&server.source(database), options)
        .await
        .unwrap_or_else(|error| panic!("{}: {error}", server.name))
}

/// Rows of `rows`, read to their end.
async fn read(rows: &mut (dyn Rows<'_> + '_)) -> Result<Vec<Vec<Option<String>>>, ConnectorError> {
    let mut read = Vec::new();
    while let Some(row) = rows.next_row().await? {
        read.push(row);
    }
    Ok(read)
}

/// Rows of `sql`, read to their end.
async fn rows_of(session: &mut dyn Session, sql: &str) -> Vec<Vec<Option<String>>> {
    let mut rows = session
        .execute(sql)
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    read(rows.as_mut()).await.unwrap()
}

/// Outcome of `sql`, of verb `verb`.
async fn outcome_of(session: &mut dyn Session, sql: &str, verb: StatementVerb) -> StatementOutcome {
    let mut rows = session
        .execute(sql)
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    read(rows.as_mut()).await.unwrap();
    rows.outcome(verb)
}

/// Code of the exception of the server in `error`.
fn code(error: &ConnectorError) -> String {
    match error.cause() {
        FailureCause::Engine(answer) => answer.code.clone(),
        other => panic!("not an answer of the server: {other:?}"),
    }
}

/// `text` as a value of a row.
fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn writes_the_values_as_the_server_does() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        for (expression, expected, family) in [
            (
                "toUInt256('115792089237316195423570985008687907853269984665640564039457584007913129639935')",
                Some(
                    "115792089237316195423570985008687907853269984665640564039457584007913129639935",
                ),
                TypeFamily::Integer,
            ),
            ("CAST(NULL, 'Nullable(Int32)')", None, TypeFamily::Integer),
            ("'\\\\N'", Some("\\N"), TypeFamily::Text),
            (
                "'a\\tb\\nc\\\\d\\r\\'é€'",
                Some("a\tb\nc\\d\r'é€"),
                TypeFamily::Text,
            ),
            ("'__exception__'", Some("__exception__"), TypeFamily::Text),
            ("unhex('00FF80')", Some("0x00FF80"), TypeFamily::Text),
            ("1e-7", Some("0.0000001"), TypeFamily::Float),
            ("toDecimal64(1.5, 4)", Some("1.5"), TypeFamily::Decimal),
            ("true", Some("true"), TypeFamily::Boolean),
            (
                "toDateTime64('2026-01-02 03:04:05.678', 3, 'UTC')",
                Some("2026-01-02 03:04:05.678"),
                TypeFamily::Datetime,
            ),
            ("[1, NULL, 3]", Some("[1,NULL,3]"), TypeFamily::List),
            ("(1, 'a')", Some("(1,'a')"), TypeFamily::Struct),
            ("map('a', 1)", Some("{'a':1}"), TypeFamily::Map),
            ("toIPv6('::1')", Some("::1"), TypeFamily::Network),
            (
                "toLowCardinality(toNullable('x'))",
                Some("x"),
                TypeFamily::Text,
            ),
        ] {
            let sql = format!("SELECT {expression} AS v");
            let mut rows = session.execute(&sql).await.unwrap();
            let column = rows.columns()[0].clone();
            let values = read(rows.as_mut()).await.unwrap();
            drop(rows);
            assert_eq!(
                values,
                [[expected.map(String::from)]],
                "{}: {sql}",
                server.name
            );
            assert_eq!(column.name, "v");
            assert_eq!(column.type_info.family, family, "{}: {sql}", server.name);
        }
        session.close().await;
    }
}

/// Every row is there, whatever its text: empty, the mark of an exception,
/// or the totals after them.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_the_empty_rows_from_the_line_before_the_totals() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        let sql = "SELECT s FROM values('s String', 'a', '', '__exception__', '') ORDER BY s";
        let values: Vec<_> = rows_of(session.as_mut(), sql).await.concat();
        assert_eq!(
            values,
            [some(""), some(""), some("__exception__"), some("a")],
            "{}",
            server.name
        );
        let sql = indoc! {"
            SELECT number % 2 AS k, count() AS n FROM numbers(5)
            GROUP BY k WITH TOTALS ORDER BY k
        "};
        assert_eq!(
            rows_of(session.as_mut(), sql).await,
            [["0", "3"], ["1", "2"], ["0", "5"]].map(|row| row.map(some)),
            "{}",
            server.name
        );
        session.close().await;
    }
}

/// A result cut by a failure never ends as a whole one.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_a_failure_after_the_first_rows() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        let sql = "SELECT throwIf(number = 3000000) AS v FROM numbers(4000000)";
        let mut rows = session.execute(sql).await.unwrap();
        let mut seen = 0;
        let error = loop {
            match rows.next_row().await {
                Ok(Some(_)) => seen += 1,
                Ok(None) => panic!("{}: a cut result reads as a whole one", server.name),
                Err(error) => break error,
            }
        };
        assert!(seen > 0 && seen <= 3_000_000, "{}: {seen}", server.name);
        assert_eq!(code(&error), "395", "{}: {error}", server.name);
        rows.discard().await;
        assert_eq!(rows_of(session.as_mut(), "SELECT 1").await, [[some("1")]]);
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_the_character_of_a_syntax_error() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        let sql = "SELECT 'éé€' AS a, 2 AS b WHERE )";
        let Err(error) = session.execute(sql).await else {
            panic!("{}: read", server.name);
        };
        let FailureCause::Engine(answer) = error.cause() else {
            panic!("{}: {error}", server.name);
        };
        assert_eq!(answer.name, "SYNTAX_ERROR");
        assert!(!answer.message.contains("(version"), "{}", answer.message);
        let place = sql.chars().position(|character| character == ')').unwrap() + 1;
        assert_eq!(
            answer.position,
            u32::try_from(place).ok(),
            "{}",
            server.name
        );
        session.close().await;
    }
}

/// The settings and the temporary tables stay from one statement to the
/// next; once the server forgets the session, its statements fail: none
/// runs in a new one, without them.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn keeps_its_session_and_tells_its_loss() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        rows_of(session.as_mut(), "SET max_block_size = 1234").await;
        rows_of(session.as_mut(), "CREATE TEMPORARY TABLE kept (a Int32)").await;
        rows_of(session.as_mut(), "INSERT INTO kept VALUES (7)").await;
        assert_eq!(
            rows_of(
                session.as_mut(),
                "SELECT a, getSetting('max_block_size') FROM kept"
            )
            .await,
            [[some("7"), some("1234")]],
            "{}",
            server.name
        );
        assert!(session.transaction_state(true).await.is_ok());
        session.canceller().terminate().await.unwrap();
        assert!(session.execute("SELECT a FROM kept").await.is_err());
        assert!(
            session.transaction_state(true).await.is_err(),
            "{}",
            server.name
        );
        session.close().await;
    }
}

/// A result left before its end stops its statement on the server, and the
/// session takes the next one at once.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn stops_the_statement_of_a_result_left() {
    const ENDLESS: &str = "SELECT number, 'left' FROM system.numbers";
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, "").await;
        for discarded in [true, false] {
            let started = Instant::now();
            let mut rows = session.execute(ENDLESS).await.unwrap();
            assert!(rows.next_row().await.unwrap().is_some());
            if discarded {
                rows.discard().await;
            } else {
                drop(rows);
            }
            let left = "SELECT count() FROM system.processes WHERE query LIKE '%, \\'left\\' FROM system.numbers' AND query_id != queryID()";
            assert_eq!(
                rows_of(session.as_mut(), left).await,
                [[some("0")]],
                "{}",
                server.name
            );
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{}",
                server.name
            );
        }
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_what_a_statement_did() {
    for server in CLICKHOUSE_SERVERS {
        server
            .with_database("clickhouse_outcomes", async |target| {
                let mut session = open(&server, &target.settings.database_name).await;
                rows_of(
                    session.as_mut(),
                    "CREATE TABLE t (a UInt64, b String) ENGINE = MergeTree ORDER BY a",
                )
                .await;
                let insert = "INSERT INTO t SELECT number, toString(number) FROM numbers(3000000)";
                let inserted = outcome_of(session.as_mut(), insert, StatementVerb::Insert).await;
                assert_eq!(inserted.affected, Some(3_000_000), "{}", server.name);
                let exact = server.name != "clickhouse-oldest";
                assert_eq!(
                    inserted.counts.inserted.is_some(),
                    exact,
                    "{}: {inserted:?}",
                    server.name
                );

                let read = outcome_of(
                    session.as_mut(),
                    "SELECT max(b) FROM t",
                    StatementVerb::Other,
                )
                .await
                .read
                .unwrap_or_else(|| panic!("{}: nothing read", server.name));
                assert_eq!(read.rows, 3_000_000, "{}", server.name);

                let update = "ALTER TABLE t UPDATE b = repeat(b, 2) WHERE sipHash64(a) % 2 = 0";
                let started = outcome_of(session.as_mut(), update, StatementVerb::Update).await;
                assert!(started.started_only, "{}", server.name);
                assert_eq!(started.affected, None);
                let waited = format!("{update} SETTINGS mutations_sync = 1");
                let done = outcome_of(session.as_mut(), &waited, StatementVerb::Update).await;
                assert!(!done.started_only, "{}", server.name);
                rows_of(session.as_mut(), "SET mutations_sync = 1").await;
                let done = outcome_of(session.as_mut(), update, StatementVerb::Update).await;
                assert!(!done.started_only, "{}", server.name);
                session.close().await;
            })
            .await;
    }
}

/// The write mode of a session cannot be lifted by a statement; a setting
/// still passes.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn stays_read_only() {
    let options = OpenOptions {
        read_only: true,
        ..OpenOptions::default()
    };
    for server in CLICKHOUSE_SERVERS {
        let mut session = open_with(&server, DEMO, options.clone()).await;
        for sql in [
            "INSERT INTO countries VALUES ('XX', 'X', 'Asia')",
            "SET readonly = 0",
            "ALTER TABLE countries DELETE WHERE 1",
        ] {
            let Err(error) = session.execute(sql).await else {
                panic!("{}: {sql} passes", server.name);
            };
            assert_eq!(code(&error), "164", "{}: {sql}", server.name);
        }
        rows_of(session.as_mut(), "SET max_threads = 1").await;
        session.close().await;
    }
}

/// An account in `readonly = 1` refuses any setting: its session opens all
/// the same, reads, stops its statements and ends.
#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn opens_for_an_account_that_refuses_the_settings() {
    for server in CLICKHOUSE_SERVERS {
        let admin = server.target("");
        run(&admin, "DROP USER IF EXISTS test_limited").await;
        run(
            &admin,
            "CREATE USER test_limited IDENTIFIED WITH no_password SETTINGS readonly = 1",
        )
        .await;
        run(&admin, "GRANT SELECT ON analytics.* TO test_limited").await;
        let mut source = server.source(DEMO);
        let Settings::Server(settings) = &mut source.settings else {
            unreachable!("a server")
        };
        settings.username = "test_limited".to_string();
        let options = OpenOptions {
            read_only: true,
            zoned_text: ZonedText::Utc,
            ..OpenOptions::default()
        };
        let mut session = DRIVER.open(&source, options).await.unwrap();
        assert_eq!(
            rows_of(session.as_mut(), "SELECT count() FROM countries").await,
            [[some("8")]],
            "{}",
            server.name
        );
        let mut catalog = session.catalog();
        let objects = catalog.objects(&Namespace::single(DEMO)).await.unwrap();
        assert!(objects.iter().any(|object| object.name == "visits"));
        catalog.objects(&Namespace(Vec::new())).await.unwrap();
        catalog.details(&Namespace::single(DEMO)).await.unwrap();
        drop(catalog);
        // Without a right on `system.processes`, it stops nothing: a result
        // left closes its connection.
        let started = Instant::now();
        let mut rows = session
            .execute("SELECT a.id FROM visits AS a CROSS JOIN visits AS b")
            .await
            .unwrap();
        assert!(rows.next_row().await.unwrap().is_some());
        rows.discard().await;
        assert_eq!(rows_of(session.as_mut(), "SELECT 1").await, [[some("1")]]);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{}",
            server.name
        );
        run(&admin, "GRANT SELECT ON system.processes TO test_limited").await;
        let canceller = session.canceller();
        let stopping = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            canceller.interrupt().await.unwrap();
        });
        let mut rows = session
            .execute("SELECT sleepEachRow(0.35) FROM countries")
            .await;
        let read = match &mut rows {
            Ok(rows) => read(rows.as_mut()).await.map(drop),
            Err(_) => Err(ConnectorError::MissingVersion),
        };
        assert!(read.is_err(), "{}", server.name);
        drop(rows);
        stopping.await.unwrap();
        session.close().await;
        run(&admin, "DROP USER test_limited").await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn takes_the_time_zone_of_its_options() {
    let sql = "SELECT toString(toDateTime(0)), timezone()";
    for server in CLICKHOUSE_SERVERS {
        for (options, expected) in [
            (
                OpenOptions {
                    time_zone: some("Asia/Tokyo"),
                    ..OpenOptions::default()
                },
                "1970-01-01 09:00:00",
            ),
            (
                OpenOptions {
                    zoned_text: ZonedText::Utc,
                    ..OpenOptions::default()
                },
                "1970-01-01 00:00:00",
            ),
        ] {
            let mut session = open_with(&server, "", options).await;
            let row = rows_of(session.as_mut(), sql).await.concat();
            assert_eq!(
                row[0].as_deref(),
                Some(expected),
                "{}: {row:?}",
                server.name
            );
            session.close().await;
        }
    }
}

/// The object `name` of kind `kind` among `objects`.
fn find<'a>(objects: &'a [ObjectInfo], name: &str, kind: ObjectKind) -> &'a ObjectInfo {
    objects
        .iter()
        .find(|object| object.name == name && object.kind == kind)
        .unwrap_or_else(|| panic!("{name} {kind:?}: {objects:?}"))
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn lists_the_objects_of_the_server_and_of_a_database() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, DEMO).await;
        let mut catalog = session.catalog();
        let databases = catalog.namespaces().await.unwrap();
        let demo = databases
            .iter()
            .find(|database| database.namespace == Namespace::single(DEMO))
            .unwrap();
        assert!(!demo.system);
        assert_eq!(
            demo.comment, "Visits of a shop on the web",
            "{}",
            server.name
        );

        let of_server = catalog.objects(&Namespace(Vec::new())).await.unwrap();
        find(&of_server, "minutes_of", ObjectKind::Function);
        find(&of_server, "analyst", ObjectKind::Role);
        find(&of_server, "reader", ObjectKind::Role);

        let objects = catalog.objects(&Namespace::single(DEMO)).await.unwrap();
        let visits = find(&objects, "visits", ObjectKind::Table);
        assert_eq!(visits.rows, Some(100_000), "{}", server.name);
        assert_eq!(visits.comment, "One line per page seen");
        find(&objects, "sales_by_country", ObjectKind::View);
        find(&objects, "country_names", ObjectKind::Dictionary);
        find(&objects, "daily_visits_feed", ObjectKind::MaterializedView);
        find(&objects, "page_visitors", ObjectKind::MaterializedView);
        let inner = objects
            .iter()
            .find(|object| object.name.starts_with(".inner"))
            .unwrap();
        assert_eq!(inner.parent.as_deref(), Some("page_visitors"));

        let system = catalog.objects(&Namespace::single("system")).await.unwrap();
        find(&system, "tables", ObjectKind::SystemTable);
        drop(catalog);
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reads_the_details_of_the_tables() {
    for server in CLICKHOUSE_SERVERS {
        let mut session = open(&server, DEMO).await;
        let details = session
            .catalog()
            .details(&Namespace::single(DEMO))
            .await
            .unwrap();
        session.close().await;
        let table = |name: &str| -> &TableDetails {
            details.iter().find(|table| table.table == name).unwrap()
        };
        let visits = table("visits");
        let column = |name: &str| {
            let mut columns = visits.columns.iter();
            columns.find(|column| column.name == name).unwrap()
        };
        assert_eq!(
            column("at").codec.as_deref(),
            Some("CODEC(Delta(8), ZSTD(1))"),
            "{}",
            server.name
        );
        assert_eq!(column("at").comment, "Time of the visit");
        let kind = |name: &str| column(name).expression.as_ref().map(|told| told.kind);
        assert_eq!(kind("day"), Some(ColumnExpressionKind::Materialized));
        assert_eq!(kind("seconds"), Some(ColumnExpressionKind::Default));
        assert_eq!(kind("bounced"), Some(ColumnExpressionKind::Alias));
        assert_eq!(kind("country"), None);
        assert!(column("price").nullable && column("referrer").nullable);
        assert!(!column("tags").nullable);
        assert_eq!(
            column("ip").ttl.as_deref(),
            Some("toDateTime(at) + toIntervalYear(10)")
        );

        assert_eq!(visits.storage.as_deref(), Some("MergeTree"));
        assert_eq!(visits.sorting_key.as_deref(), Some("country, page, at"));
        assert_eq!(visits.sparse_primary_key.as_deref(), Some("country, page"));
        assert_eq!(visits.partition_key.as_deref(), Some("toYYYYMM(at)"));
        assert_eq!(
            visits.ttl.as_deref(),
            Some("toDateTime(at) + toIntervalYear(20)")
        );
        let indexes: Vec<_> = visits
            .indexes
            .iter()
            .map(|index| {
                (
                    index.name.as_str(),
                    index.columns.concat(),
                    index.granularity,
                )
            })
            .collect();
        assert_eq!(
            indexes,
            [
                ("by_page", "page".to_string(), Some(4)),
                ("by_referrer", "(lower(referrer))".to_string(), Some(1)),
            ],
            "{}",
            server.name
        );
        assert_eq!(visits.indexes[0].method.as_deref(), Some("set(100)"));
        assert_eq!(visits.projections[0].name, "by_country");
        assert!(
            visits.projections[0]
                .definition
                .contains("GROUP BY country")
        );
        assert_eq!(visits.constraints[0].name, "positive_price");
        assert_eq!(
            visits.constraints[0].definition,
            "CHECK ifNull(price, 0) >= 0"
        );
        assert_eq!(
            table("daily_visits").storage.as_deref(),
            Some("SummingMergeTree")
        );
    }
}

/// Failure of an opening of `target`.
async fn refusal(target: &ServerTarget) -> ConnectFailure {
    use crate::server::ServerEngine;
    let opened = super::driver::ClickhouseServer::connect(target, &OpenOptions::default()).await;
    match opened {
        Ok(_) => panic!("the server lets in"),
        Err(ConnectorError::Connect(failure)) => failure,
        Err(other) => panic!("{other:?}"),
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_why_a_connection_is_refused() {
    for server in CLICKHOUSE_SERVERS {
        let mut stranger = server.target("");
        stranger.settings.username = "nobody".to_string();
        assert!(matches!(
            refusal(&stranger).await,
            ConnectFailure::AccessDenied { .. }
        ));
        assert!(matches!(
            refusal(&server.target("missing")).await,
            ConnectFailure::UnknownDatabase { database, .. } if database == "missing"
        ));
        let clear = refusal(&server.target_with_tls("", TlsMode::Require)).await;
        assert!(
            matches!(clear, ConnectFailure::TlsUnavailable { .. }),
            "{}: {clear:?}",
            server.name
        );
        let mut to_tls = server.target("");
        to_tls.settings.port += TO_TLS_PORT;
        let refused = refusal(&to_tls).await;
        assert!(
            matches!(
                refused,
                ConnectFailure::ServerRefused { .. } | ConnectFailure::Other { .. }
            ),
            "{}: {refused:?}",
            server.name
        );
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn goes_over_tls_when_the_mode_asks() {
    let authority_text = std::fs::read_to_string(AUTHORITY).unwrap();
    for server in CLICKHOUSE_SERVERS {
        let target = |mode, host: &str, authority: &str| {
            let mut target = server.target_with_tls("", mode);
            target.settings.host = host.to_string();
            target.settings.port += TO_TLS_PORT;
            target.settings.tls.authority = authority.to_string();
            target
        };
        for (mode, host) in [
            (TlsMode::Require, "127.0.0.1"),
            (TlsMode::VerifyCa, "127.0.0.1"),
            (TlsMode::VerifyFull, "localhost"),
        ] {
            let authority = if mode == TlsMode::Require {
                ""
            } else {
                authority_text.as_str()
            };
            let link = Link::beside(&target(mode, host, authority)).unwrap();
            let rows = link.rows("SELECT 1").await;
            assert!(rows.is_ok(), "{} {mode:?}: {rows:?}", server.name);
        }
        for (host, authority) in [("127.0.0.1", authority_text.as_str()), ("localhost", "")] {
            let refused = refusal(&target(TlsMode::VerifyFull, host, authority)).await;
            assert!(
                matches!(refused, ConnectFailure::TlsCertificate { .. }),
                "{} {host}: {refused:?}",
                server.name
            );
        }
    }
}
