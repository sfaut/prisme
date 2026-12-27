//! Recorder of the results of a document, plugged into the relay of the
//! messages of its query session (`session_relay.rs`).
//!
//! The recorder follows the execution, the same for every document; where the
//! results go is that of its destination (`recorder/destination.rs`). What
//! follows describes that of an editor, its result tabs
//! (`recorder/editor_tabs.rs`).
//!
//! Each message sent to the client first goes through the recorder:
//!
//! - `batch`: the editor's unpinned tabs disappear, one tab per query is
//!   created; its id goes to the client with the query. A refresh keeps
//!   the tabs: its query runs again in its own tab, as its next run;
//! - `next_result`: a further result of a statement gets a tab of its own,
//!   after the tabs open;
//! - `started`, `columns`: the state of each query is noted in memory;
//! - `rows`: the rows are written to the internal database as they arrive,
//!   in chunks of about `CHUNK_ROWS` rows: only the chunk being filled and
//!   the one being written stay in memory, whatever the size of the result.
//!   A chunk is written in a task of its own, while the next one fills: the
//!   messages go on to the client during the write, which waits only if the
//!   previous chunk is still being written;
//! - `done`, `error`: the last chunk, then the state of the result, are
//!   written. A refresh writes the chunks of its run beside the saved result,
//!   which they replace only once it succeeds: on failure, they are deleted
//!   and the saved result stays as it was.
//!
//! The browser therefore never sends the results back: after a reload, it
//! reads them again as the server received them, chunk by chunk. At the end
//! of the session, an unfinished query is saved as failed.
//!
//! The current namespace of the session (`ready`, `namespace`, `done`) is
//! saved on the editor as it changes: the editor's next session opens on it
//! (`editors::namespace_of`). A namespace whose database no longer opens
//! (dropped, access withdrawn) is forgotten, so that the next session opens
//! on the connection's.
//!
//! The state of the last batch stays in memory until the next one, finished
//! queries included: a WebSocket that reattaches to the session receives it
//! as is (`snapshot`), then the rows received so far, read again from their
//! chunks, even if a query ended between the page reading the saved tabs and
//! reattaching.

pub(crate) mod destination;
pub(crate) mod editor_tabs;
pub(crate) mod notebook_cells;

use prisme_dialects::refresh::RefreshRefusal;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use prisme_connectors::api::Namespace;
use prisme_connectors::columns::Cell;
use serde::Serialize;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use ts_rs::TS;

use self::destination::{CellText, Destination, ResultRun, Rows};
use crate::api_error::ApiError;
use crate::editors::{SavedColumns, SavedResult};
use crate::error_detail::ErrorDetail;
use crate::query_session::ServerMessage;
use crate::query_session::protocol::BatchQuery;
use prisme_connectors::failure::ConnectFailure;

/// Rows of a chunk: the rows received are written once they reach this
/// number, at the end of the `rows` message that reaches it. About 1 MB of
/// JSON for 10 short columns: far below the largest value SQLite holds
/// (1,000,000,000 bytes) and the longest string of the page (536,870,888
/// characters), and few writes, 100 per million rows.
const CHUNK_ROWS: usize = 10_000;

/// Size of a chunk, in bytes of the `rows` messages of its rows: wide rows
/// are written before they reach `CHUNK_ROWS`.
const CHUNK_BYTES: u64 = 8_000_000;

/// Query of the last batch, as sent to a WebSocket that reattaches.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct ResumedQuery {
    /// Number of the query in the batch, repeated by its next messages.
    query: u32,
    /// Saved result tab of the query.
    tab: i64,
    /// Number of the tab in its default label, from 1.
    ordinal: u32,
    /// Text of the query, without a separator.
    sql: String,
    /// State of the result.
    result: SavedResult,
    /// Number of rows received so far, sent after `resume` by `resumed_rows`
    /// messages; 0 for a refresh that failed, whose tab keeps its saved
    /// result.
    resumed_rows: usize,
    /// Time elapsed since the query started, in microseconds; absent while
    /// it waits for its turn.
    started_us_ago: Option<u64>,
    /// Time elapsed since its columns were received, in microseconds; absent
    /// before.
    columns_us_ago: Option<u64>,
    /// Does the query refresh its tab? The saved result of the tab then
    /// stays until the query ends successfully.
    refresh: bool,
    /// Why its tab cannot run the query again, `null` when it can.
    refresh_refusal: Option<RefreshRefusal>,
}

/// Rows a query of the last batch has received so far, where they are: in
/// the chunks of its run, then in memory.
pub(crate) struct ReceivedRows {
    /// Number of the query in the batch.
    pub(crate) query: u32,
    /// Run whose chunks hold its rows.
    pub(crate) at: ResultRun,
    /// Number of chunks written, from position 0.
    pub(crate) chunks: u32,
    /// Rows received since the last chunk.
    pub(crate) pending: Vec<Vec<Cell>>,
}

/// Last batch, as a WebSocket that reattaches receives it.
pub(crate) struct Snapshot {
    /// Cell of a notebook the batch runs.
    pub(crate) cell: Option<i64>,
    /// Queries of the batch, by number, without their rows.
    pub(crate) queries: Vec<ResumedQuery>,
    /// Rows received by the queries that have some, by number.
    pub(crate) rows: Vec<ReceivedRows>,
}

