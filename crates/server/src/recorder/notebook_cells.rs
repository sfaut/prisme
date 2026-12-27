//! Results of the cells of a notebook on one connection: each run of a cell
//! is a row of `notebook_runs`, and its rows go to the file of the notebook
//! (`docs/roadmaps/NOTEBOOK.md`, decision 12).
//!
//! A cell may hold several queries, of which one at most returns rows: they
//! make one run. The run ends with its batch, once every row is written: only
//! then does its result take the place of the former one.

use std::sync::{Arc, Mutex, PoisonError};

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use prisme_connectors::api::{Engine, Namespace};
use prisme_connectors::results::{ResultColumn, ResultFileError, ResultWriter};

use super::destination::{CellText, Destination, ResultRun, Rows};
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::default_namespace::DefaultNamespace;
use crate::editors::{NewTab, SavedColumns, SavedResult};
use crate::error_detail::ErrorDetail;
use crate::notebooks::files::{self, FileError};
use crate::notebooks::runs::{self, EndedRun, KeptResult, RunOutcome, RunReport, StartedRun};
use crate::result_chart::ResultChart;
use crate::tab_pivot::TabPivot;

/// Results of the cells of a notebook that run on a connection.
pub(crate) struct NotebookCells {
    /// State of the application, for the internal database and the files.
    state: AppState,
    /// Notebook of the cells.
    notebook_id: i64,
    /// Connection of the session, `None` for the results of the notebook.
    connection_id: Option<i64>,
    /// Engine of the connection.
    engine: Engine,
    /// Current namespace of the session.
    namespace: Mutex<Namespace>,
    /// Run going on: the session runs one cell at a time.
    current: Mutex<Option<CurrentRun>>,
}

/// Run going on.
struct CurrentRun {
    /// Its number.
    id: i64,
    /// Name of its cell when it started, that of its table.
    cell: String,
    /// Its table, once its columns are known.
    writer: Option<Arc<Mutex<ResultWriter>>>,
    /// Its columns, once known.
    columns: Vec<ResultColumn>,
    /// First row of each chunk written, then the number of rows written.
    chunks: Vec<u64>,
    /// Why its rows could not be kept.
    failure: Option<ErrorDetail>,
    /// How it ends, filled as its queries end.
    ended: EndedRun,
}

impl CurrentRun {
    /// Run `id` of the cell named `cell`, which starts.
    fn new(id: i64, cell: String) -> Self {
        Self {
            id,
            cell,
            writer: None,
            columns: Vec::new(),
            chunks: vec![0],
            failure: None,
            ended: EndedRun {
                outcome: RunOutcome::Success,
                error: None,
                report: None,
                namespace: DefaultNamespace::default(),
                row_count: 0,
                received_bytes: 0,
                execution_us: 0,
                transfer_us: 0,
            },
        }
    }

    /// Takes note of the end of one of its queries: the first failure is that
    /// of the run.
    fn add(&mut self, result: &SavedResult) {
        let ended = &mut self.ended;
        ended.received_bytes += result.bytes;
        ended.transfer_us += result.transfer_us;
        if let Some(columns) = &result.columns {
            ended.execution_us += columns.execution_us;
            if !columns.columns.is_empty() {
                ended.row_count = result.row_count as u64;
            }
        }
        match &result.error_detail {
            None => {
                ended.report = Some(RunReport {
                    verb: result.verb,
                    outcome: result.outcome.clone(),
                });
            }
            Some(detail) if ended.error.is_none() => {
                ended.outcome = match detail {
                    ErrorDetail::QueryInterrupted => RunOutcome::Stopped,
                    _ => RunOutcome::Error,
                };
                ended.error = Some(detail.clone());
            }
            Some(_) => {}
        }
    }

    /// Its end, with `namespace`: a run whose rows are not all written has
    /// failed, whatever its queries did.
    fn end(mut self, namespace: DefaultNamespace) -> (i64, EndedRun) {
        let written = self.chunks.last().copied().unwrap_or_default();
        let lost = !self.columns.is_empty() && written != self.ended.row_count;
        let failure = self.failure.take().or_else(|| {
            lost.then(|| ErrorDetail::NotebookFileUnusable {
                cause: format!("{written} rows written of {}", self.ended.row_count),
            })
        });
        if let Some(detail) = failure.filter(|_| self.ended.outcome != RunOutcome::Error) {
            self.ended.outcome = RunOutcome::Error;
            self.ended.error = Some(detail);
        }
        self.ended.namespace = namespace;
        (self.id, self.ended)
    }
}

