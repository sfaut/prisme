//! Tests of the runs of the cells of a notebook, from the session of the page
//! to the file of the notebook, on DuckDB in memory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use prisme_connectors::api::Namespace;
use prisme_connectors::columns::Cell;

use super::*;
use crate::notebooks::cells::{self, CellKind, CellSource, NewCell};
use crate::notebooks::files;
use crate::notebooks::runs::{self, CellRun, RunOutcome};
use crate::notebooks::{self, NotebookInput};

/// Connections created before that of the next notebook.
static NEXT_CONNECTION: AtomicU32 = AtomicU32::new(10);

/// Notebook of a test, its session and its folder, deleted with it.
struct Book {
    state: AppState,
    user_id: i64,
    id: i64,
    connection_id: i64,
    socket: ClientSocket,
    folder: PathBuf,
}

impl Drop for Book {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Book {
    /// Notebook without a cell, with a session open on DuckDB in memory that
    /// allows `writes`.
    async fn open(name: &str, writes: &[WriteKind]) -> Self {
        let folder =
            std::env::temp_dir().join(format!("prisme-cells-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut connection = memory_connection();
        connection.engine = Engine::Duckdb;
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        allow_writes(&db, user_id, writes);
        // The sessions of a connection share its instance of DuckDB, by its id:
        // each notebook takes its own, away from the other tests.
        let others = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
        let mut connection_id = 0;
        for number in 0..=others {
            connection.name = format!("memory {number}");
            connection_id = connections::insert(&db, &key, user_id, &connection).unwrap();
        }
        let input = NotebookInput {
            name: "ventes".to_string(),
        };
        let id = notebooks::create(&db, user_id, &input).unwrap().id;
        let state = AppState::new(db, key, user_id, Folders::of(&folder));
        let address = crate::test_support::serve(router(state.clone())).await;
        let url = format!("ws://{address}/api/notebooks/{id}/sessions/{connection_id}");
        let (mut socket, _) = connect_async(&url).await.unwrap();
        opened(&mut socket).await;
        Self {
            state,
            user_id,
            id,
            connection_id,
            socket,
            folder,
        }
    }

    /// Adds a SQL cell on `namespace`, and returns its id.
    async fn cell(&self, namespace: &[&str]) -> i64 {
        self.cell_from(CellSource::Connection {
            connection_id: Some(self.connection_id),
            namespace: Namespace(namespace.iter().map(ToString::to_string).collect()),
        })
        .await
    }

    /// Adds a SQL cell that reads `source`, named `cellule_N` from its rank,
    /// and returns its id.
    async fn cell_from(&self, source: CellSource) -> i64 {
        let new = NewCell {
            kind: CellKind::Sql,
            position: 0,
            word: "cellule".to_string(),
            source: Some(source),
        };
        let (user_id, id) = (self.user_id, self.id);
        self.state
            .with_db(move |db, _| cells::insert(db, user_id, id, &new))
            .await
            .unwrap()
            .unwrap()
            .id
    }

    /// Sends the text `sql` of the cell, without waiting for its end.
    async fn send(&mut self, cell: i64, sql: &str) {
        let request = json!({ "type": "run", "sql": sql, "cell": cell });
        self.socket
            .send(ClientMessage::Text(request.to_string().into()))
            .await
            .unwrap();
    }

    /// Runs the text `sql` of the cell to its end: the session error that
    /// refused it, or its results.
    async fn run(&mut self, cell: i64, sql: &str) -> (Value, Vec<Received>) {
        run(&mut self.socket, json!({ "sql": sql, "cell": cell })).await
    }

    /// Session on the results of the notebook.
    async fn results(&self) -> ClientSocket {
        let address = crate::test_support::serve(router(self.state.clone())).await;
        let url = format!("ws://{address}/api/notebooks/{}/sessions/results", self.id);
        let (mut socket, _) = connect_async(&url).await.unwrap();
        opened(&mut socket).await;
        socket
    }

    /// Runs kept of the cells.
    async fn runs(&self) -> Vec<CellRun> {
        let (user_id, id) = (self.user_id, self.id);
        self.state
            .with_db(move |db, _| runs::list(db, user_id, id))
            .await
            .unwrap()
            .unwrap()
    }

    /// Tables of the file: the run of each, whether it is partial, and its
    /// rows.
    async fn tables(&self) -> Vec<(i64, bool, Vec<Vec<Cell>>)> {
        let Some(file) = files::open(&self.state, self.id, false).await.unwrap() else {
            return Vec::new();
        };
        let mut tables = Vec::new();
        for (run_id, table) in file.tables().unwrap() {
            let run = self.runs().await.into_iter().find(|run| run.id == run_id);
            let columns: Vec<_> = run
                .unwrap()
                .columns
                .into_iter()
                .map(|column| prisme_connectors::results::ResultColumn {
                    name: column.name,
                    type_info: column.type_info,
                })
                .collect();
            let rows = file
                .rows(&table, Engine::Duckdb, &columns, 0, 100_000)
                .unwrap();
            tables.push((run_id, table.partial, rows));
        }
        tables
    }
}

#[tokio::test]
async fn a_cell_runs_whole_without_a_limit_and_keeps_its_result() {
    let mut book = Book::open("whole", &[]).await;
    let cell = book.cell(&[]).await;
    let (batch, results) = book
        .run(cell, "SET threads = 1; SELECT i FROM range(25000) t(i);")
        .await;
    assert_eq!(batch["cell"], json!({ "id": cell }));
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].rows, 25_000);
    assert_eq!(results[1].end["truncated"], false);