/// Recorder of the results of a document.
pub(crate) struct Recorder {
    /// Where the results go.
    destination: Arc<dyn Destination>,
    /// Queries of the last batch, by number.
    records: Mutex<HashMap<u32, Record>>,
    /// Cell the last batch runs, in a notebook.
    cell: Mutex<Option<i64>>,
    /// Current namespace last saved for the document (empty: none), `None`
    /// before the first one: saved again only when it changes.
    namespace: Mutex<Option<Namespace>>,
}

/// Result of a query being recorded.
struct Record {
    /// Run whose chunks the query writes: 0 for a new tab, the one after the
    /// saved run for a refresh.
    at: ResultRun,
    /// Number of the tab in its default label, from 1.
    ordinal: u32,
    /// Text of the query.
    sql: String,
    /// State of the result.
    result: SavedResult,
    /// Number of chunks written.
    chunks: u32,
    /// Number of rows of the chunks written.
    written_rows: usize,
    /// Rows received since the chunk being written, or since the last chunk
    /// written.
    pending: Rows,
    /// Size of the `rows` messages of `pending`, in bytes.
    pending_bytes: u64,
    /// Chunk being written, the one after the `chunks` written.
    writing: Option<Writing>,
    /// Has a chunk failed to be written? The failure is logged once; its rows
    /// go back to the pending ones, and go with the next chunk.
    write_failed: bool,
    /// Instant the query started.
    started_at: Option<Instant>,
    /// Instant the columns were received, for the transfer time.
    columns_at: Option<Instant>,
    /// Does the query refresh its tab? Only a complete result is then saved.
    refresh: bool,
    /// Why its tab cannot run the query again, `None` when it can.
    refresh_refusal: Option<RefreshRefusal>,
}

impl Recorder {
    /// Creates the recorder of the results that go to `destination`.
    pub(crate) fn new(destination: impl Destination + 'static) -> Self {
        Self {
            destination: Arc::new(destination),
            records: Mutex::new(HashMap::new()),
            cell: Mutex::new(None),
            namespace: Mutex::new(None),
        }
    }

    /// Takes note of a message before it is sent to the client. For `batch`,
    /// completes each query with the id of its tab.
    pub(crate) async fn observe(&self, message: &mut ServerMessage) {
        self.follow_namespace(message).await;
        let mut records = self.records.lock().await;
        let bytes = serde_json::to_vec(message).map_or(0, |json| json.len() as u64);
        match message {
            ServerMessage::Batch { queries, cell } => {
                records.clear();
                *self.cell.lock().await = cell.as_ref().map(|cell| cell.id);
                match queries.as_mut_slice() {
                    [query] if query.tab > 0 => self.refresh(&mut records, query).await,
                    _ => {
                        let cell = cell.as_ref().map(|cell| CellText {
                            id: cell.id,
                            text: &cell.text,
                        });
                        self.create_tabs(&mut records, cell, queries).await;
                    }
                }
            }
            ServerMessage::BatchDone => self.destination.end_batch().await,
            ServerMessage::NextResult {
                statement,
                query,
                tab,
                ordinal,
            } => {
                // The tab of a further result has the text of its statement,
                // and its refusal of a refresh.
                if let Some((sql, refusal)) = records
                    .get(statement)
                    .map(|record| (record.sql.clone(), record.refresh_refusal))
                {
                    self.add_tab(&mut records, *query, sql, tab, ordinal).await;
                    if let Some(record) = records.get_mut(query) {
                        record.refresh_refusal = refusal;
                    }
                }
            }
            ServerMessage::Started { query } => {
                if let Some(record) = records.get_mut(query) {
                    record.result.started = true;
                    record.started_at = Some(Instant::now());
                }
            }
            ServerMessage::Columns {
                query,
                columns,
                right_aligned,
                types,
                sql,
                limit,
                expected_rows,
                execution_us,
                executed_at,
            } => {
                if let Some(record) = records.get_mut(query) {
                    let saved = SavedColumns {
                        columns: columns.clone(),
                        right_aligned: right_aligned.clone(),
                        types: types.clone(),
                        sql: sql.clone(),
                        limit: limit.clone(),
                        expected_rows: *expected_rows,
                        execution_us: *execution_us,
                        executed_at: *executed_at,
                    };
                    if !columns.is_empty() {
                        let started = self.destination.start_result(record.at, saved.clone());
                        if started.await.is_err() {
                            tracing::warn!("result not started, {}", self.destination.label());
                        }
                    }
                    record.result.columns = Some(saved);
                    record.result.bytes += bytes;
                    record.columns_at = Some(Instant::now());
                }
            }
            ServerMessage::Rows { query, rows } => {
                if let Some(record) = records.get_mut(query) {
                    record.pending.extend(rows.iter().cloned());
                    record.pending_bytes += bytes;
                    record.result.row_count += rows.len();
                    record.result.bytes += bytes;
                    if record.pending.len() >= CHUNK_ROWS || record.pending_bytes >= CHUNK_BYTES {
                        self.write_chunk(record).await;
                    }
                }
            }
            ServerMessage::Done {
                query,
                truncated,
                verb,
                outcome,
                ..
            } => {
                if let Some(record) = records.get_mut(query) {
                    record.result.done = true;
                    record.result.truncated = *truncated;
                    record.result.verb = *verb;
                    record.result.outcome.clone_from(outcome);
                    record.result.bytes += bytes;
                    // Saturates: 2^64 microseconds is about 584,000 years.
                    record.result.transfer_us = record.columns_at.map_or(0, |at| {
                        u64::try_from(at.elapsed().as_micros()).unwrap_or(u64::MAX)
                    });
                    self.flush(record).await;
                    self.save(record).await;
                }
            }
            ServerMessage::Error {
                query: Some(query),
                message,
                detail,
            } => {
                if let Some(record) = records.get_mut(query) {
                    record.result.done = true;
                    record.result.error = Some(message.clone());
                    record.result.error_detail = Some(detail.clone());
                    self.end_failed(record).await;
                }
            }
            _ => {}
        }
    }

