//! Tests of the query session, on the MariaDB and PostgreSQL development
//! servers (`compose.yaml`).

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message as ClientMessage;

use crate::api::{AppState, Folders, router};
use crate::connections::{
    self, NewConnection, NewFileDatabase, NewFilesSettings, NewServerSettings, NewSettings,
};
use crate::editors::{self, NewEditor};
use crate::error_detail::ErrorDetail;
use crate::master_key::MasterKey;
use crate::store;
use crate::test_support::{ClientSocket, allow_writes, attachable_database, memory_connection};
use prisme_connectors::api::{Engine, TlsMode};
use prisme_connectors::flavor::Flavor;
use prisme_connectors::server::ServerTarget;
use prisme_connectors::test_servers;
use prisme_dialects::Dialect;
use prisme_dialects::classify::{WriteKind, classify};
use prisme_dialects::qualified::{QualifiedKind, unqualified_names};

mod cells;

/// Starts Prisme on a free port, with a saved connection to `target` and
/// an editor on this connection, and returns the server's address, the id
/// of the connection and that of the editor. The sessions are read-only.
async fn start(target: &ServerTarget) -> (String, i64, i64) {
    start_writing(target, None).await
}

/// Starts Prisme as `start` does; with `writes`, the sessions are not
/// read-only and allow these writes.
async fn start_writing(target: &ServerTarget, writes: Option<&[WriteKind]>) -> (String, i64, i64) {
    let new = NewConnection {
        name: "test".to_string(),
        engine: Engine::Mysql,
        settings: NewSettings::Server(NewServerSettings {
            host: target.settings.host.clone(),
            port: target.settings.port,
            username: target.settings.username.clone(),
            password: target.settings.password.clone(),
            database_name: target.settings.database_name.clone(),
            tls_mode: TlsMode::default(),
            tls_authority: String::new(),
        }),
        // On-connect queries: the variable exists on each open connection,
        // and double quotes delimit identifiers there.
        init_sql: "SET @prisme_init = 1; SET SESSION sql_mode = 'ANSI_QUOTES'".to_string(),
        session_timeout_minutes: 5,
        show_system_schemas: true,
    };
    start_connection(&new, writes).await
}

/// Starts Prisme as `start_writing` does, with the connection `new`.
async fn start_connection(new: &NewConnection, writes: Option<&[WriteKind]>) -> (String, i64, i64) {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "test@example.com").unwrap();
    if let Some(writes) = writes {
        allow_writes(&db, user_id, writes);
    }
    let id = connections::insert(&db, &key, user_id, new).unwrap();
    let new_editor = NewEditor {
        connection_id: Some(id),
        ..NewEditor::default()
    };
    let editor = editors::create(&db, user_id, &new_editor).unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let app = router(AppState::new(db, key, user_id, Folders::unused()));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (address, id, editor.id)
}

/// Waits for a SQLite session to open: `ready`, then its databases, told
/// at once.
async fn opened(socket: &mut ClientSocket) {
    let ready = next_json(socket).await;
    assert_eq!(ready["type"], "ready", "{ready}");
    let databases = next_json(socket).await;
    assert_eq!(databases["type"], "databases", "{databases}");
}

/// Reads the next text message of the server, as JSON.
async fn next_json(socket: &mut ClientSocket) -> Value {
    loop {
        if let ClientMessage::Text(text) = socket.next().await.unwrap().unwrap() {
            return serde_json::from_str(&text).unwrap();
        }
    }
}

/// Sends `request`, then reads the next message: its answer.
async fn exchange(socket: &mut ClientSocket, request: &Value) -> Value {
    socket
        .send(ClientMessage::Text(request.to_string().into()))
        .await
        .unwrap();
    next_json(socket).await
}

/// Runs `sql` under the cursor, and returns the messages of its batch, from
/// `batch` to `batch_done` left out.
async fn batch_messages(socket: &mut ClientSocket, sql: &str) -> Vec<Value> {
    let mut message = exchange(socket, &json!({ "type": "run", "sql": sql, "cursor": 0 })).await;
    let mut messages = Vec::new();
    while message["type"] != "batch_done" {
        messages.push(message);
        message = next_json(socket).await;
    }
    messages
}

/// Messages of `messages` of type `kind`.
fn of_type(messages: &[Value], kind: &str) -> Vec<Value> {
    messages
        .iter()
        .filter(|message| message["type"] == kind)
        .cloned()
        .collect()
}

/// Result of a query of a batch, as received by the client.
#[derive(Debug, Default)]
struct Received {
    /// `columns` message, or Null.
    columns: Value,
    /// Number of rows received.
    rows: usize,
    /// Number of rows of each `rows` message, in order.
    batch_sizes: Vec<usize>,
    /// `progress` messages, in order.
    progress: Vec<Value>,
    /// Last message of the query: `done` or `error`.
    end: Value,
    /// Has the `started` message arrived?
    started: bool,
    /// Rows received, in order.
    cells: Vec<Value>,
    /// `next_result` message that announced the query, or Null for a
    /// statement of the batch.
    next_result: Value,
}

/// Sends a request, then reads the messages until `batch_done`.
/// Returns the `batch` message (or a session error) and the results, by query number.
async fn run(socket: &mut ClientSocket, mut request: Value) -> (Value, Vec<Received>) {
    request["type"] = json!("run");
    socket
        .send(ClientMessage::Text(request.to_string().into()))
        .await
        .unwrap();
    let mut batch = Value::Null;
    let mut results: Vec<Received> = Vec::new();
    loop {
        let message = next_json(socket).await;
        let kind = message["type"].as_str().unwrap().to_string();
        if kind == "batch_done" {
            return (batch, results);
        }
        if kind == "error" && message["query"].is_null() {
            return (message, results);
        }
        if kind == "transaction" || kind == "databases" {
            // State of the session, outside the results.
            continue;
        }
        if kind == "batch" {
            let count = message["queries"].as_array().unwrap().len();
            results = (0..count).map(|_| Received::default()).collect();
            batch = message;
            continue;
        }
        let query = message["query"].as_u64().unwrap() as usize;
        if kind == "next_result" {
            results.resize_with(results.len().max(query + 1), Received::default);
            results[query].next_result = message;
            continue;
        }
        let result = &mut results[query];
        match kind.as_str() {
            "started" => result.started = true,
            "columns" => result.columns = message,
            "progress" => result.progress.push(message),
            "rows" => {
                let rows = message["rows"].as_array().unwrap();
                result.rows += rows.len();
                result.batch_sizes.push(rows.len());
                result.cells.extend(rows.iter().cloned());
            }
            _ => result.end = message,
        }
    }
}

/// Runs `sql` under the cursor and returns the `transaction` messages
/// received before `batch_done`, with the error of the query, if any.
async fn run_transaction(socket: &mut ClientSocket, sql: &str) -> (Vec<Value>, Value) {
    let request = json!({ "type": "run", "sql": sql, "cursor": 0 });
    socket
        .send(ClientMessage::Text(request.to_string().into()))
        .await
        .unwrap();
    let mut transactions = Vec::new();
    let mut error = Value::Null;
    loop {
        let message = next_json(socket).await;
        match message["type"].as_str().unwrap() {
            "batch_done" => return (transactions, error),
            "transaction" => transactions.push(message["state"].clone()),
            "error" => error = message["detail"]["code"].clone(),
            _ => {}
        }
    }
}

/// Runs all the queries of `sql`, without a cursor, and returns the number
/// of rows of each one.
async fn run_all_rows(socket: &mut ClientSocket, sql: &str) -> Vec<usize> {
    let (_, results) = run(socket, json!({ "sql": sql })).await;
    results.iter().map(|result| result.rows).collect()
}

/// Runs the query under the cursor (here, the only text sent) and returns its result.
async fn run_one(socket: &mut ClientSocket, sql: &str, row_limit: Option<u32>) -> Received {
    let mut request = json!({ "sql": sql, "cursor": 0 });
    if let Some(row_limit) = row_limit {
        request["row_limit"] = json!(row_limit);
    }
    let (message, mut results) = run(socket, request).await;
    assert!(!results.is_empty(), "{message}");
    results.remove(0)
}

#[test]
fn runs_in_sequence_a_text_that_changes_the_current_namespace() {
    use super::execution::reads_only;
    use super::session::Language;

    let language = Language {
        flavor: Flavor::MySql,
        dialect: Dialect::MySql.into(),
    };
    let reads = |sql: &str| {
        let statements = prisme_splitter::split(sql, Dialect::MySql.lexical_rules());
        reads_only(&statements.iter().collect::<Vec<_>>(), language)
    };
    assert!(reads("SELECT 1; SELECT 2"));
    // The SELECT follows the USE: both run in order on the session's
    // connection.
    assert!(!reads("USE shop; SELECT DATABASE()"));
}