    let runs = book.runs().await;
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(batch["queries"][1]["tab"], run.id);
    assert_eq!(
        (run.outcome, run.row_count, run.columns.len()),
        (RunOutcome::Success, 25_000, 1)
    );
    assert_eq!(run.namespace.0, ["memory", "main"]);
    assert!(!run.ended_at.is_empty() && run.received_bytes > 0);
    let tables = book.tables().await;
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].0, tables[0].1), (run.id, false));
    assert_eq!(tables[0].2.len(), 25_000);
    assert_eq!(tables[0].2[24_999], [Some("24999".to_string())]);
}

#[tokio::test]
async fn refuses_a_second_result_before_anything_runs() {
    let mut book = Book::open("second", &[]).await;
    let cell = book.cell(&[]).await;
    let (error, results) = book.run(cell, "SELECT 1; SELECT 2").await;
    assert_eq!(error["detail"]["code"], "second_result", "{error}");
    assert!(results.is_empty());
    assert!(book.runs().await.is_empty());
    let (error, _) = book.run(cell, "  -- nothing").await;
    assert_eq!(error["detail"]["code"], "no_query", "{error}");
}

#[tokio::test]
async fn a_failed_run_leaves_the_former_result() {
    let mut book = Book::open("failed", &[]).await;
    let cell = book.cell(&[]).await;
    book.run(cell, "SELECT 1 AS n").await;
    let first = book.runs().await[0].id;
    // The first failure is that of the run, and skips the rest.
    book.run(cell, "SELECT * FROM missing; SET threads = 1")
        .await;
    let runs = book.runs().await;
    let kept: Vec<_> = runs.iter().map(|run| (run.id, run.outcome)).collect();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0], (first, RunOutcome::Success));
    assert_eq!(kept[1].1, RunOutcome::Error);
    let failure = runs[1].error.as_ref().unwrap().to_string();
    assert!(failure.contains("missing"), "{failure}");
    assert_eq!(
        book.tables().await,
        [(first, false, vec![vec![Some("1".to_string())]])]
    );
    // A success replaces both.
    book.run(cell, "SELECT 2 AS n").await;
    let runs = book.runs().await;
    assert_eq!(runs.len(), 1);
    assert_eq!(
        book.tables().await,
        [(runs[0].id, false, vec![vec![Some("2".to_string())]])]
    );
}

#[tokio::test]
async fn a_stopped_run_keeps_its_rows_apart() {
    let mut book = Book::open("stopped", &[]).await;
    let cell = book.cell(&[]).await;
    book.run(cell, "SELECT 1 AS n").await;
    book.send(cell, "SELECT i AS n FROM range(2000000000) t(i)")
        .await;
    while next_json(&mut book.socket).await["type"] != "rows" {}
    book.socket
        .send(ClientMessage::Text(
            json!({ "type": "cancel" }).to_string().into(),
        ))
        .await
        .unwrap();
    while next_json(&mut book.socket).await["type"] != "batch_done" {}
    let runs = book.runs().await;
    assert_eq!(runs[1].outcome, RunOutcome::Stopped);
    assert!(runs[1].row_count > 0);
    let file = files::open(&book.state, book.id, false)
        .await
        .unwrap()
        .unwrap();
    let mut partial: Vec<bool> = file
        .tables()
        .unwrap()
        .into_iter()
        .map(|(_, table)| table.partial)
        .collect();
    partial.sort_unstable();
    assert_eq!(partial, [false, true]);
}