    /// Saves the current namespace of the session on the document when a
    /// message gives it and it has changed, and forgets the saved namespace
    /// when the session cannot open on it. A failure is logged, without
    /// interrupting the session.
    async fn follow_namespace(&self, message: &ServerMessage) {
        match message {
            ServerMessage::Ready { namespace, .. }
            | ServerMessage::Namespace { namespace }
            | ServerMessage::Done { namespace, .. } => {
                let mut saved = self.namespace.lock().await;
                if saved.as_ref() == Some(namespace) {
                    return;
                }
                let written = self.destination.save_namespace(namespace.clone()).await;
                if written.is_ok() {
                    *saved = Some(namespace.clone());
                } else {
                    tracing::warn!("current namespace not saved, {}", self.destination.label());
                }
            }
            ServerMessage::Error {
                query: None,
                detail:
                    ErrorDetail::Connect {
                        failure:
                            ConnectFailure::UnknownDatabase { database, .. }
                            | ConnectFailure::DatabaseAccessDenied { database, .. },
                    },
                ..
            } => {
                let forgotten = self.destination.forget_namespace(database.clone()).await;
                if forgotten.is_err() {
                    tracing::warn!(
                        "saved namespace not forgotten, {}",
                        self.destination.label()
                    );
                }
            }
            _ => {}
        }
    }

    /// Last batch, query by query, where it stands, with where the rows
    /// received so far are.
    pub(crate) async fn snapshot(&self) -> Snapshot {
        let mut records = self.records.lock().await;
        // The chunks being written first: the rows announced are then in the
        // chunks written or in memory.
        for record in records.values_mut() {
            settle(record).await;
        }
        let mut queries: Vec<ResumedQuery> = records
            .iter()
            .map(|(&query, record)| ResumedQuery {
                query,
                tab: record.at.tab_id,
                ordinal: record.ordinal,
                sql: record.sql.clone(),
                result: record.result.clone(),
                resumed_rows: record.written_rows + record.pending.len(),
                started_us_ago: record.started_at.map(micros_since),
                columns_us_ago: record.columns_at.map(micros_since),
                refresh: record.refresh,
                refresh_refusal: record.refresh_refusal,
            })
            .collect();
        queries.sort_by_key(|query| query.query);
        let mut rows: Vec<ReceivedRows> = records
            .iter()
            .filter(|(_, record)| record.chunks > 0 || !record.pending.is_empty())
            .map(|(&query, record)| ReceivedRows {
                query,
                at: record.at,
                chunks: record.chunks,
                pending: record.pending.clone(),
            })
            .collect();
        rows.sort_by_key(|received| received.query);
        Snapshot {
            cell: *self.cell.lock().await,
            queries,
            rows,
        }
    }

    /// Chunk `position` of the run `at`, as saved:
    /// the JSON text of its rows. `None` if it does not exist.
    pub(crate) async fn chunk(
        &self,
        at: ResultRun,
        position: u32,
    ) -> Result<Option<String>, ApiError> {
        self.destination.chunk(at, position).await
    }

    /// End of the session: unfinished queries are saved as failed, except a
    /// refresh, whose tab keeps its saved result.
    pub(crate) async fn finish(&self) {
        let mut records = self.records.lock().await;
        for record in records.values_mut().filter(|record| !record.result.done) {
            record.result.done = true;
            let detail = ErrorDetail::SessionClosed;
            record.result.error = Some(detail.to_string());
            record.result.error_detail = Some(detail);
            self.end_failed(record).await;
        }
        self.destination.end_batch().await;
        records.clear();
    }

    /// New batch: each query gets a new tab, whose id, number, configuration of the Pivoteur, display
    /// of the grid and chart it takes.
    async fn create_tabs(
        &self,
        records: &mut HashMap<u32, Record>,
        cell: Option<CellText<'_>>,
        queries: &mut [BatchQuery],
    ) {
        let wanted = queries.iter().map(|q| (q.query, q.sql.clone())).collect();
        match self.destination.start_batch(cell, wanted).await {
            Ok(tabs) => {
                for (query, tab) in queries.iter_mut().zip(tabs) {
                    query.tab = tab.id;
                    query.ordinal = tab.ordinal;
                    query.pivot = Some(tab.pivot);
                    query.grid = tab.grid;
                    query.chart = Some(tab.chart);
                    let mut record = Record::new(
                        ResultRun {
                            tab_id: tab.id,
                            run: 0,
                        },
                        tab.ordinal,
                        &query.sql,
                        false,
                    );
                    record.refresh_refusal = query.refresh_refusal;
                    records.insert(query.query, record);
                }
            }
            Err(_) => tracing::warn!("result tabs not created, {}", self.destination.label()),
        }
    }