#[test]
fn chooses_the_statement_under_the_cursor_those_of_the_selection_or_all() {
    use super::execution::chosen_statements;
    use super::protocol::SelectionRange;

    // Queries at 0..9, 10..19 and 20..29.
    let statements = prisme_splitter::split(
        "SELECT 1;\nSELECT 2;\nSELECT 3;",
        Dialect::MySql.lexical_rules(),
    );
    let sql = |chosen: Vec<&prisme_splitter::Statement>| {
        chosen
            .into_iter()
            .map(|statement| statement.sql.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sql(chosen_statements(&statements, Some(12), &[])),
        ["SELECT 2"]
    );
    assert_eq!(
        sql(chosen_statements(&statements, None, &[])),
        ["SELECT 1", "SELECT 2", "SELECT 3"]
    );
    assert!(chosen_statements(&[], Some(0), &[]).is_empty());

    // Selected passages: the queries they touch, once each, in the order of the text.
    let range = |start, end| SelectionRange { start, end };
    assert_eq!(
        sql(chosen_statements(&statements, None, &[range(5, 12)])),
        ["SELECT 1", "SELECT 2"]
    );
    assert_eq!(
        sql(chosen_statements(
            &statements,
            None,
            &[range(25, 27), range(2, 3), range(1, 4)]
        )),
        ["SELECT 1", "SELECT 3"]
    );
    // A passage between two queries touches none.
    assert!(chosen_statements(&statements, None, &[range(9, 10)]).is_empty());
}

#[test]
fn runs_only_the_selected_text_when_asked() {
    use super::execution::selected_pieces;
    use super::protocol::SelectionRange;

    let text = "SELECT ALL id, name, unit_price
FROM product;
SELECT ALL id, name, email
FROM user
WHERE email LIKE '%.fr';";
    let statements = prisme_splitter::split(text, Dialect::MySql.lexical_rules());
    let range = |start, end| SelectionRange { start, end };
    let pieces = |selection: &[SelectionRange]| {
        selected_pieces(&statements, selection)
            .into_iter()
            .map(|piece| piece.sql)
            .collect::<Vec<_>>()
    };
    let user = text.find("user").unwrap() + 4;
    let second = text.find("SELECT ALL id, name, email").unwrap();
    // From the second SELECT to "user": without its WHERE clause.
    assert_eq!(
        pieces(&[range(second, user)]),
        ["SELECT ALL id, name, email
FROM user"]
    );
    // From the first SELECT to "user": both queries, the second one cut.
    assert_eq!(
        pieces(&[range(0, user)]),
        [
            "SELECT ALL id, name, unit_price
FROM product",
            "SELECT ALL id, name, email
FROM user"
        ]
    );
    // Passages in any order, overlapping ones merged; two separate passages
    // of a query give two queries.
    assert_eq!(
        pieces(&[range(second + 11, second + 13), range(0, 6), range(3, 10)]),
        ["SELECT ALL", "id"]
    );
    // Without a selection, nothing runs.
    assert!(pieces(&[]).is_empty());
}

#[test]
fn a_batch_leaves_once_its_first_row_has_waited() {
    let start = std::time::Instant::now();
    let at = |ms| start + std::time::Duration::from_millis(ms);
    let row = || vec![Some("1".to_string())];
    let mut batches = super::execution::RowBatches::new();
    // The first batch of a result waits 20 ms at most.
    assert!(batches.push_at(row(), at(0)).is_none());
    assert!(batches.push_at(row(), at(19)).is_none());
    assert_eq!(
        batches.push_at(row(), at(20)).map(|batch| batch.len()),
        Some(3)
    );
    // The next ones, 100 ms, from their own first row.
    assert!(batches.push_at(row(), at(50)).is_none());
    assert!(batches.push_at(row(), at(149)).is_none());
    assert_eq!(
        batches.push_at(row(), at(150)).map(|batch| batch.len()),
        Some(3)
    );

    // What is left leaves at the end of the result, or when the source pauses.
    assert!(batches.push_at(row(), at(160)).is_none());
    assert_eq!(batches.take().map(|batch| batch.len()), Some(1));
    assert!(batches.take().is_none());
    assert!(super::execution::RowBatches::new().take().is_none());
}

#[test]
fn a_heavy_batch_leaves_at_once() {
    let start = std::time::Instant::now();
    let heavy = || vec![Some("x".repeat(400_000)), None];
    let mut batches = super::execution::RowBatches::new();
    assert!(batches.push_at(heavy(), start).is_none());
    assert!(batches.push_at(heavy(), start).is_none());
    // 1.2 MB of cells: the batch leaves without waiting.
    assert_eq!(
        batches.push_at(heavy(), start).map(|batch| batch.len()),
        Some(3)
    );
    // A row heavier than a batch leaves alone.
    let huge = vec![Some("x".repeat(2_000_000))];
    assert_eq!(
        batches.push_at(huge, start).map(|batch| batch.len()),
        Some(1)
    );
}

#[tokio::test]
async fn cancels_one_query_or_the_whole_batch() {
    // No running query: stopping does not contact the target server.
    let cancellation = super::Cancellation::default();

    // A stop sent right after its batch, before the batch starts, reaches it.
    let first = cancellation.receive_batch();
    cancellation.cancel().await;
    assert!(cancellation.is_cancelled(first, 0));

    // A batch received after the stop is not affected.
    let second = cancellation.receive_batch();
    assert!(!cancellation.is_cancelled(second, 0));

    // A stop of one query reaches that query of the last batch only.
    cancellation.cancel_query(1).await;
    assert!(cancellation.is_cancelled(second, 1));
    assert!(!cancellation.is_cancelled(second, 0));
    let third = cancellation.receive_batch();
    assert!(!cancellation.is_cancelled(third, 1));
}

#[test]
fn refuses_the_writes_not_allowed_and_unparsable_queries() {
    // `None`: read-only sessions, no switch on.
    let refusal = |sql: &str, writes: Option<&[WriteKind]>| {
        let writes = super::limits::Writes {
            read_only: writes.is_none(),
            allowed: writes.unwrap_or_default().iter().copied().collect(),
            qualified: Default::default(),
        };
        let kind = classify(sql, Dialect::MariaDb);
        super::limits::write_refusal(&kind, &writes)
    };
    assert_eq!(refusal("SELECT 1", None), None);
    assert_eq!(refusal("SHOW TABLES", None), None);
    // A setting of the session, even read-only.
    assert_eq!(refusal("SET @a = 1", None), None);
    // The control of transactions, even read-only; not what would lift it.
    assert_eq!(refusal("START TRANSACTION", None), None);
    assert_eq!(refusal("COMMIT", None), None);
    assert_eq!(refusal("SET autocommit = 0", None), None);
    assert_eq!(
        refusal("SET SESSION TRANSACTION READ WRITE", None),
        Some(ErrorDetail::ReadWriteTransactionReadOnly)
    );
    assert_eq!(
        refusal("START TRANSACTION READ WRITE", None),
        Some(ErrorDetail::ReadWriteTransactionReadOnly)
    );
    assert_eq!(refusal("START TRANSACTION READ WRITE", Some(&[])), None);
    // The default of every session of the server: its switch.
    assert_eq!(
        refusal("SET GLOBAL TRANSACTION READ WRITE", Some(&[])),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::ServerSettings]
        })
    );
    assert_eq!(
        refusal("SET GLOBAL TRANSACTION READ WRITE", Some(&WriteKind::ALL)),
        None
    );
    assert_eq!(
        refusal("XA START 'x1'", Some(&WriteKind::ALL)),
        Some(ErrorDetail::XaTransactionUnsupported)
    );
    // Read-only sessions: no write, whatever is allowed.
    assert_eq!(
        refusal("DELETE FROM t", None),
        Some(ErrorDetail::WriteReadOnly)
    );
    assert_eq!(
        refusal("WITH x AS (SELECT 1) DELETE FROM t", Some(&[])),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::Delete]
        })
    );
    assert_eq!(refusal("DELETE FROM t", Some(&[WriteKind::Delete])), None);
    // REPLACE needs both of its switches.
    assert_eq!(
        refusal("REPLACE INTO t VALUES (1)", Some(&[WriteKind::Insert])),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::Delete]
        })
    );
    // A procedure called needs the switch CALL.
    assert_eq!(refusal("CALL p()", Some(&WriteKind::ALL)), None);
    assert_eq!(
        refusal("CALL p()", Some(&[])),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::Call]
        })
    );
    // A database of MySQL is a schema: its switch DROP.
    assert_eq!(
        refusal("DROP DATABASE d", Some(&[])),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::DropSchema]
        })
    );
    // A statement that replays any write is refused.
    assert_eq!(
        refusal("BINLOG 'abc'", Some(&WriteKind::ALL)),
        Some(ErrorDetail::WriteForbidden)
    );
    assert_eq!(
        refusal("SELECT * FROM t WHERE", Some(&WriteKind::ALL)),
        Some(ErrorDetail::UnparsedQueryRefused)
    );
}

