//! Messages of the query session, as JSON text: what the client sends, and
//! what the session answers. The types are exported to the interface by `ts-rs`.

use prisme_connectors::api::{
    AttachedDatabase, ExecutionProgress, Namespace, SourceInfo, TransactionState,
};
use prisme_connectors::columns::{Cell, ColumnTypeInfo};
use prisme_connectors::location::Location;
use prisme_connectors::outcome::StatementOutcome;
use prisme_dialects::refresh::RefreshRefusal;
use prisme_dialects::verb::StatementVerb;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error_detail::ErrorDetail;
use crate::grid_display::GridDisplay;
use crate::recorder::ResumedQuery;
use crate::result_chart::ResultChart;
use crate::tab_pivot::TabPivot;

/// Message sent by the client.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ClientMessage {
    /// Run queries.
    Run(QueryRequest),
    /// Stop all the running queries.
    Cancel,
    /// Stop a single query of the running batch, designated by its number.
    CancelQuery { query: u32 },
    /// Change the session's current namespace, like `USE`, without a result
    /// to show.
    Use { namespace: Namespace },
    /// Copy the database of alias `alias` (a database in memory) into a new
    /// file at `location`, as typed: an absolute path, of a file that does
    /// not exist.
    Backup { alias: String, location: String },
    /// Attach the database at `location`, as typed (an absolute path, a URL
    /// or `:memory:`), to the session, under the alias `alias`; with `save`,
    /// also add it to the databases of the connection.
    Attach {
        alias: String,
        location: String,
        #[serde(default)]
        #[ts(optional, as = "Option<bool>")]
        save: bool,
    },
    /// Detach the database of alias `alias` from the session.
    Detach { alias: String },
}

/// Request passed to the session by the reading of the client's messages.
pub(crate) enum SessionRequest {
    /// Run queries, numbered by the relay when it received them (see
    /// `Cancellation::receive_batch`).
    Run {
        /// Number of the batch.
        batch: u64,
        /// Queries to run.
        request: QueryRequest,
    },
    /// Change the current namespace.
    Use(Namespace),
    /// Copy a database into a new file.
    Backup {
        /// Alias of the database.
        alias: String,
        /// Location of the file, as typed.
        location: String,
    },
    /// Attach a database.
    Attach {
        /// Alias of the database.
        alias: String,
        /// Location of the database, as typed.
        location: String,
        /// Also add it to the databases of the connection?
        save: bool,
    },
    /// Detach the database of an alias.
    Detach(String),
}

/// Run request sent by the client.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct QueryRequest {
    /// Whole text of the editor, one or more queries.
    pub(super) sql: String,
    /// Position of the cursor in UTF-16 units: only the query under the
    /// cursor runs. Absent: the queries of `selection`, or all of them, in
    /// parallel.
    #[ts(optional)]
    pub(crate) cursor: Option<usize>,
    /// Passages selected in the text, without a cursor: the queries they
    /// touch run, in parallel. Absent or empty: all the queries.
    #[ts(optional)]
    pub(crate) selection: Option<Vec<SelectionRange>>,
    /// With `selection`, runs only the selected text: of each query the
    /// passages touch, the part inside them ("Exécuter précisément").
    /// Without a selection, nothing runs.
    #[ts(optional)]
    pub(crate) exact: Option<bool>,
    /// Row limit for these queries only, among the allowed choices.
    #[ts(optional)]
    pub(crate) row_limit: Option<u32>,
    /// Saved result tab to refresh: `sql` is then its query, run alone on the
    /// session's connection (`cursor` and `selection` are ignored). The tab
    /// stays, and only a complete result replaces its saved one.
    #[ts(optional)]
    pub(crate) tab: Option<i64>,
    /// Cell of a notebook to run, whose text is `sql`: all its queries, one
    /// after the other on the session's connection, on the database and the
    /// schema of the cell, without a limit added (`cursor`, `selection` and
    /// `row_limit` are ignored).
    #[ts(optional)]
    pub(crate) cell: Option<i64>,
}