    /// Further result of a statement: a tab of its own, after the tabs open,
    /// whose id and number go to the client (`tab`, `ordinal`); without a
    /// tab created, the result is not recorded.
    async fn add_tab(
        &self,
        records: &mut HashMap<u32, Record>,
        query: u32,
        sql: String,
        tab: &mut i64,
        ordinal: &mut u32,
    ) {
        match self.destination.add_result(query, sql.clone()).await {
            Ok((tab_id, number)) => {
                (*tab, *ordinal) = (tab_id, number);
                records.insert(
                    query,
                    Record::new(ResultRun { tab_id, run: 0 }, number, &sql, false),
                );
            }
            Err(_) => tracing::warn!("result tab not created, {}", self.destination.label()),
        }
    }

    /// Refresh of a tab: the query runs again in it, as its next run, the
    /// other tabs stay. A tab that is not the document's (closed in the
    /// meantime, or another document's) loses its id: the result is then not
    /// recorded.
    async fn refresh(&self, records: &mut HashMap<u32, Record>, query: &mut BatchQuery) {
        let tab_id = query.tab;
        let started = self.destination.start_refresh(tab_id).await;
        if let Ok(Some((run, ordinal))) = started {
            let mut record = Record::new(ResultRun { tab_id, run }, ordinal, &query.sql, true);
            record.refresh_refusal = query.refresh_refusal;
            records.insert(query.query, record);
        } else {
            query.tab = 0;
        }
    }

    /// Starts the write of the pending rows as the next chunk of the query,
    /// once the chunk being written, if any, is written: one write at a time,
    /// in the order of the rows. Without effect if no rows are pending.
    async fn write_chunk(&self, record: &mut Record) {
        settle(record).await;
        if record.pending.is_empty() {
            return;
        }
        let rows = std::mem::take(&mut record.pending);
        let bytes = std::mem::take(&mut record.pending_bytes);
        let (at, position) = (record.at, record.chunks);
        let destination = Arc::clone(&self.destination);
        let task = tokio::spawn(async move { destination.write_chunk(at, position, rows).await });
        record.writing = Some(Writing { bytes, task });
    }

    /// Writes the pending rows as the last chunk of the query, and waits
    /// until every chunk is written, or failed.
    async fn flush(&self, record: &mut Record) {
        self.write_chunk(record).await;
        settle(record).await;
    }

    /// End of a query that failed or that the end of the session interrupted:
    /// its rows received so far are saved with its state; a refresh deletes
    /// the chunks of its run, and its tab keeps its saved result.
    async fn end_failed(&self, record: &mut Record) {
        if record.refresh {
            // A chunk still being written would land after the deletion.
            settle(record).await;
            if self.destination.discard_run(record.at).await.is_err() {
                let tab_id = record.at.tab_id;
                tracing::warn!("rows of a failed refresh not deleted, tab {tab_id}");
            }
            record.chunks = 0;
            record.written_rows = 0;
            record.pending.clear();
            record.pending_bytes = 0;
        } else {
            self.flush(record).await;
            self.save(record).await;
        }
    }

    /// Writes the state of the result of a query to its destination, its
    /// rows being already in their chunks; for a refresh, that succeeded,
    /// its run then replaces the saved one. A failure is logged, without
    /// interrupting the session.
    async fn save(&self, record: &Record) {
        let (at, result) = (record.at, record.result.clone());
        let saved = if record.refresh {
            self.destination.finish_refresh(at, result).await
        } else {
            self.destination.save(at, result).await
        };
        if saved.is_err() {
            tracing::warn!("result not saved, tab {}", at.tab_id);
        }
    }
}

/// Waits for the chunk of `record` being written, if any: written, it
/// counts among its chunks; failed, its rows go back before the pending ones,
/// to go with the next chunk, at the same position.
async fn settle(record: &mut Record) {
    let Some(writing) = record.writing.take() else {
        return;
    };
    let failed = match writing.task.await {
        Ok(Ok(count)) => {
            record.chunks += 1;
            record.written_rows += count;
            return;
        }
        Ok(Err(mut rows)) => {
            rows.append(&mut record.pending);
            record.pending = rows;
            record.pending_bytes += writing.bytes;
            "rows not saved"
        }
        // The task panicked: its rows are lost, the next chunks follow.
        Err(_) => "rows lost",
    };
    if !record.write_failed {
        record.write_failed = true;
        tracing::warn!("{failed}, tab {}", record.at.tab_id);
    }
}

impl Record {
    /// Empty result of the query `sql`, which writes the chunks of the run
    /// `at` and `refresh`es its tab or not.
    fn new(at: ResultRun, ordinal: u32, sql: &str, refresh: bool) -> Self {
        Self {
            at,
            ordinal,
            sql: sql.to_string(),
            result: SavedResult::default(),
            chunks: 0,
            written_rows: 0,
            pending: Vec::new(),
            pending_bytes: 0,
            writing: None,
            write_failed: false,
            started_at: None,
            columns_at: None,
            refresh,
            refresh_refusal: None,
        }
    }
}