#[test]
fn refuses_the_clauses_of_clickhouse_that_send_the_rows_elsewhere() {
    let writes = super::limits::Writes {
        read_only: false,
        allowed: WriteKind::ALL.into_iter().collect(),
        qualified: Default::default(),
    };
    for (sql, clause) in [
        ("SELECT 1 FORMAT JSON", "FORMAT"),
        ("SELECT 1 INTO OUTFILE 'a.csv'", "INTO OUTFILE"),
        ("INSERT INTO t FROM INFILE 'a.csv'", "FROM INFILE"),
    ] {
        assert_eq!(
            super::limits::write_refusal(&classify(sql, Dialect::Clickhouse), &writes),
            Some(ErrorDetail::OutputClauseRefused {
                clause: clause.to_string()
            }),
            "{sql}"
        );
    }
}

#[test]
fn refuses_an_object_without_its_database_where_the_settings_require_it() {
    let refusal = |sql: &str, qualified: &[QualifiedKind]| {
        let writes = super::limits::Writes {
            read_only: false,
            allowed: WriteKind::ALL.into_iter().collect(),
            qualified: qualified.iter().copied().collect(),
        };
        let unqualified = unqualified_names(sql, Dialect::MariaDb, &|_| false);
        super::limits::qualified_refusal(&unqualified, &writes)
    };
    let all = QualifiedKind::ALL;
    assert_eq!(
        refusal("DROP TABLE orders", &all),
        Some(ErrorDetail::UnqualifiedName {
            kinds: vec![QualifiedKind::DropTable]
        })
    );
    assert_eq!(
        refusal("DROP TABLE a; TRUNCATE TABLE b; DROP VIEW shop.c", &all),
        Some(ErrorDetail::UnqualifiedName {
            kinds: vec![QualifiedKind::DropTable, QualifiedKind::TruncateTable]
        })
    );
    // Named with its database: accepted.
    assert_eq!(refusal("DROP TABLE shop.orders", &all), None);
    assert_eq!(refusal("TRUNCATE TABLE shop.orders", &all), None);
    // A guard switched off lets its kind through, the others still hold.
    let but_tables = [QualifiedKind::TruncateTable];
    assert_eq!(refusal("DROP TABLE orders", &but_tables), None);
    assert!(refusal("TRUNCATE TABLE orders", &but_tables).is_some());
    assert_eq!(refusal("DROP TABLE orders", &[]), None);
    // A read is none of its business.
    assert_eq!(refusal("SELECT * FROM orders", &all), None);
}

#[test]
fn a_read_only_session_still_attaches_under_its_switch() {
    let refusal = |sql: &str, read_only: bool, allowed: &[WriteKind]| {
        let writes = super::limits::Writes {
            read_only,
            allowed: allowed.iter().copied().collect(),
            qualified: Default::default(),
        };
        super::limits::write_refusal(&classify(sql, Dialect::Sqlite), &writes)
    };
    let attach = "ATTACH ':memory:' AS m";
    assert_eq!(refusal(attach, true, &[WriteKind::Attach]), None);
    assert_eq!(refusal("DETACH m", true, &[WriteKind::Attach]), None);
    assert_eq!(
        refusal(attach, true, &[]),
        Some(ErrorDetail::WriteNotAllowed {
            kinds: vec![WriteKind::Attach]
        })
    );
    // The other writes stay refused, with the attachment or without.
    assert_eq!(
        refusal("VACUUM", true, &WriteKind::ALL),
        Some(ErrorDetail::WriteReadOnly)
    );
    assert_eq!(
        refusal(
            "ATTACH ':memory:' AS m; DELETE FROM t",
            true,
            &WriteKind::ALL
        ),
        Some(ErrorDetail::WriteReadOnly)
    );
}

#[test]
fn a_read_only_session_refuses_an_attachment_for_writing() {
    use super::session::Language;

    let refusal = |sql: &str, read_only: bool| {
        let limits = super::limits::RunLimits {
            max_rows: 100,
            writes: super::limits::Writes {
                read_only,
                allowed: [WriteKind::Attach].into(),
                qualified: Default::default(),
            },
        };
        let language = Language {
            flavor: Flavor::Duckdb,
            dialect: Dialect::Duckdb.into(),
        };
        super::execution::prepared(sql, language, &limits, &|_| false).err()
    };
    let for_writing = "ATTACH 'a.duckdb' AS a (READ_WRITE)";
    assert_eq!(refusal(for_writing, true), Some(ErrorDetail::WriteReadOnly));
    assert_eq!(refusal(for_writing, false), None);
    assert_eq!(refusal("ATTACH 'a.duckdb' AS a", true), None);
}

#[tokio::test]
async fn unreachable_server_sends_an_error() {
    // Port 1: no server listens there.
    let (address, id, _) = start(&test_servers::unreachable()).await;
    let (mut socket, _) = connect_async(format!("ws://{address}/api/connections/{id}/query"))
        .await
        .unwrap();

    assert_eq!(next_json(&mut socket).await["type"], "error");
}