impl NotebookCells {
    /// Results of the cells of the notebook `notebook_id` that run on
    /// `connection_id`, of engine `engine`.
    pub(crate) fn new(
        state: AppState,
        notebook_id: i64,
        connection_id: Option<i64>,
        engine: Engine,
    ) -> Self {
        Self {
            state,
            notebook_id,
            connection_id,
            engine,
            namespace: Mutex::default(),
            current: Mutex::default(),
        }
    }

    /// Runs `task` on the run going on, if there is one.
    fn with_current<T>(&self, task: impl FnOnce(&mut CurrentRun) -> T) -> Option<T> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .map(task)
    }

    /// Starts the table of the run `run_id` of the cell named `cell`.
    async fn table(
        &self,
        run_id: i64,
        cell: String,
        columns: Vec<ResultColumn>,
    ) -> Result<ResultWriter, ErrorDetail> {
        let unusable = |error: ApiError| match error {
            ApiError::Conflict(detail) => detail,
            _ => ErrorDetail::Internal,
        };
        let file = files::open(&self.state, self.notebook_id, true)
            .await
            .map_err(unusable)?
            .ok_or(ErrorDetail::Internal)?;
        let engine = self.engine;
        let writer = files::blocking(move || {
            file.write(&cell, run_id, engine, &columns)
                .map_err(|error| ResultFileError::from(error).into())
        });
        writer
            .await
            .map_err(|error: FileError| ErrorDetail::of_notebook_file(&error))
    }
}

impl Destination for NotebookCells {
    fn label(&self) -> String {
        format!("notebook {}", self.notebook_id)
    }