/// Chunk being written, in a task of its own.
struct Writing {
    /// Size of the `rows` messages of its rows, in bytes.
    bytes: u64,
    /// Write of the chunk: the number of its rows once written, its rows if
    /// the write failed.
    task: JoinHandle<Result<usize, Rows>>,
}

/// Time elapsed since `instant`, in microseconds.
fn micros_since(instant: Instant) -> u64 {
    u64::try_from(instant.elapsed().as_micros()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::future::ready;

    use futures_util::FutureExt;
    use futures_util::future::BoxFuture;
    use prisme_connectors::outcome::StatementOutcome;
    use prisme_dialects::verb::StatementVerb;

    use super::editor_tabs::EditorTabs;
    use super::*;
    use crate::api::{AppState, Folders};
    use crate::documents::DocumentsError;
    use crate::editors::{self, NewEditor, NewTab};
    use crate::master_key::MasterKey;
    use crate::query_session::LimitReport;
    use crate::result_chart::ResultChart;
    use crate::store;
    use crate::tab_pivot::TabPivot;

    /// Rows of the chunks of the saved result of each tab of an editor, in
    /// display order, read as the page reads them.
    async fn saved_rows(
        state: &AppState,
        user_id: i64,
        editor_id: i64,
    ) -> Vec<(i64, Vec<Vec<Cell>>)> {
        state
            .with_db(move |db, _| {
                let tabs = editors::results_of(db, user_id, editor_id)?.unwrap();
                let mut saved = Vec::new();
                for tab in tabs {
                    let mut rows = Vec::new();
                    for position in 0..tab.chunks {
                        let text = editors::saved_chunk(db, user_id, tab.id, position)?.unwrap();
                        rows.extend(serde_json::from_str::<Vec<Vec<Cell>>>(&text)?);
                    }
                    saved.push((tab.id, rows));
                }
                Ok::<_, DocumentsError>(saved)
            })
            .await
            .unwrap()
    }

    /// Columns message of query 0, of a single column.
    fn columns() -> ServerMessage {
        ServerMessage::Columns {
            query: 0,
            columns: vec!["x".to_string()],
            right_aligned: vec![true],
            types: Vec::new(),
            sql: "SELECT 1".to_string(),
            limit: LimitReport::NotApplicable,
            expected_rows: None,
            execution_us: 0,
            executed_at: 0,
        }
    }

    /// Rows message of query 0, of the rows `from..to` of a single column.
    fn rows(from: usize, to: usize) -> ServerMessage {
        ServerMessage::Rows {
            query: 0,
            rows: (from..to).map(|row| vec![Some(row.to_string())]).collect(),
        }
    }

    /// Done message of query 0.
    fn done() -> ServerMessage {
        ServerMessage::Done {
            query: 0,
            row_count: 1,
            truncated: false,
            verb: StatementVerb::Other,
            outcome: StatementOutcome::default(),
            elapsed_ms: 1,
            namespace: Namespace::default(),
        }
    }

    #[tokio::test]
    async fn records_each_result_and_closes_unfinished_ones() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = editors::create(&db, user_id, &NewEditor::default()).unwrap();
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor.id));

        let mut batch = ServerMessage::Batch {
            cell: None,
            queries: (0..2)
                .map(|query| BatchQuery {
                    query,
                    tab: 0,
                    ordinal: 0,
                    sql: format!("SELECT {query}"),
                    start: 0,
                    end: 8,
                    pivot: None,
                    chart: None,
                    grid: None,
                    refresh_refusal: None,
                })
                .collect(),
        };
        recorder.observe(&mut batch).await;
        let ServerMessage::Batch { queries, .. } = &batch else {
            unreachable!()
        };
        assert!(queries.iter().all(|query| query.tab > 0));
        assert_eq!(
            queries
                .iter()
                .map(|query| query.ordinal)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert!(queries.iter().all(|query| query.pivot.is_some()));

        for mut message in [
            ServerMessage::Started { query: 0 },
            ServerMessage::Columns {
                query: 0,
                columns: vec!["x".to_string()],
                right_aligned: vec![true],
                types: Vec::new(),
                sql: "SELECT 0".to_string(),
                limit: LimitReport::NotApplicable,
                expected_rows: None,
                execution_us: 120,
                executed_at: 1_792_500_000_000,
            },
            rows(0, 1),
            done(),
            ServerMessage::Started { query: 1 },
        ] {
            recorder.observe(&mut message).await;
        }
        let snapshot = recorder.snapshot().await;
        assert_eq!(snapshot.queries.len(), 2);
        assert!(snapshot.queries[0].result.done && snapshot.queries[0].resumed_rows == 1);
        assert!(!snapshot.queries[1].result.done && snapshot.queries[1].started_us_ago.is_some());
        assert!(snapshot.queries[1].columns_us_ago.is_none());
        // The rows of the ended query are in its single chunk.
        let [received] = snapshot.rows.as_slice() else {
            panic!("rows of a single query expected")
        };
        assert_eq!((received.query, received.chunks), (0, 1));
        assert!(received.pending.is_empty());
        recorder.finish().await;
        assert!(recorder.snapshot().await.queries.is_empty());

        let editor_id = editor.id;
        let tabs = state
            .with_db(move |db, _| editors::results_of(db, user_id, editor_id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            saved_rows(&state, user_id, editor_id).await[0].1,
            [vec![Some("0".to_string())]]
        );
        assert!(tabs[0].result.done && tabs[0].result.error.is_none());
        let columns = tabs[0].result.columns.as_ref().unwrap();
        assert_eq!(columns.execution_us, 120);
        assert_eq!(columns.executed_at, 1_792_500_000_000);
        assert!(tabs[0].result.bytes > 0);
        assert_eq!(
            tabs[1].result.error_detail,
            Some(ErrorDetail::SessionClosed)
        );
        assert_eq!(
            tabs[1].result.error.as_deref(),
            Some("session closed before the end of the query")
        );
    }

    #[tokio::test]
    async fn records_a_further_result_of_a_statement_in_a_tab_of_its_own() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = editors::create(&db, user_id, &NewEditor::default()).unwrap();
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor.id));

        let mut batch = ServerMessage::Batch {
            cell: None,
            queries: vec![BatchQuery {
                query: 0,
                tab: 0,
                ordinal: 0,
                sql: "CALL p()".to_string(),
                start: 0,
                end: 8,
                pivot: None,
                chart: None,
                grid: None,
                refresh_refusal: None,
            }],
        };
        recorder.observe(&mut batch).await;
        for mut message in [
            ServerMessage::Started { query: 0 },
            columns(),
            rows(0, 1),
            done(),
        ] {
            recorder.observe(&mut message).await;
        }
        let mut next = ServerMessage::NextResult {
            statement: 0,
            query: 1,
            tab: 0,
            ordinal: 0,
        };
        recorder.observe(&mut next).await;
        let ServerMessage::NextResult { tab, ordinal, .. } = next else {
            unreachable!()
        };
        assert!(tab > 0);
        assert_eq!(ordinal, 2);
        let further = |message: ServerMessage| match message {
            ServerMessage::Columns { columns, .. } => ServerMessage::Columns {
                query: 1,
                columns,
                right_aligned: vec![true],
                types: Vec::new(),
                sql: "CALL p()".to_string(),
                limit: LimitReport::NotApplicable,
                expected_rows: None,
                execution_us: 0,
                executed_at: 0,
            },
            ServerMessage::Rows { rows, .. } => ServerMessage::Rows { query: 1, rows },
            _ => ServerMessage::Done {
                query: 1,
                row_count: 2,
                truncated: false,
                verb: StatementVerb::Other,
                outcome: StatementOutcome::default(),
                elapsed_ms: 1,
                namespace: Namespace::default(),
            },
        };
        for mut message in [
            ServerMessage::Started { query: 1 },
            further(columns()),
            further(rows(5, 7)),
            further(done()),
        ] {
            recorder.observe(&mut message).await;
        }

        let editor_id = editor.id;
        let tabs = state
            .with_db(move |db, _| editors::results_of(db, user_id, editor_id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            tabs.iter()
                .map(|tab| (tab.ordinal, tab.sql.as_str(), tab.result.done))
                .collect::<Vec<_>>(),
            [(1, "CALL p()", true), (2, "CALL p()", true)]
        );
        assert_eq!(tabs[1].id, tab);
        let saved = saved_rows(&state, user_id, editor_id).await;
        assert_eq!(
            saved[1].1,
            [vec![Some("5".to_string())], vec![Some("6".to_string())]]
        );
    }

    #[tokio::test]
    async fn writes_the_rows_in_chunks_as_they_arrive() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = create_editor(&db, user_id);
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor));
        recorder.observe(&mut single_query(0)).await;
        recorder.observe(&mut columns()).await;

        // A chunk is written at the end of the message that fills it.
        let total = 2 * CHUNK_ROWS + 700;
        for from in (0..total).step_by(500) {
            recorder
                .observe(&mut rows(from, total.min(from + 500)))
                .await;
        }
        let snapshot = recorder.snapshot().await;
        assert_eq!(snapshot.queries[0].resumed_rows, total);
        let received = &snapshot.rows[0];
        assert_eq!(received.chunks, 2);
        assert_eq!(received.pending.len(), 700);
        let first = recorder.chunk(received.at, 0).await.unwrap().unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<Vec<Cell>>>(&first)
                .unwrap()
                .len(),
            CHUNK_ROWS
        );

        // The end writes the last chunk; the page reads them in order.
        recorder.observe(&mut done()).await;
        let saved = saved_rows(&state, user_id, editor).await;
        let expected: Vec<Vec<Cell>> = (0..total).map(|row| vec![Some(row.to_string())]).collect();
        assert_eq!(saved[0].1, expected);
        assert!(recorder.snapshot().await.rows[0].pending.is_empty());
    }

    #[tokio::test]
    async fn a_chunk_that_fails_goes_with_the_next_one() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = create_editor(&db, user_id);
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor));
        recorder.observe(&mut single_query(0)).await;
        recorder.observe(&mut columns()).await;
        let rename = |from: &'static str, to: &'static str| {
            state.with_db(move |db, _| {
                db.execute_batch(&format!("ALTER TABLE {from} RENAME TO {to}"))
                    .map_err(DocumentsError::from)
            })
        };

        // Without its table, the first chunk is not written: its rows wait.
        rename("result_chunks", "hidden_chunks").await.unwrap();
        recorder.observe(&mut rows(0, CHUNK_ROWS)).await;
        let snapshot = recorder.snapshot().await;
        rename("hidden_chunks", "result_chunks").await.unwrap();
        assert_eq!(snapshot.queries[0].resumed_rows, CHUNK_ROWS);
        assert_eq!(snapshot.rows[0].chunks, 0);
        assert_eq!(snapshot.rows[0].pending.len(), CHUNK_ROWS);

        // They go with the next chunk, at the same position.
        recorder
            .observe(&mut rows(CHUNK_ROWS, CHUNK_ROWS + 3))
            .await;
        recorder.observe(&mut done()).await;
        let saved = saved_rows(&state, user_id, editor).await;
        let expected: Vec<Vec<Cell>> = (0..CHUNK_ROWS + 3)
            .map(|row| vec![Some(row.to_string())])
            .collect();
        assert_eq!(saved[0].1, expected);
        assert_eq!(recorder.snapshot().await.rows[0].chunks, 1);
    }

    /// Batch of a single query, refreshing tab `tab` (0 for a new tab).
    fn single_query(tab: i64) -> ServerMessage {
        ServerMessage::Batch {
            cell: None,
            queries: vec![BatchQuery {
                query: 0,
                tab,
                ordinal: 0,
                sql: "SELECT 1".to_string(),
                start: 0,
                end: 8,
                pivot: None,
                chart: None,
                grid: None,
                refresh_refusal: None,
            }],
        }
    }

    /// Tab id given by a batch message.
    fn tab_of(batch: &ServerMessage) -> i64 {
        let ServerMessage::Batch { queries, .. } = batch else {
            unreachable!()
        };
        queries[0].tab
    }

    #[tokio::test]
    async fn a_refresh_keeps_the_tabs_and_saves_only_a_complete_result() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = create_editor(&db, user_id);
        let other = create_editor(&db, user_id);
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor));
        let saved = |row: &str| -> [ServerMessage; 4] {
            [
                ServerMessage::Started { query: 0 },
                columns(),
                ServerMessage::Rows {
                    query: 0,
                    rows: vec![vec![Some(row.to_string())]],
                },
                done(),
            ]
        };

        let mut batch = single_query(0);
        recorder.observe(&mut batch).await;
        let tab = tab_of(&batch);
        for mut message in saved("first") {
            recorder.observe(&mut message).await;
        }

        // A failed refresh leaves the saved result as it was, and resends no rows.
        let mut refresh = single_query(tab);
        recorder.observe(&mut refresh).await;
        assert_eq!(tab_of(&refresh), tab);
        assert!(recorder.snapshot().await.queries[0].refresh);
        let [mut started, mut columns, mut rows, _] = saved("second");
        recorder.observe(&mut started).await;
        recorder.observe(&mut columns).await;
        recorder.observe(&mut rows).await;
        recorder
            .observe(&mut ServerMessage::Error {
                query: Some(0),
                message: "query interrupted by the user".to_string(),
                detail: ErrorDetail::QueryInterrupted,
            })
            .await;
        let snapshot = recorder.snapshot().await;
        assert_eq!(snapshot.queries[0].resumed_rows, 0);
        assert!(snapshot.rows.is_empty());
        let first = vec![vec![Some("first".to_string())]];
        assert_eq!(saved_rows(&state, user_id, editor).await, [(tab, first)]);

        // A complete refresh replaces it, in the same tab.
        recorder.observe(&mut single_query(tab)).await;
        for mut message in saved("second") {
            recorder.observe(&mut message).await;
        }
        let second = vec![vec![Some("second".to_string())]];
        assert_eq!(saved_rows(&state, user_id, editor).await, [(tab, second)]);

        // The tab of another editor is not refreshed.
        let foreign = state
            .with_db(move |db, _| editors::start_batch(db, other, &[(0, "SELECT 2".into())]))
            .await
            .unwrap()[0]
            .id;
        let mut refresh = single_query(foreign);
        recorder.observe(&mut refresh).await;
        assert_eq!(tab_of(&refresh), 0);
        assert!(recorder.snapshot().await.queries.is_empty());
    }

    #[tokio::test]
    async fn saves_the_current_namespace_and_forgets_one_that_no_longer_opens() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        db.execute(
            "INSERT INTO connections (id, user_id, name, engine) VALUES (7, ?1, 'local', 'mysql')",
            [user_id],
        )
        .unwrap();
        let new = NewEditor {
            connection_id: Some(7),
            ..NewEditor::default()
        };
        let editor = editors::create(&db, user_id, &new).unwrap().id;
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let recorder = Recorder::new(EditorTabs::new(state.clone(), editor));
        let saved = || state.with_db(move |db, _| editors::namespace_of(db, user_id, editor));

        let shop = Namespace::single("shop");
        let mut used = ServerMessage::Namespace {
            namespace: shop.clone(),
        };
        recorder.observe(&mut used).await;
        assert_eq!(saved().await.unwrap(), shop);

        // A query that leaves the session without a database.
        let mut ended = done();
        recorder.observe(&mut ended).await;
        assert_eq!(saved().await.unwrap(), Namespace::default());

        recorder.observe(&mut used).await;
        let mut refused = ServerMessage::Error {
            query: None,
            message: String::new(),
            detail: ErrorDetail::Connect {
                failure: ConnectFailure::UnknownDatabase {
                    database: "shop".to_string(),
                    address: "127.0.0.1:3306".to_string(),
                },
            },
        };
        recorder.observe(&mut refused).await;
        assert_eq!(saved().await.unwrap(), Namespace::default());
    }

    /// Creates an editor of the user, and returns its id.
    fn create_editor(db: &rusqlite::Connection, user_id: i64) -> i64 {
        editors::create(db, user_id, &NewEditor::default())
            .unwrap()
            .id
    }

    /// Destination in memory: what the recorder asks of it, in order.
    #[derive(Default, Clone)]
    struct Memory(Arc<std::sync::Mutex<Vec<String>>>);

    impl Memory {
        /// Notes a request.
        fn note(&self, request: String) {
            self.0.lock().unwrap().push(request);
        }
    }

    impl Destination for Memory {
        fn label(&self) -> String {
            "memory".to_string()
        }

        fn start_batch(
            &self,
            _: Option<CellText<'_>>,
            queries: Vec<(u32, String)>,
        ) -> BoxFuture<'_, Result<Vec<NewTab>, ApiError>> {
            let places = queries.iter().map(|(query, _)| NewTab {
                id: 10 + i64::from(*query),
                ordinal: query + 1,
                pivot: TabPivot::default(),
                chart: ResultChart::default(),
                grid: None,
            });
            ready(Ok(places.collect())).boxed()
        }

        fn add_result(&self, _: u32, _: String) -> BoxFuture<'_, Result<(i64, u32), ApiError>> {
            unreachable!("no further result here")
        }

        fn start_refresh(&self, _: i64) -> BoxFuture<'_, Result<Option<(i64, u32)>, ApiError>> {
            ready(Ok(Some((4, 1)))).boxed()
        }

        fn write_chunk(
            &self,
            at: ResultRun,
            position: u32,
            rows: Rows,
        ) -> BoxFuture<'_, Result<usize, Rows>> {
            let count = rows.len();
            self.note(format!(
                "write {}.{} {position}: {count}",
                at.tab_id, at.run
            ));
            ready(Ok(count)).boxed()
        }

        fn chunk(&self, _: ResultRun, _: u32) -> BoxFuture<'_, Result<Option<String>, ApiError>> {
            ready(Ok(None)).boxed()
        }

        fn save(&self, at: ResultRun, result: SavedResult) -> BoxFuture<'_, Result<(), ApiError>> {
            self.note(format!(
                "save {}.{}: {}",
                at.tab_id, at.run, result.row_count
            ));
            ready(Ok(())).boxed()
        }

        fn finish_refresh(
            &self,
            at: ResultRun,
            result: SavedResult,
        ) -> BoxFuture<'_, Result<(), ApiError>> {
            self.note(format!(
                "replace {}.{}: {}",
                at.tab_id, at.run, result.row_count
            ));
            ready(Ok(())).boxed()
        }

        fn discard_run(&self, at: ResultRun) -> BoxFuture<'_, Result<(), ApiError>> {
            self.note(format!("discard {}.{}", at.tab_id, at.run));
            ready(Ok(())).boxed()
        }

        fn save_namespace(&self, _: Namespace) -> BoxFuture<'_, Result<(), ApiError>> {
            ready(Ok(())).boxed()
        }

        fn forget_namespace(&self, _: String) -> BoxFuture<'_, Result<(), ApiError>> {
            ready(Ok(())).boxed()
        }
    }

    /// Batch of query 0 alone; `tab` over 0 refreshes that tab.
    fn batch(tab: i64) -> ServerMessage {
        ServerMessage::Batch {
            cell: None,
            queries: vec![BatchQuery {
                query: 0,
                tab,
                ordinal: 0,
                sql: "SELECT 1".to_string(),
                start: 0,
                end: 8,
                pivot: None,
                chart: None,
                grid: None,
                refresh_refusal: None,
            }],
        }
    }

    #[tokio::test]
    async fn an_execution_writes_to_any_destination() {
        let memory = Memory::default();
        let recorder = Recorder::new(memory.clone());
        let failure = ErrorDetail::SessionClosed;
        for mut message in [
            batch(0),
            columns(),
            rows(0, 3),
            done(),
            // Refreshed with success, then in vain.
            batch(10),
            columns(),
            rows(0, 2),
            done(),
            batch(10),
            columns(),
            rows(0, 5),
            ServerMessage::Error {
                query: Some(0),
                message: failure.to_string(),
                detail: failure,
            },
        ] {
            recorder.observe(&mut message).await;
        }
        assert_eq!(
            *memory.0.lock().unwrap(),
            [
                "write 10.0 0: 3",
                "save 10.0: 3",
                "write 10.4 0: 2",
                "replace 10.4: 2",
                "discard 10.4",
            ]
        );
    }
}