#[tokio::test]
async fn unknown_connection_is_refused() {
    let (address, _, _) = start(&test_servers::unreachable()).await;
    assert!(
        connect_async(format!("ws://{address}/api/connections/999/query"))
            .await
            .is_err()
    );
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn runs_the_writes_the_settings_allow() {
    for server in test_servers::of(Flavor::MariaDb) {
        server.with_database("session_writes", async |target| {
        let allowed = [
            WriteKind::Insert,
            WriteKind::CreateTable,
            WriteKind::AlterTable,
            WriteKind::CreateProcedure,
            WriteKind::CreateTemporaryTable,
            WriteKind::AlterTemporaryTable,
            WriteKind::DropTemporaryTable,
        ];
        let (address, id, _) = start_writing(&target, Some(&allowed)).await;
        let (mut socket, _) = connect_async(format!("ws://{address}/api/connections/{id}/query"))
            .await
            .unwrap();
        assert_eq!(next_json(&mut socket).await["type"], "ready");

        for sql in [
            "CREATE TABLE w (a INT)",
            "INSERT INTO w VALUES (1), (2)",
            "ALTER TABLE w ADD KEY k (a)",
            "ALTER TABLE w RENAME KEY k TO j",
            "ALTER TABLE w DROP KEY j",
            "ALTER TABLE w COMMENT = 'My comment', ENGINE = InnoDB ROW_FORMAT = DYNAMIC",
        ] {
            let result = run_one(&mut socket, sql, None).await;
            assert_eq!(result.end["type"], "done", "{sql}: {:?}", result.end);
        }

        // Double quotes delimit names under the session's `ANSI_QUOTES` mode.
        let sql = r#"CREATE TEMPORARY TABLE "quoted" ("col" VARCHAR(10))"#;
        let result = run_one(&mut socket, sql, None).await;
        assert_eq!(result.end["type"], "done", "{sql}: {:?}", result.end);

        // The end of a write says what it did, and the warnings are read
        // right after it, for its result.
        let result = run_one(&mut socket, "INSERT INTO w VALUES (3)", None).await;
        assert_eq!(result.end["verb"], "insert", "{:?}", result.end);
        assert_eq!(result.end["outcome"]["counts"]["inserted"], 1, "{:?}", result.end);
        assert_eq!(result.end["outcome"]["notices"], json!([]), "{:?}", result.end);
        let result = run_one(&mut socket, "INSERT IGNORE INTO w VALUES ('x')", None).await;
        assert_eq!(result.end["outcome"]["warnings"], 1, "{:?}", result.end);
        assert_eq!(
            result.end["outcome"]["notices"][0]["level"],
            "warning",
            "{:?}",
            result.end
        );
        assert_eq!(result.end["outcome"]["notices"][0]["code"], "1366", "{:?}", result.end);

        // Each result of a compound statement becomes a query of its own,
        // announced as it comes, numbered after the statements of the batch.
        let text = "DELIMITER ;;\nBEGIN NOT ATOMIC\n    DECLARE v INT DEFAULT 1;\n    \
                    WHILE v <= 3 DO\n        SELECT v;\n        SET v = v + 1;\n    \
                    END WHILE;\nEND;;\nDELIMITER ;\n";
        let (batch, results) = run(&mut socket, json!({ "sql": text, "cursor": 20 })).await;
        assert_eq!(batch["queries"].as_array().unwrap().len(), 1, "{batch}");
        let values: Vec<&Value> = results
            .iter()
            .map(|result| &result.cells[0][0])
            .collect();
        assert_eq!(values, [&json!("1"), &json!("2"), &json!("3")]);
        for result in &results {
            assert!(result.started, "{:?}", result.end);
            assert_eq!(result.end["type"], "done", "{:?}", result.end);
        }
        let announced: Vec<(Value, Value)> = results
            .iter()
            .map(|result| (result.next_result["statement"].clone(), result.next_result["query"].clone()))
            .collect();
        assert_eq!(
            announced,
            [
                (Value::Null, Value::Null),
                (json!(0), json!(1)),
                (json!(0), json!(2))
            ]
        );
        // A query of the statement that fails gives a result of its own,
        // after the complete ones.
        let text = "DELIMITER //\nBEGIN NOT ATOMIC SELECT 1; SELECT 2; \
                    SELECT * FROM missing; SELECT 3; END//";
        let (_, results) = run(&mut socket, json!({ "sql": text, "cursor": 20 })).await;
        let ends: Vec<&str> = results
            .iter()
            .map(|result| result.end["type"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(ends, ["done", "done", "error"]);
        assert_eq!(results[1].cells, [json!(["2"])]);
        assert_eq!(results[2].end["detail"]["cause"]["number"], 1146, "{:?}", results[2].end);

        // The session goes on after it.
        let result = run_one(&mut socket, "SELECT 4", None).await;
        assert_eq!(result.end["type"], "done", "{:?}", result.end);

        // A procedure created after DELIMITER, its body kept whole.
        let text =
            "DELIMITER //\nCREATE PROCEDURE p() BEGIN SELECT COUNT(*) FROM w; END//\nDELIMITER ;";
        let (batch, results) = run(&mut socket, json!({ "sql": text, "cursor": 20 })).await;
        assert_eq!(
            batch["queries"][0]["sql"],
            "CREATE PROCEDURE p() BEGIN SELECT COUNT(*) FROM w; END"
        );
        assert_eq!(results[0].end["type"], "done", "{:?}", results[0].end);

        // A batch that writes runs in the order of the text, on the session's
        // connection (a temporary table is seen by the next queries), and stops
        // at the first failure.
        let text = "CREATE TEMPORARY TABLE tmp (a INT); INSERT INTO tmp VALUES (1); \
                SELECT COUNT(*) FROM tmp; INSERT INTO missing VALUES (1); SELECT 1;";
        let (_, results) = run(&mut socket, json!({ "sql": text })).await;
        let ends: Vec<&str> = results
            .iter()
            .map(|result| result.end["type"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(ends, ["done", "done", "done", "error", "error"]);
        assert_eq!(results[2].rows, 1);
        assert_eq!(results[4].end["detail"]["code"], "query_skipped");

        // The switches of the temporary tables apply to the tables the session
        // created, followed when renamed, and only to them.
        let refused = |result: &Received| result.end["detail"].clone();
        for sql in [
            "ALTER TABLE tmp RENAME TO tmp2",
            "ALTER TABLE tmp2 ADD b INT",
        ] {
            let result = run_one(&mut socket, sql, None).await;
            assert_eq!(result.end["type"], "done", "{sql}: {:?}", result.end);
        }
        let result = run_one(&mut socket, "RENAME TABLE tmp2 TO tmp3", None).await;
        assert_eq!(
            refused(&result),
            json!({ "code": "write_not_allowed", "kinds": ["rename_temporary_table"] })
        );
        // TRUNCATE empties the data: the switch of the data, for every table.
        let result = run_one(&mut socket, "TRUNCATE TABLE tmp2", None).await;
        assert_eq!(
            refused(&result),
            json!({ "code": "write_not_allowed", "kinds": ["truncate_table"] })
        );
        let result = run_one(&mut socket, "DROP TABLE w", None).await;
        assert_eq!(
            refused(&result),
            json!({ "code": "write_not_allowed", "kinds": ["drop_table"] })
        );
        let result = run_one(&mut socket, "DROP TABLE tmp2", None).await;
        assert_eq!(result.end["type"], "done", "{:?}", result.end);
        // Dropped: a table of that name is a permanent table again.
        let result = run_one(&mut socket, "RENAME TABLE tmp2 TO tmp3", None).await;
        assert_eq!(
            refused(&result),
            json!({ "code": "write_not_allowed", "kinds": ["rename_table"] })
        );

        // Switches off, then a statement no switch allows.
        let result = run_one(&mut socket, "DELETE FROM w", None).await;
        assert_eq!(
            result.end["detail"],
            json!({ "code": "write_not_allowed", "kinds": ["delete"] })
        );
        let result = run_one(&mut socket, "KILL 12", None).await;
        assert_eq!(
            result.end["detail"],
            json!({ "code": "write_not_allowed", "kinds": ["sessions"] })
        );
        // A statement whose text is known when it runs only is refused.
        let result = run_one(&mut socket, "PREPARE s FROM @v", None).await;
        assert_eq!(result.end["detail"]["code"], "write_forbidden");
        }).await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn streams_results_with_the_default_limit() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_streams", async |target| {
                let (address, id, _) = start(&target).await;
                let (mut socket, _) =
                    connect_async(format!("ws://{address}/api/connections/{id}/query"))
                        .await
                        .unwrap();

                let ready = next_json(&mut socket).await;
                assert_eq!(ready["type"], "ready");
                assert_eq!(ready["server"]["flavor"], "mariadb");
                assert_eq!(ready["server"]["ansi_quotes"], true);
                assert_eq!(ready["namespace"][0], target.settings.database_name);

                // No limit written: 1,000 rows shown out of 2,500, truncated result.
                let result =
                    run_one(&mut socket, "SELECT seq FROM seq_1_to_2500", Some(1000)).await;
                assert_eq!(result.columns["limit"], "added");
                assert_eq!(
                    result.columns["sql"],
                    "SELECT seq FROM seq_1_to_2500 LIMIT 1001"
                );
                assert_eq!(result.rows, 1000);
                assert_eq!(result.end["truncated"], true);

                // Rows produced slowly leave as they arrive, without waiting
                // for others: 6 rows of 20 KB, one every 100 ms (beyond the
                // network buffer of MariaDB, 16 KB, which would hold smaller
                // ones).
                let result = run_one(
                    &mut socket,
                    "SELECT seq, REPEAT('x', 20000) AS filler, SLEEP(0.1) AS pause \
                     FROM seq_1_to_6 LIMIT 6",
                    None,
                )
                .await;
                assert_eq!(result.rows, 6);
                assert!(result.batch_sizes.len() >= 3, "{:?}", result.batch_sizes);

                // Written limit: it applies as is, beyond the default limit.
                let result = run_one(
                    &mut socket,
                    "SELECT seq FROM seq_1_to_2500 LIMIT 1500",
                    None,
                )
                .await;
                assert_eq!(result.columns["limit"], "user_limit");
                assert_eq!(result.rows, 1500);
                assert_eq!(result.end["truncated"], false);

                // An error does not interrupt the session.
                let result = run_one(&mut socket, "SELECT * FROM missing", None).await;
                assert_eq!(result.end["type"], "error");
                let result = run_one(&mut socket, "SELECT 1", None).await;
                assert_eq!(
                    (result.rows, result.end["type"].as_str()),
                    (1, Some("done"))
                );

                // USE changes the current database, announced at the end of the query.
                let result = run_one(&mut socket, "USE mysql", None).await;
                assert_eq!(result.end["namespace"][0], "mysql");

                // use changes the current database without a result; an unknown database gives a session error.
                for database in [target.settings.database_name.as_str(), "missing", "mysql"] {
                    let request = json!({ "type": "use", "namespace": [database] });
                    socket
                        .send(ClientMessage::Text(request.to_string().into()))
                        .await
                        .unwrap();
                    let answer = next_json(&mut socket).await;
                    if database == "missing" {
                        assert_eq!(
                            (answer["type"].as_str(), answer["query"].is_null()),
                            (Some("error"), true)
                        );
                    } else {
                        assert_eq!(
                            answer,
                            json!({ "type": "namespace", "namespace": [database] })
                        );
                    }
                }

                // Cursor on the empty line between two queries: the previous one runs.
                let text = "SELECT 'a';\n\nSELECT 'b', 'c';";
                let (batch, results) = run(&mut socket, json!({ "sql": text, "cursor": 12 })).await;
                assert_eq!(batch["queries"][0]["sql"], "SELECT 'a'");
                assert_eq!(results.len(), 1);

                // On-connect query run on the session's connection and on those of the
                // parallel queries.
                let check = "SELECT 1 FROM DUAL WHERE @prisme_init = 1";
                let (_, results) = run(&mut socket, json!({ "sql": check, "cursor": 0 })).await;
                assert_eq!(results[0].rows, 1);
                let request = json!({ "sql": format!("{check}; {check};") });
                let (_, results) = run(&mut socket, request).await;
                assert!(results.iter().all(|result| result.rows == 1));

                // Without a cursor: all the queries, in parallel, on the current database (mysql).
                let request = json!({ "sql": "SELECT 1; SELECT DATABASE(), 2;" });
                let (batch, results) = run(&mut socket, request).await;
                assert_eq!(batch["queries"].as_array().unwrap().len(), 2);
                assert_eq!(results[0].rows, 1);
                assert_eq!(results[1].columns["columns"], json!(["DATABASE()", "2"]));
                assert_eq!(results[1].columns["right_aligned"], json!([false, true]));
                let families: Vec<&Value> = results[1].columns["types"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|column| &column["family"])
                    .collect();
                assert_eq!(families, [&json!("text"), &json!("integer")]);
                assert_eq!(results[1].end["namespace"][0], "mysql");
                assert!(results.iter().all(|result| result.started));

                // Selected text only: the WHERE clause outside the selection does not run.
                let text = "SELECT 1; SELECT 2 FROM DUAL WHERE 1 = 0;";
                let selection = json!([{ "start": 0, "end": 28 }]);
                let request = json!({ "sql": text, "selection": selection, "exact": true });
                let (batch, results) = run(&mut socket, request).await;
                let sqls: Vec<&Value> = batch["queries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|query| &query["sql"])
                    .collect();
                assert_eq!(sqls, [&json!("SELECT 1"), &json!("SELECT 2 FROM DUAL")]);
                assert_eq!(results[1].rows, 1);

                // Stop: the running queries are interrupted well before their end.
                let started = std::time::Instant::now();
                let request =
                    json!({ "type": "run", "sql": "SELECT SLEEP(30); SELECT SLEEP(30);" });
                socket
                    .send(ClientMessage::Text(request.to_string().into()))
                    .await
                    .unwrap();
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let cancel = json!({ "type": "cancel" }).to_string();
                socket
                    .send(ClientMessage::Text(cancel.into()))
                    .await
                    .unwrap();
                let mut errors = 0;
                loop {
                    let message = next_json(&mut socket).await;
                    match message["type"].as_str().unwrap() {
                        "error" => {
                            assert_eq!(message["message"], "query interrupted by the user");
                            errors += 1;
                        }
                        "batch_done" => break,
                        _ => {}
                    }
                }
                assert_eq!(errors, 2);
                assert!(started.elapsed() < std::time::Duration::from_secs(10));

                // Closing a tab: only its query is interrupted, the other one goes to the end.
                let started = std::time::Instant::now();
                let request = json!({ "type": "run", "sql": "SELECT SLEEP(30); SELECT SLEEP(1);" });
                socket
                    .send(ClientMessage::Text(request.to_string().into()))
                    .await
                    .unwrap();
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                let cancel = json!({ "type": "cancel_query", "query": 0 }).to_string();
                socket
                    .send(ClientMessage::Text(cancel.into()))
                    .await
                    .unwrap();
                let (mut interrupted, mut finished) = (Vec::new(), Vec::new());
                loop {
                    let message = next_json(&mut socket).await;
                    match message["type"].as_str().unwrap() {
                        "error" => interrupted.push(message["query"].clone()),
                        "done" => finished.push(message["query"].clone()),
                        "batch_done" => break,
                        _ => {}
                    }
                }
                assert_eq!((interrupted, finished), (vec![json!(0)], vec![json!(1)]));
                assert!(started.elapsed() < std::time::Duration::from_secs(10));

                // Nothing to run: session error.
                let (error, _) = run(&mut socket, json!({ "sql": " -- nothing" })).await;
                assert_eq!(error["message"], "no query to run");
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn closing_the_editor_session_ends_it_at_once() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    for server in test_servers::of(Flavor::MariaDb) {
        server.with_database("session_closing", async |target| {
        let (address, _, editor_id) = start(&target).await;
        let url = format!("ws://{address}/api/editors/{editor_id}/session");
        let (mut socket, _) = connect_async(&url).await.unwrap();
        assert_eq!(
            next_json(&mut socket).await["namespace"][0],
            target.settings.database_name
        );
        let result = run_one(&mut socket, "USE mysql", None).await;
        assert_eq!(result.end["namespace"][0], "mysql");

        // DELETE on the session, in plain HTTP: no HTTP client among the dependencies.
        let mut http = TcpStream::connect(&address).await.unwrap();
        let request = format!(
            "DELETE /api/editors/{editor_id}/session HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        );
        http.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        http.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 204"), "{answer}");

        // The WebSocket closes, without waiting for the keep-alive delay.
        let closed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while let Some(Ok(message)) = socket.next().await {
                if matches!(message, ClientMessage::Close(_)) {
                    break;
                }
            }
        })
        .await;
        assert!(closed.is_ok());

        // A new WebSocket opens another session, on the last current
        // database of the editor.
        let (mut socket, _) = connect_async(&url).await.unwrap();
        let ready = next_json(&mut socket).await;
        assert_eq!(
            (ready["type"].as_str(), ready["namespace"][0].as_str()),
            (Some("ready"), Some("mysql"))
        );
        }).await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn editor_session_opens_on_the_requested_database() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_requested_database", async |target| {
                let (address, _, editor_id) = start(&target).await;
                let url = format!(
                    "ws://{address}/api/editors/{editor_id}/session?namespace=%5B%22mysql%22%5D"
                );
                let (mut socket, _) = connect_async(&url).await.unwrap();
                // Ready on the requested database at once, without going through the
                // connection's database.
                let ready = next_json(&mut socket).await;
                assert_eq!(
                    (ready["type"].as_str(), ready["namespace"][0].as_str()),
                    (Some("ready"), Some("mysql"))
                );
            })
            .await;
    }
}

/// Sends a `use` request for `namespace` and returns its answer.
async fn use_namespace(socket: &mut ClientSocket, namespace: &[&str]) -> Value {
    exchange(socket, &json!({ "type": "use", "namespace": namespace })).await
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn a_postgresql_session_opens_again_on_another_database() {
    for server in test_servers::of(Flavor::Postgresql) {
        server
            .with_database("session_reopened", async |target| {
                let database = target.settings.database_name.clone();
                let new = NewConnection {
                    name: "test".to_string(),
                    engine: Engine::Postgresql,
                    settings: NewSettings::Server(NewServerSettings {
                        host: target.settings.host.clone(),
                        port: target.settings.port,
                        username: target.settings.username.clone(),
                        password: target.settings.password.clone(),
                        database_name: database.clone(),
                        tls_mode: TlsMode::Disable,
                        tls_authority: String::new(),
                    }),
                    init_sql: String::new(),
                    session_timeout_minutes: 5,
                    show_system_schemas: true,
                };
                let (address, _, editor_id) = start_connection(&new, None).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                let ready = next_json(&mut socket).await;
                assert_eq!(ready["namespace"], json!([database, "public"]));

                // Another schema of the same database: in place.
                assert_eq!(
                    use_namespace(&mut socket, &[&database, "pg_catalog"]).await,
                    json!({ "type": "namespace", "namespace": [database, "pg_catalog"] })
                );
                // Another database: the connection opens again on it.
                assert_eq!(
                    use_namespace(&mut socket, &["postgres", "public"]).await,
                    json!({ "type": "namespace", "namespace": ["postgres", "public"] })
                );
                let result = run_one(&mut socket, "SELECT current_database()", None).await;
                assert_eq!(result.end["namespace"], json!(["postgres", "public"]));
                // Refused while a transaction is open, which stays open.
                assert_eq!(
                    run_transaction(&mut socket, "BEGIN").await,
                    (vec![json!("open")], Value::Null)
                );
                let refusal = use_namespace(&mut socket, &[&database, "public"]).await;
                assert_eq!(
                    refusal["detail"]["code"], "database_change_in_transaction",
                    "{refusal}"
                );
                // A statement that fails leaves the transaction failed.
                assert_eq!(
                    run_transaction(&mut socket, "SELECT nope").await,
                    (vec![json!("failed")], json!("query_failed"))
                );
                assert_eq!(
                    run_transaction(&mut socket, "ROLLBACK").await,
                    (vec![json!("none")], Value::Null)
                );
                // An unknown database keeps the connection open.
                let refusal = use_namespace(&mut socket, &["missing", "public"]).await;
                assert_eq!(refusal["type"], "error", "{refusal}");
                assert_eq!(
                    use_namespace(&mut socket, &[&database, "public"]).await,
                    json!({ "type": "namespace", "namespace": [database, "public"] })
                );
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn a_clickhouse_session_reads_and_refuses_the_writes() {
    for server in test_servers::of(Flavor::Clickhouse) {
        server
            .with_database("session_server", async |target| {
                let database = target.settings.database_name.clone();
                let new = NewConnection {
                    name: "test".to_string(),
                    engine: Engine::Clickhouse,
                    settings: NewSettings::Server(NewServerSettings {
                        host: target.settings.host.clone(),
                        port: target.settings.port,
                        username: target.settings.username.clone(),
                        password: target.settings.password.clone(),
                        database_name: database.clone(),
                        tls_mode: TlsMode::Disable,
                        tls_authority: String::new(),
                    }),
                    init_sql: "SET join_use_nulls = 1".to_string(),
                    session_timeout_minutes: 5,
                    show_system_schemas: true,
                };
                new.validate().unwrap();
                // Not read-only, every switch off.
                let (address, _, editor_id) = start_connection(&new, Some(&[])).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                let ready = next_json(&mut socket).await;
                assert_eq!(ready["type"], "ready", "{ready}");
                assert_eq!(ready["namespace"], json!([database]));

                // The on-connect statement holds, and the default limit is added.
                let result = run_one(
                    &mut socket,
                    "SELECT number, getSetting('join_use_nulls') FROM system.numbers",
                    Some(1000),
                )
                .await;
                assert_eq!(result.end["type"], "done", "{result:?}");
                assert_eq!(result.rows, 1000);
                assert_eq!(result.columns["limit"], "added");
                assert_eq!(result.cells[999][0], "999");
                // Another database of the server, in place.
                assert_eq!(
                    use_namespace(&mut socket, &["analytics"]).await,
                    json!({ "type": "namespace", "namespace": ["analytics"] })
                );
                let result = run_one(&mut socket, "SELECT count() FROM countries", None).await;
                assert_eq!(result.cells, [json!(["8"])], "{result:?}");
                // A write under a switch that is off, named by its kind.
                let sql = "ALTER TABLE visits DELETE WHERE 1";
                let refused = run_one(&mut socket, sql, None).await;
                assert_eq!(
                    refused.end["detail"],
                    json!({ "code": "write_not_allowed", "kinds": ["delete"] }),
                    "{refused:?}"
                );
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn editor_session_survives_a_disconnect() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_disconnect", async |target| {
                let (address, _, editor_id) = start(&target).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                assert_eq!(
                    next_json(&mut socket).await["namespace"][0],
                    target.settings.database_name
                );

                // The current database changes on the session's connection.
                let result = run_one(&mut socket, "USE mysql", None).await;
                assert_eq!(result.end["namespace"][0], "mysql");

                // A batch starts, then the page disappears before its end.
                let request = json!({ "type": "run", "sql": "SELECT SLEEP(2); SELECT 1;" });
                socket
                    .send(ClientMessage::Text(request.to_string().into()))
                    .await
                    .unwrap();
                let batch = next_json(&mut socket).await;
                assert_eq!(batch["type"], "batch");
                drop(socket);
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;

                // The page comes back: same session (mysql database), running batch
                // resumed with the same tabs, then continued to the end.
                let (mut socket, _) = connect_async(&url).await.unwrap();
                let ready = next_json(&mut socket).await;
                assert_eq!(
                    (ready["type"].as_str(), ready["namespace"][0].as_str()),
                    (Some("ready"), Some("mysql"))
                );
                let resume = next_json(&mut socket).await;
                assert_eq!(resume["type"], "resume");
                assert_eq!(resume["running"], true);
                let tabs = |message: &Value, key: &str| -> Vec<Value> {
                    message["queries"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|query| query[key].clone())
                        .collect()
                };
                assert_eq!(tabs(&resume, "tab"), tabs(&batch, "tab"));
                let mut done: Vec<u64> = resume["queries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|query| query["result"]["done"] == true)
                    .map(|query| query["query"].as_u64().unwrap())
                    .collect();
                loop {
                    let message = next_json(&mut socket).await;
                    match message["type"].as_str().unwrap() {
                        "done" => done.push(message["query"].as_u64().unwrap()),
                        "batch_done" => break,
                        kind => assert_ne!(kind, "error", "{message}"),
                    }
                }
                done.sort_unstable();
                assert_eq!(done, [0, 1]);
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn editor_session_tells_its_open_transaction() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_transaction", async |target| {
                // Read-only sessions, as by default.
                let (address, _, editor_id) = start(&target).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                assert_eq!(next_json(&mut socket).await["transaction"], "none");

                // What would lift the read-only mode is refused, and opens nothing.
                assert_eq!(
                    run_transaction(&mut socket, "START TRANSACTION READ WRITE").await,
                    (Vec::new(), json!("read_write_transaction_read_only"))
                );
                assert_eq!(
                    run_transaction(&mut socket, "START TRANSACTION").await,
                    (vec![json!("open")], Value::Null)
                );
                // Told on a change only.
                assert_eq!(
                    run_transaction(&mut socket, "SELECT 1").await,
                    (Vec::new(), Value::Null)
                );
                // The page comes back during the transaction.
                drop(socket);
                let (mut socket, _) = connect_async(&url).await.unwrap();
                assert_eq!(next_json(&mut socket).await["transaction"], "open");
                assert_eq!(
                    run_transaction(&mut socket, "COMMIT").await,
                    (vec![json!("none")], Value::Null)
                );
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn runs_all_in_sequence_while_a_transaction_is_open() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_sequence", async |target| {
                let (address, _, editor_id) = start(&target).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                next_json(&mut socket).await;
                // A variable of the session's connection, which the extra connections
                // of a parallel run do not have.
                run_one(&mut socket, "SET @x = 42", None).await;
                let reads = "SELECT 1 FROM DUAL WHERE @x = 42; SELECT 2 FROM DUAL WHERE @x = 42";
                assert_eq!(run_all_rows(&mut socket, reads).await, [0, 0]);

                run_transaction(&mut socket, "START TRANSACTION").await;
                assert_eq!(run_all_rows(&mut socket, reads).await, [1, 1]);
                run_transaction(&mut socket, "COMMIT").await;
                assert_eq!(run_all_rows(&mut socket, reads).await, [0, 0]);
            })
            .await;
    }
}

#[tokio::test]
#[ignore = "requires the development servers (docker compose up --detach --wait)"]
async fn editor_session_ends_when_the_server_closes_its_connection() {
    for server in test_servers::of(Flavor::MariaDb) {
        server
            .with_database("session_closed_by_server", async |target| {
                let (address, _, editor_id) = start(&target).await;
                let url = format!("ws://{address}/api/editors/{editor_id}/session");
                let (mut socket, _) = connect_async(&url).await.unwrap();
                next_json(&mut socket).await;
                run_transaction(&mut socket, "START TRANSACTION").await;

                // The server closes the connection after the COMMIT: the session ends.
                let request = json!({ "type": "run", "sql": "COMMIT RELEASE", "cursor": 0 });
                socket
                    .send(ClientMessage::Text(request.to_string().into()))
                    .await
                    .unwrap();
                let error = loop {
                    let message = next_json(&mut socket).await;
                    if message["type"] == "error" && message["query"].is_null() {
                        break message;
                    }
                };
                assert_eq!(error["detail"]["code"], "connection_closed_by_server");
                // Then the WebSocket closes.
                while let Some(Ok(message)) = socket.next().await {
                    assert!(!matches!(message, ClientMessage::Text(_)), "{message:?}");
                }
            })
            .await;
    }
}

#[tokio::test]
async fn a_sqlite_session_stays_on_main_whatever_the_database_asked_for() {
    let (address, _, editor_id) = start_connection(&memory_connection(), None).await;
    // SQLite changes no database: the one asked for is left aside.
    let url = format!("ws://{address}/api/editors/{editor_id}/session?database=other");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    assert_eq!(
        run_all_rows(&mut socket, "SELECT 1; SELECT 2").await,
        [1, 1]
    );
}

#[tokio::test]
async fn the_queries_of_a_sqlite_session_share_its_databases_in_memory() {
    let writes = [WriteKind::CreateTable, WriteKind::Insert];
    let (address, _, editor_id) = start_connection(&memory_connection(), Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    run_one(&mut socket, "CREATE TABLE t (x INTEGER)", None).await;
    run_one(&mut socket, "INSERT INTO t VALUES (1), (2)", None).await;
    // Without a transaction, each query of a batch runs on a connection of
    // its own, which sees the database in memory of the session.
    let reads = "SELECT x FROM t; SELECT x FROM t WHERE x = 2";
    assert_eq!(run_all_rows(&mut socket, reads).await, [2, 1]);
}

#[tokio::test]
async fn refuses_the_refresh_of_a_query_that_only_runs_again_from_the_editor() {
    let writes = [WriteKind::CreateTable, WriteKind::Insert];
    let (address, _, editor_id) = start_connection(&memory_connection(), Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    run_one(&mut socket, "CREATE TABLE t (x INTEGER)", None).await;

    // The batch tells which tabs can run their query again.
    let (batch, _) = run(
        &mut socket,
        json!({ "sql": "INSERT INTO t VALUES (1); SELECT x FROM t" }),
    )
    .await;
    let queries = batch["queries"].as_array().unwrap();
    assert_eq!(queries[0]["refresh_refusal"], "write");
    assert!(queries[1].get("refresh_refusal").is_none(), "{batch}");

    // The refresh of the insertion is refused, and runs nothing.
    let tab = queries[0]["tab"].clone();
    let (refused, _) = run(
        &mut socket,
        json!({ "sql": "INSERT INTO t VALUES (1)", "tab": tab }),
    )
    .await;
    assert_eq!(refused["detail"]["code"], "refresh_refused", "{refused}");
    let count = run_one(&mut socket, "SELECT COUNT(*) FROM t", None).await;
    assert_eq!(count.cells, [json!(["1"])]);
}

#[tokio::test]
async fn the_parallel_queries_of_a_sqlite_session_see_its_attached_databases() {
    let folder = tempfile::tempdir().unwrap();
    let [main, other] = ["main", "other"].map(|name| folder.path().join(format!("{name}.db")));
    rusqlite::Connection::open(&main).unwrap();
    rusqlite::Connection::open(&other)
        .unwrap()
        .execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES (1)")
        .unwrap();
    let new = NewConnection {
        name: "files".to_string(),
        settings: NewSettings::Files(NewFilesSettings {
            optimize: false,
            allowed_folders_only: true,
            allowed_folders: vec![folder.path().to_string_lossy().into_owned()],
            databases: vec![NewFileDatabase {
                alias: "main".to_string(),
                location: main.to_string_lossy().into_owned(),
                create: false,
            }],
        }),
        ..memory_connection()
    };
    let writes = [WriteKind::Attach, WriteKind::CreateTable];
    let (address, _, editor_id) = start_connection(&new, Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;

    // Attached in SQL: each connection of a parallel batch attaches it too.
    let attach = format!("ATTACH '{}' AS other", other.display());
    run_one(&mut socket, &attach, None).await;
    let reads = "SELECT a FROM other.t; SELECT count(*) FROM other.t";
    assert_eq!(run_all_rows(&mut socket, reads).await, [1, 1]);

    // A database private to the session's connection: the batch runs there,
    // in sequence.
    run_one(&mut socket, "ATTACH ':memory:' AS scratch", None).await;
    run_one(&mut socket, "CREATE TABLE scratch.x (a)", None).await;
    let reads = "SELECT count(*) FROM scratch.x; SELECT a FROM other.t";
    assert_eq!(run_all_rows(&mut socket, reads).await, [1, 1]);
}

#[tokio::test]
async fn tells_the_databases_of_a_sqlite_session_at_once_and_when_they_change() {
    let folder = tempfile::tempdir().unwrap();
    let other = attachable_database(folder.path(), "other");
    let writes = [WriteKind::Attach];
    let (address, _, editor_id) = start_connection(&memory_connection(), Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    assert_eq!(next_json(&mut socket).await["type"], "ready");
    let opening = next_json(&mut socket).await;
    assert_eq!(opening["type"], "databases", "{opening}");
    assert_eq!(opening["databases"][0]["location"]["scheme"], "memory");

    // On a main database in memory, the file is named by its URI.
    let uri = prisme_dialects::sqlite::files::file_uri(&other, false);
    let attached = batch_messages(&mut socket, &format!("ATTACH '{uri}' AS other")).await;
    let schemas: Vec<Value> = of_type(&attached, "databases")
        .iter()
        .flat_map(|message| message["databases"].as_array().unwrap().clone())
        .map(|database| database["alias"].clone())
        .collect();
    assert_eq!(schemas, [json!("main"), json!("other")]);
    // A read changes nothing: no message.
    let read = batch_messages(&mut socket, "SELECT 1").await;
    assert!(of_type(&read, "databases").is_empty());
    let detached = batch_messages(&mut socket, "DETACH other").await;
    assert_eq!(of_type(&detached, "databases").len(), 1);

    // A page that comes back gets them after `ready`.
    let (mut socket, _) = connect_async(&url).await.unwrap();
    assert_eq!(next_json(&mut socket).await["type"], "ready");
    let message = next_json(&mut socket).await;
    assert_eq!(message["type"], "databases");
    assert_eq!(message["databases"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn copies_a_database_of_a_sqlite_session_into_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join("copy.db");
    let writes = [WriteKind::CreateTable, WriteKind::Insert];
    let (address, _, editor_id) = start_connection(&memory_connection(), Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    run_one(&mut socket, "CREATE TABLE t (x INTEGER)", None).await;
    run_one(&mut socket, "INSERT INTO t VALUES (1), (2)", None).await;

    let mut backup = async |location: &str| -> Value {
        let request = json!({ "type": "backup", "alias": "main", "location": location });
        exchange(&mut socket, &request).await
    };
    let location = copy.to_string_lossy().into_owned();
    let copied = backup(&location).await;
    assert_eq!(copied["type"], "backed_up", "{copied}");
    assert_eq!(copied["location"]["scheme"], "file");
    let rows: i64 = rusqlite::Connection::open(&copy)
        .unwrap()
        .query_row("SELECT count(*) FROM t", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 2);
    // A file that exists is never overwritten; a URL is no file to create.
    for refused in [location.as_str(), "https://example.com/copy.db"] {
        let message = backup(refused).await;
        assert_eq!(message["type"], "error", "{message}");
    }
}

#[tokio::test]
async fn a_read_only_sqlite_session_copies_its_databases() {
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join("copy.db");
    let (address, _, editor_id) = start_connection(&memory_connection(), None).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    let request = json!({
        "type": "backup",
        "alias": "main",
        "location": copy.to_string_lossy(),
    });
    let message = exchange(&mut socket, &request).await;
    assert_eq!(message["type"], "backed_up", "{message}");
    assert!(copy.exists());
}

#[tokio::test]
async fn attaches_and_detaches_a_database_of_a_sqlite_session() {
    let folder = tempfile::tempdir().unwrap();
    let other = attachable_database(folder.path(), "other");
    // A read-only session, without switches: the request comes from the
    // navigator.
    let (address, _, editor_id) = start_connection(&memory_connection(), None).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;

    let mut send = async |request: Value| -> Value { exchange(&mut socket, &request).await };
    let schemas = |message: &Value| -> Vec<String> {
        assert_eq!(message["type"], "databases", "{message}");
        message["databases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|database| database["alias"].as_str().unwrap().to_string())
            .collect()
    };
    let attached = send(json!({ "type": "attach", "alias": "other", "location": other })).await;
    assert_eq!(schemas(&attached), ["main", "other"]);
    assert_eq!(attached["databases"][1]["location"]["scheme"], "file");
    let missing = folder
        .path()
        .join("missing.db")
        .to_string_lossy()
        .into_owned();
    for (alias, location) in [("gone", missing.as_str()), ("temp", other.as_str())] {
        let refused = send(json!({ "type": "attach", "alias": alias, "location": location })).await;
        assert_eq!(refused["type"], "error", "{refused}");
    }
    let detached = send(json!({ "type": "detach", "alias": "other" })).await;
    assert_eq!(schemas(&detached), ["main"]);
    let refused = send(json!({ "type": "detach", "alias": "other" })).await;
    assert_eq!(refused["type"], "error", "{refused}");
}

#[tokio::test]
async fn the_parallel_queries_see_a_database_the_navigator_attached() {
    let folder = tempfile::tempdir().unwrap();
    let other = attachable_database(folder.path(), "other");
    let (address, _, editor_id) = start_connection(&memory_connection(), None).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    let request = json!({ "type": "attach", "alias": "other", "location": other });
    assert_eq!(exchange(&mut socket, &request).await["type"], "databases");
    let reads = "SELECT a FROM other.u; SELECT count(*) FROM other.u";
    assert_eq!(run_all_rows(&mut socket, reads).await, [3, 1]);
}

#[tokio::test]
async fn saves_a_database_attached_in_the_connection() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let folder = tempfile::tempdir().unwrap();
    let other = attachable_database(folder.path(), "other");
    let (address, connection_id, editor_id) = start_connection(&memory_connection(), None).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    let mut send = async |request: Value| -> Value { exchange(&mut socket, &request).await };
    let attach =
        |alias: &str| json!({ "type": "attach", "alias": alias, "location": other, "save": true });
    assert_eq!(send(attach("other")).await["type"], "databases");
    assert_eq!(send(attach("other_again")).await["type"], "databases");
    // Detached from the session only, it stays in the connection: saved
    // again, whatever its case, it is refused, and detached again from the
    // session.
    let detached = send(json!({ "type": "detach", "alias": "other" })).await;
    assert_eq!(detached["type"], "databases", "{detached}");
    let refused = send(attach("OTHER")).await;
    assert_eq!(refused["type"], "error", "{refused}");
    assert_eq!(refused["detail"]["code"], "duplicate_alias", "{refused}");
    let detached = send(json!({ "type": "detach", "alias": "OTHER" })).await;
    assert_eq!(detached["type"], "error", "{detached}");

    // The connection holds the databases saved, in their order.
    // In plain HTTP: no HTTP client among the dependencies.
    let mut http = TcpStream::connect(&address).await.unwrap();
    let request =
        format!("GET /api/connections HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    http.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    http.read_to_string(&mut answer).await.unwrap();
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    let connections: Value = serde_json::from_str(body).unwrap();
    let saved = connections
        .as_array()
        .unwrap()
        .iter()
        .find(|connection| connection["id"] == connection_id)
        .unwrap()
        .clone();
    let schemas: Vec<&str> = saved["settings"]["databases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|database| database["alias"].as_str().unwrap())
        .collect();
    assert_eq!(schemas, ["main", "other", "other_again"]);
}

#[tokio::test]
async fn refuses_a_path_alone_on_a_main_database_in_memory() {
    let folder = tempfile::tempdir().unwrap();
    let other = attachable_database(folder.path(), "other");
    let writes = [WriteKind::Attach];
    let (address, _, editor_id) = start_connection(&memory_connection(), Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;

    let result = run_one(&mut socket, &format!("ATTACH '{other}' AS other"), None).await;
    let detail = result.end["detail"].clone();
    assert_eq!(detail["code"], "attach_path_in_memory", "{detail}");
    assert_eq!(detail["path"], other.as_str());
    // The URI the refusal gives attaches the file.
    let uri = detail["uri"].as_str().unwrap().to_string();
    let result = run_one(&mut socket, &format!("ATTACH '{uri}' AS other"), None).await;
    assert_eq!(result.end["type"], "done", "{:?}", result.end);
    let result = run_one(&mut socket, "SELECT a FROM other.u", None).await;
    assert_eq!(result.rows, 3);
}

#[tokio::test]
async fn a_duckdb_session_follows_its_attachments_and_its_current_database() {
    let mut connection = memory_connection();
    connection.engine = Engine::Duckdb;
    let writes = [WriteKind::Attach];
    let (address, _, editor_id) = start_connection(&connection, Some(&writes)).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    let ready = next_json(&mut socket).await;
    assert_eq!(ready["type"], "ready", "{ready}");
    assert_eq!(ready["namespace"], json!(["memory", "main"]));
    assert_eq!(next_json(&mut socket).await["type"], "databases");

    let attached = batch_messages(&mut socket, "ATTACH ':memory:' AS scratch").await;
    let listed = of_type(&attached, "databases");
    assert_eq!(listed.len(), 1, "{attached:?}");
    let aliases: Vec<&str> = listed[0]["databases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|database| database["alias"].as_str().unwrap())
        .collect();
    assert_eq!(aliases, ["memory", "scratch"]);

    // `USE` written in SQL changes the current database of the session.
    let used = batch_messages(&mut socket, "USE scratch").await;
    let done = of_type(&used, "done");
    assert_eq!(done.len(), 1, "{used:?}");
    assert_eq!(done[0]["namespace"], json!(["scratch", "main"]));

    let back = batch_messages(&mut socket, "USE memory").await;
    assert_eq!(
        of_type(&back, "done")[0]["namespace"],
        json!(["memory", "main"])
    );
    let detached = batch_messages(&mut socket, "DETACH scratch").await;
    let listed = of_type(&detached, "databases");
    assert_eq!(listed.len(), 1, "{detached:?}");
    assert_eq!(listed[0]["databases"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn tells_how_far_a_duckdb_query_has_gone() {
    let mut connection = memory_connection();
    connection.engine = Engine::Duckdb;
    // A session that may write, none allowed: DuckDB opens no database in
    // memory read-only.
    let (address, _, editor_id) = start_connection(&connection, Some(&[])).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    let messages = batch_messages(
        &mut socket,
        "SELECT count(*) FROM range(400000000) WHERE range % 7 = 0",
    )
    .await;
    let progress = of_type(&messages, "progress");
    assert!(!progress.is_empty(), "{messages:?}");
    for message in &progress {
        assert_eq!(message["query"], 0);
        let share = message["progress"]["fraction"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&share), "{message}");
        assert!(message["progress"]["stage"].is_null(), "{message}");
    }
    // Told only when it changes, before the end of the query.
    let shares: Vec<f64> = progress
        .iter()
        .map(|message| message["progress"]["fraction"].as_f64().unwrap())
        .collect();
    assert!(
        shares.windows(2).all(|pair| pair[0] != pair[1]),
        "{shares:?}"
    );
    let done = messages
        .iter()
        .position(|message| message["type"] == "done")
        .unwrap();
    let first = messages
        .iter()
        .position(|message| message["type"] == "progress")
        .unwrap();
    assert!(first < done);
}

#[tokio::test]
async fn runs_a_text_as_large_as_a_message_of_the_session() {
    let (address, _, editor_id) = start_connection(&memory_connection(), None).await;
    let url = format!("ws://{address}/api/editors/{editor_id}/session");
    let (mut socket, _) = connect_async(&url).await.unwrap();
    opened(&mut socket).await;
    // A single frame, as a browser sends it: above the 16,777,216 bytes of the frames
    // of tungstenite by default, within `MESSAGE_MAX_BYTES`.
    let query = "SELECT 1;\n-- ";
    let room = super::MESSAGE_MAX_BYTES - 100;
    let sql = format!("{query}{}", "-".repeat(room - query.len()));
    let batch = batch_messages(&mut socket, &sql).await;
    assert_eq!(batch[0]["type"], "batch", "{}", batch[0]);
    assert_eq!(batch[0]["queries"][0]["sql"], "SELECT 1");

    // A message beyond it closes the socket.
    let sql = "-".repeat(super::MESSAGE_MAX_BYTES + 1);
    let request = json!({ "type": "run", "sql": sql, "cursor": 0 });
    let _ = socket
        .send(ClientMessage::Text(request.to_string().into()))
        .await;
    let closed = loop {
        match socket.next().await {
            Some(Ok(ClientMessage::Close(_)) | Err(_)) | None => break true,
            Some(Ok(ClientMessage::Text(text))) if text.contains("\"batch\"") => break false,
            Some(Ok(_)) => {}
        }
    };
    assert!(closed);
}