    /// One run for the cell, whatever the number of its queries.
    fn start_batch(
        &self,
        cell: Option<CellText<'_>>,
        queries: Vec<(u32, String)>,
    ) -> BoxFuture<'_, Result<Vec<NewTab>, ApiError>> {
        let run = cell.map(|cell| StartedRun {
            cell_id: cell.id,
            text: cell.text.to_string(),
            connection_id: self.connection_id,
            engine: self.engine,
        });
        async move {
            let run = run.ok_or(ApiError::NotFound)?;
            let notebook_id = self.notebook_id;
            let (id, cell) = self
                .state
                .with_db(move |db, _| runs::start(db, notebook_id, &run))
                .await?
                .ok_or(ApiError::NotFound)?;
            // The table a stopped run left goes with its run.
            files::agree(&self.state, notebook_id).await;
            *self.current.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(CurrentRun::new(id, cell));
            Ok(queries
                .iter()
                .map(|(query, _)| NewTab {
                    id,
                    ordinal: query + 1,
                    pivot: TabPivot::default(),
                    chart: ResultChart::default(),
                    grid: None,
                })
                .collect())
        }
        .boxed()
    }

    /// A statement that gives several results, which its text did not tell:
    /// the run fails, as a cell has one.
    fn add_result(&self, _query: u32, _sql: String) -> BoxFuture<'_, Result<(i64, u32), ApiError>> {
        self.with_current(|run| run.failure = Some(ErrorDetail::SecondResult));
        async { Err(ApiError::BadRequest(ErrorDetail::SecondResult)) }.boxed()
    }

    /// A cell runs again as a new run.
    fn start_refresh(&self, _tab_id: i64) -> BoxFuture<'_, Result<Option<(i64, u32)>, ApiError>> {
        async { Ok(None) }.boxed()
    }

    fn start_result(
        &self,
        at: ResultRun,
        columns: SavedColumns,
    ) -> BoxFuture<'_, Result<(), ApiError>> {
        async move {
            let columns: Vec<ResultColumn> = columns
                .columns
                .into_iter()
                .zip(columns.types)
                .map(|(name, type_info)| ResultColumn { name, type_info })
                .collect();
            let Some(cell) = self.with_current(|run| {
                run.columns.clone_from(&columns);
                run.cell.clone()
            }) else {
                return Ok(());
            };
            let kept = columns.clone();
            self.state
                .with_db(move |db, _| runs::save_columns(db, at.tab_id, &kept))
                .await?;
            match self.table(at.tab_id, cell, columns).await {
                Ok(writer) => {
                    self.with_current(|run| run.writer = Some(Arc::new(Mutex::new(writer))));
                    Ok(())
                }
                Err(detail) => {
                    self.with_current(|run| run.failure = Some(detail.clone()));
                    Err(ApiError::Conflict(detail))
                }
            }
        }
        .boxed()
    }

    fn write_chunk(
        &self,
        _at: ResultRun,
        _position: u32,
        rows: Rows,
    ) -> BoxFuture<'_, Result<usize, Rows>> {
        let writer = self.with_current(|run| run.writer.clone()).flatten();
        async move {
            let Some(writer) = writer else {
                return Err(rows);
            };
            let count = rows.len();
            // The rows come back whatever happens: the recorder tries a chunk
            // that failed again.
            let task = tokio::task::spawn_blocking(move || {
                let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
                (writer.write(&rows), rows)
            });
            let Ok((written, rows)) = task.await else {
                return Err(Vec::new());
            };
            match written {
                Ok(()) => {
                    self.with_current(|run| {
                        let next = run.chunks.last().copied().unwrap_or_default() + count as u64;
                        run.chunks.push(next);
                        run.failure = None;
                    });
                    Ok(count)
                }
                Err(error) => {
                    let error = FileError::from(ResultFileError::from(error));
                    tracing::error!("rows of {} not written: {error}", self.label());
                    self.with_current(|run| {
                        run.failure = Some(ErrorDetail::of_notebook_file(&error));
                    });
                    Err(rows)
                }
            }
        }
        .boxed()
    }

    fn chunk(
        &self,
        at: ResultRun,
        position: u32,
    ) -> BoxFuture<'_, Result<Option<String>, ApiError>> {
        let position = position as usize;
        let known = self.with_current(|run| {
            let bounds = (*run.chunks.get(position)?, *run.chunks.get(position + 1)?);
            Some((bounds, run.columns.clone()))
        });
        let engine = self.engine;
        async move {
            let Some(((first, end), columns)) = known.flatten() else {
                return Ok(None);
            };
            let Some(file) = files::open(&self.state, self.notebook_id, false).await? else {
                return Ok(None);
            };
            let result = KeptResult { engine, columns };
            let read =
                files::blocking(move || runs::rows(&file, at.tab_id, &result, first, end - first));
            let rows = read.await?;
            Ok(serde_json::to_string(&rows).ok())
        }
        .boxed()
    }

    /// Takes note of the end of a query: the run is written once, with its
    /// batch.
    fn save(&self, _at: ResultRun, result: SavedResult) -> BoxFuture<'_, Result<(), ApiError>> {
        self.with_current(|run| run.add(&result));
        async { Ok(()) }.boxed()
    }

    fn finish_refresh(
        &self,
        at: ResultRun,
        result: SavedResult,
    ) -> BoxFuture<'_, Result<(), ApiError>> {
        self.save(at, result)
    }

    fn discard_run(&self, _at: ResultRun) -> BoxFuture<'_, Result<(), ApiError>> {
        async { Ok(()) }.boxed()
    }

    fn end_batch(&self) -> BoxFuture<'_, ()> {
        async move {
            let ended = {
                let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
                let namespace = self
                    .namespace
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                current
                    .take()
                    .map(|run| run.end(DefaultNamespace::of(&namespace, self.engine)))
            };
            let Some((id, ended)) = ended else {
                return;
            };
            let saved = self
                .state
                .with_db(move |db, _| runs::end(db, id, &ended))
                .await;
            if saved.is_err() {
                tracing::error!("end of run {id} not saved, {}", self.label());
            }
            files::agree(&self.state, self.notebook_id).await;
        }
        .boxed()
    }

    /// Kept for the run: the next session opens on the namespace of the
    /// connection, and each cell has its own.
    fn save_namespace(&self, namespace: Namespace) -> BoxFuture<'_, Result<(), ApiError>> {
        *self
            .namespace
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = namespace;
        async { Ok(()) }.boxed()
    }

    fn forget_namespace(&self, _database: String) -> BoxFuture<'_, Result<(), ApiError>> {
        async { Ok(()) }.boxed()
    }
}
