//! Tests of the PostgreSQL connector on the development servers of
//! `compose.yaml`, on their demo database `warehouse`
//! (`servers/postgresql.sql`) or in a database of their own: what
//! PostgreSQL alone has (schemas, partitions, its types, TLS, its
//! failures). What every engine promises is tested by the contract suite
//! (`tests/integration/contract/`).
//!
//! Ignored by default, as they require these servers started
//! (`docker compose up --detach --wait`). To run them:
//! `cargo test -p prisme-connectors --features test-servers --lib postgresql::tests -- --include-ignored`.

use prisme_dialects::verb::StatementVerb;

use super::driver::{DRIVER, connect};
use crate::api::{
    ConnectorError, Driver, Namespace, OpenOptions, Session, TlsMode, TransactionState,
};
use crate::catalog::{Deferral, ObjectKind, ObjectSubkind, PRIMARY, RowSecurity};
use crate::columns::TypeFamily;
use crate::failure::ConnectFailure;
use crate::test_servers::{POSTGRESQL_SERVERS, Server};

/// The demo database of the servers.
const DEMO: &str = "warehouse";

/// Opens a session on the database `database` of `server`.
async fn open(server: &Server, database: &str) -> Box<dyn Session> {
    DRIVER
        .open(&server.source(database), OpenOptions::default())
        .await
        .unwrap_or_else(|error| panic!("{}: {error}", server.name))
}

/// Rows of `sql`, read to their end.
async fn rows_of(session: &mut dyn Session, sql: &str) -> Vec<Vec<Option<String>>> {
    let mut rows = session.execute(sql).await.unwrap();
    let mut read = Vec::new();
    while let Some(row) = rows.next_row().await.unwrap() {
        read.push(row);
    }
    read
}

