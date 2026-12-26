//! Results of an editor: its result tabs, in the internal database. The rows
//! go to `result_chunks` as JSON, the state of the result to `result_tabs`.

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use prisme_connectors::api::Namespace;

use super::destination::{CellText, Destination, ResultRun, Rows};
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::editors::{self, NewTab, SavedResult};

/// Result tabs of an editor.
pub(crate) struct EditorTabs {
    /// State of the application, for the internal database.
    state: AppState,
    /// Editor whose results are recorded.
    editor_id: i64,
}

impl EditorTabs {
    /// Tabs of editor `editor_id`.
    pub(crate) fn new(state: AppState, editor_id: i64) -> Self {
        Self { state, editor_id }
    }
}

impl Destination for EditorTabs {
    fn label(&self) -> String {
        format!("editor {}", self.editor_id)
    }

    /// The editor's unpinned tabs disappear, and each query gets a new tab.
    fn start_batch(
        &self,
        _cell: Option<CellText<'_>>,
        queries: Vec<(u32, String)>,
    ) -> BoxFuture<'_, Result<Vec<NewTab>, ApiError>> {
        let editor_id = self.editor_id;
        self.state
            .with_db(move |db, _| editors::start_batch(db, editor_id, &queries))
            .boxed()
    }

    /// A tab of its own, after the tabs open.
    fn add_result(&self, query: u32, sql: String) -> BoxFuture<'_, Result<(i64, u32), ApiError>> {
        let editor_id = self.editor_id;
        self.state
            .with_db(move |db, _| editors::add_tab(db, editor_id, query, &sql))
            .boxed()
    }

    fn start_refresh(&self, tab_id: i64) -> BoxFuture<'_, Result<Option<(i64, u32)>, ApiError>> {
        let editor_id = self.editor_id;
        self.state
            .with_db(move |db, _| editors::start_refresh(db, editor_id, tab_id))
            .boxed()
    }

    fn write_chunk(
        &self,
        at: ResultRun,
        position: u32,
        rows: Rows,
    ) -> BoxFuture<'_, Result<usize, Rows>> {
        async move {
            let ResultRun { tab_id, run } = at;
            let text = match serde_json::to_string(&rows) {
                Ok(text) => text,
                Err(error) => {
                    tracing::error!("rows not serialised, tab {tab_id}: {error}");
                    return Err(rows);
                }
            };
            let written = self
                .state
                .with_db(move |db, _| editors::save_chunk(db, tab_id, run, position, &text))
                .await;
            match written {
                Ok(()) => Ok(rows.len()),
                Err(_) => Err(rows),
            }
        }
        .boxed()
    }

    fn chunk(
        &self,
        at: ResultRun,
        position: u32,
    ) -> BoxFuture<'_, Result<Option<String>, ApiError>> {
        self.state
            .with_db(move |db, _| editors::chunk(db, at.tab_id, at.run, position))
            .boxed()
    }

    fn save(&self, at: ResultRun, result: SavedResult) -> BoxFuture<'_, Result<(), ApiError>> {
        self.state
            .with_db(move |db, _| editors::save_result(db, at.tab_id, &result))
            .boxed()
    }

    fn finish_refresh(
        &self,
        at: ResultRun,
        result: SavedResult,
    ) -> BoxFuture<'_, Result<(), ApiError>> {
        self.state
            .with_db(move |db, _| editors::finish_refresh(db, at.tab_id, at.run, &result))
            .boxed()
    }

    fn discard_run(&self, at: ResultRun) -> BoxFuture<'_, Result<(), ApiError>> {
        self.state
            .with_db(move |db, _| editors::discard_run(db, at.tab_id, at.run))
            .boxed()
    }

    fn save_namespace(&self, namespace: Namespace) -> BoxFuture<'_, Result<(), ApiError>> {
        let editor_id = self.editor_id;
        self.state
            .with_db(move |db, _| editors::save_namespace(db, editor_id, &namespace))
            .boxed()
    }

    fn forget_namespace(&self, database: String) -> BoxFuture<'_, Result<(), ApiError>> {
        let editor_id = self.editor_id;
        self.state
            .with_db(move |db, _| editors::forget_namespace(db, editor_id, &database))
            .boxed()
    }
}
