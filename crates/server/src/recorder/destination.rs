//! Where a recorder writes the results of a query session: the document that
//! ran the queries. The recorder (`recorder.rs`) follows the execution, cuts
//! the rows into chunks and keeps the state of the last batch; the
//! destination only stores. An editor keeps its results in the tabs of the
//! internal database (`editor_tabs.rs`).

use futures_util::future::BoxFuture;
use prisme_connectors::api::Namespace;
use prisme_connectors::columns::Cell;

use crate::api_error::ApiError;
use crate::editors::{NewTab, SavedResult};

/// Rows of a result, in the order received.
pub(crate) type Rows = Vec<Vec<Cell>>;

/// Run of a result: the place where the rows of a query go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResultRun {
    /// Result of the query, whose id the client receives: a tab of an editor.
    pub(crate) tab_id: i64,
    /// Number of the run: 0 for a new result, the one after the saved run
    /// for a refresh.
    pub(crate) run: i64,
}

/// Storage of the results of a document.
pub(crate) trait Destination: Send + Sync {
    /// Name of the document in the logs: "editor 3".
    fn label(&self) -> String;

    /// Start of a batch: a place for the result of each query (its number
    /// and its text), in the same order.
    fn start_batch(
        &self,
        queries: Vec<(u32, String)>,
    ) -> BoxFuture<'_, Result<Vec<NewTab>, ApiError>>;

    /// Place for a further result of a statement, that of query `query`, of
    /// text `sql`: its id and its number.
    fn add_result(&self, query: u32, sql: String) -> BoxFuture<'_, Result<(i64, u32), ApiError>>;

    /// Start of the refresh of the result `tab_id`: the number of its next
    /// run, and its own. `None` if the document no longer has it.
    fn start_refresh(&self, tab_id: i64) -> BoxFuture<'_, Result<Option<(i64, u32)>, ApiError>>;

    /// Writes `rows` as chunk `position` of `at`, and returns their number,
    /// or the rows themselves if the write failed: the recorder tries them
    /// again with the next chunk.
    fn write_chunk(
        &self,
        at: ResultRun,
        position: u32,
        rows: Rows,
    ) -> BoxFuture<'_, Result<usize, Rows>>;

    /// Chunk `position` of `at`, as the JSON text of its rows. `None` if it
    /// does not exist.
    fn chunk(
        &self,
        at: ResultRun,
        position: u32,
    ) -> BoxFuture<'_, Result<Option<String>, ApiError>>;

    /// Writes the state of the result of an ended query, whose rows are all
    /// written.
    fn save(&self, at: ResultRun, result: SavedResult) -> BoxFuture<'_, Result<(), ApiError>>;

    /// Writes the state of the result of a refresh that succeeded: its run
    /// replaces the saved one.
    fn finish_refresh(
        &self,
        at: ResultRun,
        result: SavedResult,
    ) -> BoxFuture<'_, Result<(), ApiError>>;

    /// Deletes the rows of the run of a refresh that failed: the saved
    /// result stays.
    fn discard_run(&self, at: ResultRun) -> BoxFuture<'_, Result<(), ApiError>>;

    /// Keeps the current namespace of the session, on which the next one
    /// opens.
    fn save_namespace(&self, namespace: Namespace) -> BoxFuture<'_, Result<(), ApiError>>;

    /// Forgets the namespace kept, if it is in the database `database`,
    /// which no longer opens.
    fn forget_namespace(&self, database: String) -> BoxFuture<'_, Result<(), ApiError>>;
}