/// The schema `schema` of the demo database.
fn demo(schema: &str) -> Namespace {
    Namespace(vec![DEMO.to_string(), schema.to_string()])
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn lists_the_schemas_and_the_objects_of_every_level() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        let mut catalog = session.catalog();
        let schemas = catalog.namespaces().await.unwrap();
        let system = |name: &str| {
            schemas
                .iter()
                .find(|schema| schema.namespace == demo(name))
                .map(|schema| schema.system)
        };
        assert_eq!(system("inventory"), Some(false), "{}", server.name);
        assert_eq!(system("pg_catalog"), Some(true), "{}", server.name);

        let server_objects = catalog.objects(&Namespace(Vec::new())).await.unwrap();
        let warehouse = server_objects
            .iter()
            .find(|object| object.kind == ObjectKind::Database && object.name == DEMO)
            .unwrap();
        assert_eq!(warehouse.comment, "Stock and sales of a warehouse");
        assert!(
            server_objects
                .iter()
                .any(|object| object.kind == ObjectKind::Role && object.name == "reader"),
            "{}",
            server.name
        );

        let database = catalog.objects(&Namespace::single(DEMO)).await.unwrap();
        assert!(
            database
                .iter()
                .any(|object| object.kind == ObjectKind::Extension && object.name == "plpgsql"),
            "{}: {database:?}",
            server.name
        );

        let inventory = catalog.objects(&demo("inventory")).await.unwrap();
        let find = |name: &str, kind: ObjectKind| {
            inventory
                .iter()
                .find(|object| object.name == name && object.kind == kind)
                .unwrap_or_else(|| panic!("{}: {name} {kind:?}: {inventory:?}", server.name))
        };
        assert_eq!(find("product", ObjectKind::Table).comment, "Products sold");
        assert_eq!(find("product", ObjectKind::Table).rows, Some(400));
        find("low_stock", ObjectKind::View);
        find("place_id_seq", ObjectKind::Sequence);
        assert_eq!(
            find("stock_value", ObjectKind::Function).comment,
            "Value of the stock of a place"
        );
        assert_eq!(
            find("unit", ObjectKind::Type).subkind,
            Some(ObjectSubkind::Enumeration)
        );
        assert_eq!(
            find("sku", ObjectKind::Type).subkind,
            Some(ObjectSubkind::Domain)
        );
        assert_eq!(
            find("dimensions", ObjectKind::Type).subkind,
            Some(ObjectSubkind::Composite)
        );
        // The row type of a table is not a type of its own.
        assert!(
            !inventory
                .iter()
                .any(|object| object.kind == ObjectKind::Type && object.name == "product"),
            "{}",
            server.name
        );

        let sales = catalog.objects(&demo("sales")).await.unwrap();
        let order = sales.iter().find(|object| object.name == "order").unwrap();
        assert_eq!(order.kind, ObjectKind::PartitionedTable, "{}", server.name);
        let partition = sales
            .iter()
            .find(|object| object.name == "order_2025")
            .unwrap();
        assert_eq!(
            partition.parent.as_deref(),
            Some("order"),
            "{}",
            server.name
        );
        assert!(
            sales
                .iter()
                .any(|object| object.kind == ObjectKind::MaterializedView
                    && object.name == "sales_by_month"),
            "{}",
            server.name
        );
        drop(catalog);
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reads_the_details_of_the_tables() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        let details = session.catalog().details(&demo("inventory")).await.unwrap();
        let table = |name: &str| details.iter().find(|table| table.table == name).unwrap();

        let product = table("product");
        let id = &product.columns[0];
        assert_eq!(
            (id.name.as_str(), id.column_type.as_str(), id.key.as_str()),
            ("id", "integer", "PRI"),
            "{}",
            server.name
        );
        assert!(id.auto_increment && !id.nullable, "{}", server.name);
        assert_eq!(product.columns[2].column_type, "character varying(120)");
        assert_eq!(product.columns[1].comment, "Stock keeping unit");
        assert_eq!(product.columns[1].key, "UNI", "{}", server.name);
        assert_eq!(product.indexes[0].name, PRIMARY, "{}", server.name);
        let by_name = product
            .indexes
            .iter()
            .find(|index| index.name == "product_name")
            .unwrap();
        assert_eq!(by_name.columns, ["(lower(name::text))"], "{}", server.name);
        assert_eq!(by_name.included, ["price"], "{}", server.name);
        let specs = product
            .indexes
            .iter()
            .find(|index| index.name == "product_specs")
            .unwrap();
        assert_eq!(specs.method.as_deref(), Some("gin"), "{}", server.name);

        let stock = table("stock");
        assert_eq!(stock.indexes[0].columns, ["product_id", "place_id"]);
        let place = stock
            .foreign_keys
            .iter()
            .find(|key| key.referenced_table == "place")
            .unwrap();
        assert_eq!(place.referenced_schema, "inventory");
        assert_eq!(place.referenced_columns, ["id"], "{}", server.name);
        assert_eq!(place.deferral, Some(Deferral::Deferred), "{}", server.name);
        assert!(
            stock
                .constraints
                .iter()
                .any(|constraint| constraint.definition == "CHECK (quantity >= 0::numeric)"),
            "{}: {:?}",
            server.name,
            stock.constraints
        );
        assert_eq!(table("place").row_security, None);

        let sales = session.catalog().details(&demo("sales")).await.unwrap();
        let order = sales.iter().find(|table| table.table == "order").unwrap();
        assert_eq!(
            order.partition_key.as_deref(),
            Some("RANGE (ordered_at)"),
            "{}",
            server.name
        );
        let partition = sales
            .iter()
            .find(|table| table.table == "order_2025")
            .unwrap();
        assert!(
            partition
                .partition_bound
                .as_deref()
                .is_some_and(|bound| bound.starts_with("FOR VALUES FROM ('2025-01-01")),
            "{}: {:?}",
            server.name,
            partition.partition_bound
        );
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn reads_the_row_security_and_its_policies() {
    for server in POSTGRESQL_SERVERS {
        server
            .with_database("row_security", async |target| {
                let database = target.settings.database_name.clone();
                let mut session = open(&server, &database).await;
                for sql in [
                    "CREATE TABLE note (owner text, body text)",
                    "ALTER TABLE note ENABLE ROW LEVEL SECURITY",
                    "CREATE POLICY own ON note FOR SELECT TO reader USING (owner = current_user)",
                    "CREATE RULE keep AS ON DELETE TO note DO INSTEAD NOTHING",
                ] {
                    session.execute(sql).await.unwrap().discard().await;
                }
                let details = session
                    .catalog()
                    .details(&Namespace(vec![database, "public".to_string()]))
                    .await
                    .unwrap();
                let note = &details[0];
                assert_eq!(note.row_security, Some(RowSecurity::Enabled));
                let policy = &note.policies[0];
                assert_eq!(
                    (
                        policy.name.as_str(),
                        policy.command.as_str(),
                        policy.permissive
                    ),
                    ("own", "SELECT", true),
                    "{}",
                    server.name
                );
                assert_eq!(policy.roles, ["reader"], "{}", server.name);
                assert_eq!(
                    policy.using.as_deref(),
                    Some("(owner = CURRENT_USER)"),
                    "{}",
                    server.name
                );
                assert_eq!(
                    (note.rules[0].name.as_str(), note.rules[0].event.as_str()),
                    ("keep", "DELETE"),
                    "{}",
                    server.name
                );
                session.close().await;
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_the_types_and_the_origins_of_the_columns() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        let mut rows = session
            .execute(
                "SELECT p.id, p.price, p.unit, p.sku, p.tags, p.specs, w.network, w.open_hours, \
                 o.total, p.size, 1 + 1 AS two \
                 FROM inventory.product p, inventory.place w, sales.\"order\" o LIMIT 1",
            )
            .await
            .unwrap();
        let described: Vec<(String, TypeFamily)> = rows
            .columns()
            .iter()
            .map(|column| (column.type_info.name.clone(), column.type_info.family))
            .collect();
        let expected = [
            ("integer", TypeFamily::Integer),
            ("numeric(10,2)", TypeFamily::Decimal),
            ("inventory.unit", TypeFamily::Enum),
            // A domain is described by its base type (`RowDescription`).
            ("text", TypeFamily::Text),
            ("text[]", TypeFamily::List),
            ("jsonb", TypeFamily::Json),
            ("inet", TypeFamily::Network),
            ("int4range", TypeFamily::Range),
            ("money", TypeFamily::Decimal),
            ("inventory.dimensions", TypeFamily::Struct),
            ("integer", TypeFamily::Integer),
        ];
        let expected: Vec<(String, TypeFamily)> = expected
            .into_iter()
            .map(|(name, family)| (name.to_string(), family))
            .collect();
        assert_eq!(described, expected, "{}", server.name);
        let origin = rows.columns()[0].type_info.origin.clone().unwrap();
        assert_eq!(
            (
                origin.schema.as_str(),
                origin.table.as_str(),
                origin.column.as_str()
            ),
            ("inventory", "product", "id"),
            "{}",
            server.name
        );
        assert!(origin.primary_key, "{}", server.name);
        assert_eq!(
            rows.columns()[8]
                .type_info
                .origin
                .as_ref()
                .map(|origin| origin.table.as_str()),
            Some("order"),
            "{}",
            server.name
        );
        assert!(rows.columns()[10].type_info.origin.is_none());
        let row = rows.next_row().await.unwrap().unwrap();
        // money in plain decimal, at the scale of the server's money.
        assert!(
            row[8].as_deref().is_some_and(|total| !total.contains('$')),
            "{}: {row:?}",
            server.name
        );
        rows.discard().await;
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn writes_the_values_as_the_server_does() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        let row = rows_of(
            session.as_mut(),
            "SELECT 1e20::float8, 'NaN'::float8, '\\xDEADbeef'::bytea, true, \
             interval '1 day 02:00', 12.50::money, int4range(1, 10), \
             '{1,NULL,3}'::int[], NULL::text",
        )
        .await
        .remove(0);
        let expected = [
            Some("100000000000000000000"),
            Some("NaN"),
            Some("0xDEADBEEF"),
            Some("t"),
            Some("1 day 02:00:00"),
            Some("12.50"),
            Some("[1,10)"),
            Some("{1,NULL,3}"),
            None,
        ];
        let expected: Vec<Option<String>> = expected
            .into_iter()
            .map(|value| value.map(str::to_string))
            .collect();
        assert_eq!(row, expected, "{}", server.name);
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_a_failed_transaction_until_its_rollback() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        session.execute("BEGIN").await.unwrap().discard().await;
        // The rows of the failed statement end before the next one.
        {
            match session.execute("SELECT 1 / 0").await {
                Err(ConnectorError::Query(failure)) => {
                    assert!(
                        format!("{failure:?}").contains("division_by_zero"),
                        "{failure:?}"
                    );
                }
                Ok(mut rows) => {
                    let read = rows.next_row().await;
                    assert!(read.is_err(), "{}", server.name);
                    rows.discard().await;
                }
                Err(error) => panic!("{}: {error}", server.name),
            }
        }
        assert_eq!(
            session.transaction_state(true).await.unwrap(),
            TransactionState::Failed,
            "{}",
            server.name
        );
        let mut rolled_back = session.execute("ROLLBACK").await.unwrap();
        assert_eq!(
            rolled_back.next_row().await.unwrap(),
            None,
            "{}",
            server.name
        );
        let _ = rolled_back.outcome(StatementVerb::Other);
        rolled_back.discard().await;
        assert_eq!(
            session.transaction_state(true).await.unwrap(),
            TransactionState::None,
            "{}",
            server.name
        );
        session.close().await;
    }
}

/// Settings of a connection to `server` with the TLS mode `mode`.
fn with_tls(server: &Server, mode: TlsMode) -> crate::server::ServerTarget {
    let mut target = server.target("postgres");
    target.settings.tls.mode = mode;
    target
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn goes_over_tls_when_the_mode_asks() {
    for server in POSTGRESQL_SERVERS {
        for mode in [TlsMode::Disable, TlsMode::Prefer, TlsMode::Require] {
            let mut wire = connect(&with_tls(&server, mode), &[]).await.unwrap();
            let secured = super::driver::rows(
                &mut wire,
                "SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
            )
            .await
            .unwrap();
            wire.close().await;
            let expected = if mode == TlsMode::Disable { "f" } else { "t" };
            assert_eq!(
                secured[0][0].as_deref(),
                Some(expected),
                "{} {mode:?}",
                server.name
            );
        }
        // The certificate of the image is signed by no authority.
        for mode in [TlsMode::VerifyCa, TlsMode::VerifyFull] {
            let refused = connect(&with_tls(&server, mode), &[]).await;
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
async fn tells_why_a_connection_is_refused() {
    for server in POSTGRESQL_SERVERS {
        let unknown = connect(&server.target("missing_database"), &[]).await;
        assert!(
            matches!(
                &unknown,
                Err(ConnectorError::Connect(ConnectFailure::UnknownDatabase { database, .. }))
                    if database == "missing_database"
            ),
            "{}: {:?}",
            server.name,
            unknown.err()
        );
        let mut target = server.target("postgres");
        target.settings.username = "nobody".to_string();
        let refused = connect(&target, &[]).await;
        assert!(
            matches!(
                refused,
                Err(ConnectorError::Connect(ConnectFailure::AccessDenied { .. }))
            ),
            "{}: {:?}",
            server.name,
            refused.err()
        );
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn changes_the_schema_in_place() {
    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        session.switch_namespace(&demo("inventory")).await.unwrap();
        assert_eq!(
            session.current_namespace().await.unwrap(),
            Some(demo("inventory")),
            "{}",
            server.name
        );
        // Unqualified names are those of the schema.
        let count = rows_of(session.as_mut(), "SELECT count(*) FROM product").await;
        assert_eq!(count[0][0].as_deref(), Some("400"), "{}", server.name);
        let other = session
            .switch_namespace(&Namespace(vec![
                "postgres".to_string(),
                "public".to_string(),
            ]))
            .await;
        assert!(
            matches!(other, Err(ConnectorError::Unsupported(_))),
            "{}",
            server.name
        );
        session.close().await;
    }
}

/// Readings of `reader` every 100 ms, as long as `running` is on.
async fn readings_while(
    reader: std::sync::Arc<dyn crate::api::ProgressReader>,
    running: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Vec<crate::api::ExecutionProgress> {
    let mut readings = Vec::new();
    while running.load(std::sync::atomic::Ordering::Relaxed) {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        readings.extend(reader.read().await);
    }
    readings
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_the_phase_of_an_index_built_and_its_share() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    for server in POSTGRESQL_SERVERS {
        let mut session = open(&server, DEMO).await;
        let filled = "CREATE TEMPORARY TABLE big AS \
                      SELECT n, md5(n::text) AS b FROM generate_series(1, 2000000) n";
        session.execute(filled).await.unwrap().discard().await;
        let running = Arc::new(AtomicBool::new(true));
        let watching = tokio::spawn(readings_while(session.progress_reader(), running.clone()));
        session
            .execute("CREATE INDEX ON big (b)")
            .await
            .unwrap()
            .discard()
            .await;
        running.store(false, Ordering::Relaxed);
        let readings = watching.await.unwrap();
        assert!(
            readings.iter().any(|progress| {
                progress
                    .stage
                    .as_deref()
                    .is_some_and(|stage| stage.starts_with("building index"))
                    && progress.fraction.is_some()
            }),
            "{}: {readings:?}",
            server.name
        );
        session.close().await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn tells_a_statement_waits_for_the_lock_of_another_session() {
    use std::time::Duration;

    for server in POSTGRESQL_SERVERS {
        let mut locker = open(&server, DEMO).await;
        for statement in [
            "CREATE TABLE IF NOT EXISTS progress_locked (n int)",
            "BEGIN",
            "LOCK TABLE progress_locked IN ACCESS EXCLUSIVE MODE",
        ] {
            locker.execute(statement).await.unwrap().discard().await;
        }
        let mut session = open(&server, DEMO).await;
        let reader = session.progress_reader();
        let watching = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let reading = reader.read().await;
            locker.execute("ROLLBACK").await.unwrap().discard().await;
            locker
                .execute("DROP TABLE progress_locked")
                .await
                .unwrap()
                .discard()
                .await;
            locker.close().await;
            reading
        });
        rows_of(session.as_mut(), "SELECT count(*) FROM progress_locked").await;
        let reading = watching.await.unwrap();
        assert_eq!(
            reading.and_then(|progress| progress.stage).as_deref(),
            Some("Lock: relation"),
            "{}",
            server.name
        );
        session.close().await;
    }
}