/// Cell of a notebook that runs.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub(crate) struct RunningCell {
    /// Its id.
    pub(crate) id: i64,
    /// Its text as it runs: for the recorder, the page having sent it.
    #[serde(skip)]
    pub(crate) text: String,
}

/// Passage of the editor's text selected by the user.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct SelectionRange {
    /// Start of the passage, in UTF-16 units.
    pub(super) start: usize,
    /// End of the passage, in UTF-16 units, excluded.
    pub(super) end: usize,
}

/// Query of a batch, as announced to the client.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct BatchQuery {
    /// Number of the query in the batch, repeated by its messages.
    pub(crate) query: u32,
    /// Saved result tab of the query (session of an editor), 0 if the session
    /// does not save its results.
    pub(crate) tab: i64,
    /// Number of its new tab in its default label ("Résultat No 3"), from 1
    /// (`editors::start_batch`); 0 for a refresh, which keeps its tab, or if
    /// the session does not save its results.
    pub(crate) ordinal: u32,
    /// Text of the query, without a separator.
    pub(crate) sql: String,
    /// Start of the query in the editor's text, in UTF-16 units.
    pub(crate) start: usize,
    /// End of the query in the editor's text, in UTF-16 units.
    pub(crate) end: usize,
    /// Configuration of the Pivoteur its new tab takes from the tab it replaces
    /// (session of an editor); absent for a refresh, which keeps its tab, or
    /// if the session does not save its results.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) pivot: Option<TabPivot>,
    /// Display of the grid its new tab takes from the tab it replaces, when
    /// that tab saved one; absent otherwise, as `pivot`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) grid: Option<GridDisplay>,
    /// Chart its new tab takes from the tab it replaces; absent as `pivot`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) chart: Option<ResultChart>,
    /// Why its tab cannot run the query again (refresh), absent when it can.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) refresh_refusal: Option<RefreshRefusal>,
}

/// Handling of the limit, as announced to the client.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LimitReport {
    /// Prisme added `LIMIT N + 1`.
    Added,
    /// The limit written by the user applies.
    UserLimit,
    /// Query without rows to limit.
    NotApplicable,
    /// Query not parsed: reading stops by itself after N rows.
    Unparsed,
    /// Query that takes no `LIMIT` (`VALUES` of SQLite): reading stops by
    /// itself after N rows.
    Capped,
}