#[tokio::test]
async fn each_cell_runs_on_its_own_database() {
    let mut book = Book::open("namespace", &[WriteKind::Attach]).await;
    let opening = book.cell(&[]).await;
    let chosen = book.cell(&["scratch", "main"]).await;
    let missing = book.cell(&["absent", "main"]).await;
    book.run(opening, "ATTACH ':memory:' AS scratch").await;
    let read = "SELECT current_database() AS d";
    let mut read_on = async |cell| book.run(cell, read).await.1.remove(0);
    assert_eq!(read_on(chosen).await.cells, [json!(["scratch"])]);
    // Without a choice, that of the connection, whatever ran before.
    assert_eq!(read_on(opening).await.cells, [json!(["memory"])]);
    assert_eq!(read_on(missing).await.end["type"], "error");
    assert_eq!(read_on(chosen).await.cells, [json!(["scratch"])]);
    let runs = book.runs().await;
    let failed = runs.iter().find(|run| run.cell_id == missing).unwrap();
    assert_eq!(failed.outcome, RunOutcome::Error);
}

#[tokio::test]
async fn a_cell_on_the_notebook_reads_the_results_of_the_others() {
    let mut book = Book::open(
        "links",
        &[WriteKind::CreateTable, WriteKind::Insert, WriteKind::Delete],
    )
    .await;
    let first = book.cell(&[]).await;
    let second = book.cell_from(CellSource::Notebook).await;
    let third = book.cell_from(CellSource::Notebook).await;
    book.run(first, "SELECT i AS n FROM range(3) t(i)").await;
    let names = {
        let (user_id, id) = (book.user_id, book.id);
        book.state
            .with_db(move |db, _| cells::list(db, user_id, id))
            .await
            .unwrap()
            .unwrap()
    };
    let name = |id: i64| {
        names
            .iter()
            .find(|cell| cell.id == id)
            .unwrap()
            .name
            .clone()
    };
    let (one, two, three) = (name(first), name(second), name(third));

    let mut results = book.results().await;
    let mut ask =
        async |cell: i64, sql: String| run(&mut results, json!({ "sql": sql, "cell": cell })).await;
    let (_, received) = ask(second, format!("SELECT sum(n) AS total FROM {one}")).await;
    assert_eq!(received[0].rows, 1, "{:?}", received[0].end);
    let runs = book.runs().await;
    let read = runs.iter().find(|run| run.cell_id == first).unwrap().id;
    let own = runs.iter().find(|run| run.cell_id == second).unwrap();
    assert_eq!(
        (own.connection_id, own.outcome),
        (None, RunOutcome::Success)
    );
    assert_eq!(
        own.reads,
        [runs::RunRead {
            cell_id: first,
            run_id: read
        }]
    );

    // A result changes by its run alone, however it is named.
    for sql in [
        format!("DELETE FROM {one}"),
        format!("INSERT INTO results.{one} VALUES (4)"),
        format!("CREATE TABLE {three} (n INTEGER)"),
        "CREATE TABLE prisme.x (n INTEGER)".to_string(),
        "USE results; CREATE TABLE stock (n INTEGER)".to_string(),
    ] {
        let (error, _) = ask(third, sql.clone()).await;
        assert_eq!(
            error["detail"]["code"], "result_protected",
            "{sql}: {error}"
        );
    }
    // The tables of the user are theirs, whatever the last cell looked up.
    let sql = "CREATE TABLE stock AS SELECT 7 AS n; SET search_path = 'notebook.prisme'";
    let (batch, received) = ask(third, sql.to_string()).await;
    assert_eq!(received.len(), 2, "{batch}");
    for statement in &received {
        assert_eq!(statement.end["type"], "done", "{}", statement.end);
    }
    let (_, received) = ask(third, format!("SELECT * FROM stock, {one}, {two}")).await;
    assert_eq!(received[0].rows, 3, "{:?}", received[0].end);
    let runs = book.runs().await;
    let last = runs.iter().find(|run| run.cell_id == third).unwrap();
    assert_eq!(last.reads.len(), 2);

    // The cell read runs again while the session of the results is open.
    book.run(first, "SELECT 5 AS n").await;
    let (_, received) = ask(third, format!("SELECT * FROM {one}")).await;
    assert_eq!(received[0].rows, 1, "{:?}", received[0].end);
    let (error, _) = ask(third, format!("SELECT * FROM {three}")).await;
    assert_eq!(error["detail"]["code"], "cell_cycle", "{error}");
}