/// Message sent to the client.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ServerMessage {
    /// The connection to the target server is open.
    Ready {
        /// Identity of the server, boxed as it is much larger than the other
        /// messages.
        server: Box<SourceInfo>,
        /// Current namespace of the session, empty if none.
        namespace: Namespace,
        /// State of the transaction of the session's connection: none when
        /// it opens; open or failed for a WebSocket that reattaches during
        /// one.
        transaction: TransactionState,
    },
    /// Queries about to run.
    Batch {
        queries: Vec<BatchQuery>,
        /// Cell of a notebook they are those of, absent in an editor.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        cell: Option<RunningCell>,
    },
    /// A further result of the statement of the query `statement`, beyond
    /// its first (`CALL` of a procedure, compound statement of MariaDB): it
    /// becomes the query `query` of the batch, numbered after the others,
    /// with the text and the place in the editor of the statement, and its
    /// own tab (`tab`, `ordinal`, as in `batch`). Its `started` and
    /// `columns` follow; the statement ends with its last result.
    NextResult {
        statement: u32,
        query: u32,
        /// Saved result tab of the result, 0 if the session does not save
        /// its results (`BatchQuery::tab`).
        tab: i64,
        /// Number of its tab in its default label, after those open, 0 if
        /// the session does not save its results (`BatchQuery::ordinal`).
        ordinal: u32,
    },
    /// A query of the batch starts. In parallel, the queries beyond
    /// `MAX_PARALLEL` wait for their turn before this message.
    Started { query: u32 },
    /// Start of a result: columns, text actually run, handling of the limit.
    Columns {
        query: u32,
        columns: Vec<String>,
        /// For each column, are its values right-aligned (numbers, dates and
        /// times)?
        right_aligned: Vec<bool>,
        /// Type of each column, announced by the server with the result.
        types: Vec<ColumnTypeInfo>,
        sql: String,
        limit: LimitReport,
        /// Maximum number of rows: Prisme's limit, or the one written by the
        /// user when it is a number; `null` if unknown. Used by the interface's
        /// progress bar.
        expected_rows: Option<u64>,
        /// Execution time of the query by the target server, in microseconds:
        /// from sending it to receiving its columns.
        execution_us: u64,
        /// End of the execution (columns received), in milliseconds since the
        /// Unix epoch: the instant the result reflects.
        executed_at: u64,
    },
    /// Batch of rows.
    Rows { query: u32, rows: Vec<Vec<Cell>> },
    /// How far a running query has gone, as its engine tells it, at most
    /// every `PROGRESS_INTERVAL` and only when it changes; from its start
    /// to the end of its rows. A message that arrives after the end of the
    /// query is late, and tells nothing more.
    Progress {
        query: u32,
        progress: ExecutionProgress,
    },
    /// End of a result.
    Done {
        query: u32,
        row_count: usize,
        truncated: bool,
        /// What the statement does to the data, from its AST.
        verb: StatementVerb,
        /// What the statement did, as its engine reports it.
        outcome: StatementOutcome,
        elapsed_ms: u128,
        /// Current namespace of the session after the query (it changes
        /// with `USE`), empty if none.
        namespace: Namespace,
    },
    /// Failure of a query, or of the session if `query` is absent: the
    /// English message of the logs, and the detail for the interface.
    Error {
        query: Option<u32>,
        message: String,
        detail: ErrorDetail,
    },
    /// All the queries of the batch have ended.
    BatchDone,
    /// Current namespace of the session, after a successful `use` request,
    /// empty if none.
    Namespace { namespace: Namespace },
    /// The database of alias `alias` was copied into the file at
    /// `location`, after a `backup` request; a failure comes as a session
    /// `error`.
    BackedUp { alias: String, location: Location },
    /// The transaction of the session's connection opened, failed (a
    /// statement of it failed) or ended, at the end of a request, before
    /// `batch_done`.
    Transaction { state: TransactionState },
    /// The databases attached to the session's connection, right after
    /// `ready` for an engine that attaches databases, then once they
    /// changed, after a batch that attached or detached one, before
    /// `batch_done`, or after an `attach` or `detach` request: the main one
    /// first, in the order of their attachment.
    Databases { databases: Vec<AttachedDatabase> },
    /// Last batch of the session, sent to a WebSocket that reattaches to it.
    Resume {
        /// Is the batch still running?
        running: bool,
        /// Cell of a notebook the batch runs, absent in an editor.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        cell: Option<i64>,
        /// Queries of the batch, by number, where they stand, without their
        /// rows: `resumed_rows` messages bring them right after.
        queries: Vec<ResumedQuery>,
    },
    /// Rows a query of the resumed batch had received, in their order, sent
    /// after `resume`; the next `rows` messages of a running query continue
    /// them.
    ResumedRows { query: u32, rows: Vec<Vec<Cell>> },
}

/// Text of the `resumed_rows` message of the query `query`, whose rows are
/// already the JSON text of an array of rows, as a chunk saved in the internal
/// database: the text `ServerMessage::ResumedRows` would serialize to, without
/// decoding the rows.
pub(crate) fn resumed_rows_text(query: u32, rows: &str) -> String {
    format!(r#"{{"type":"resumed_rows","query":{query},"rows":{rows}}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_resumed_rows_already_in_json_as_their_message() {
        let rows = vec![
            vec![Some("1".to_string()), None],
            vec![Some("é \"x\"".to_string()), None],
        ];
        let message = ServerMessage::ResumedRows {
            query: 3,
            rows: rows.clone(),
        };
        assert_eq!(
            resumed_rows_text(3, &serde_json::to_string(&rows).unwrap()),
            serde_json::to_string(&message).unwrap()
        );
    }
}
