//! Runs of the cells of the notebooks (`docs/roadmaps/NOTEBOOK.md`, decisions
//! 2 and 12), in the tables `notebook_runs` and `notebook_run_columns`. Their
//! rows are in the file of the notebook (`notebooks/files.rs`).
//!
//! Routes:
//!
//! | Method and path                                       | Role                                     |
//! |-------------------------------------------------------|------------------------------------------|
//! | `GET /api/notebooks/{id}/runs`                        | Runs kept of every cell, without rows.   |
//! | `GET /api/notebooks/{id}/runs/{run_id}/rows/{page}`   | A page of 10,000 rows of a result.       |
//! | `DELETE /api/notebooks/{id}/cells/{cell_id}/result`   | Deletes the runs and the result (204).   |

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use prisme_connectors::api::{Engine, Namespace};
use prisme_connectors::columns::{Cell, ColumnOrigin, ColumnTypeInfo, TypeFamily};
use prisme_connectors::outcome::StatementOutcome;
use prisme_connectors::results::{ResultColumn, ResultFile, ResultFileError, ResultTable};
use prisme_dialects::verb::StatementVerb;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::files::{self, FileError};
use super::links;
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::default_namespace::DefaultNamespace;
use crate::documents::{DocumentsError, NOW, no_content_or_not_found};
use crate::error_detail::ErrorDetail;

/// Rows of a page of a result, the unit in which the page reads it: as a
/// chunk of the result of an editor (`recorder.rs`).
const PAGE_ROWS: u64 = 10_000;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RunOutcome {
    /// It has not ended.
    Running,
    /// Every statement succeeded: its result is that of the cell.
    Success,
    /// A statement failed: the cell keeps the result of its last success.
    Error,
    /// The user stopped it: the rows received stay, marked as incomplete.
    Stopped,
}

impl RunOutcome {
    /// Key of the outcome in the internal database.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Success => "success",
            Self::Error => "error",
            Self::Stopped => "stopped",
        }
    }
}

impl FromSql for RunOutcome {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let key = value.as_str()?;
        [Self::Running, Self::Success, Self::Error, Self::Stopped]
            .into_iter()
            .find(|outcome| outcome.key() == key)
            .ok_or(FromSqlError::InvalidType)
    }
}

/// What the last statement of a run did, for the page to tell it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct RunReport {
    /// What the statement does to the data, from its AST.
    pub verb: StatementVerb,
    /// What it did, as its engine reports it.
    pub outcome: StatementOutcome,
}

/// Column of the result of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct RunColumn {
    /// Its name, as the server gave it.
    pub name: String,
    /// Its type, on the server.
    pub type_info: ColumnTypeInfo,
    /// Are its values right-aligned?
    pub right_aligned: bool,
}

/// Run of a cell, as the interface receives it.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub(crate) struct CellRun {
    /// Its number.
    pub id: i64,
    /// Cell that ran.
    pub cell_id: i64,
    /// Text that ran.
    pub text: String,
    /// Connection it ran on; `null` for the results of the notebook, and once
    /// the connection is deleted.
    pub connection_id: Option<i64>,
    /// Did it run on the results of the notebook?
    pub on_notebook: bool,
    /// Database and schema of the session when it ran.
    pub namespace: Namespace,
    /// Database and schema that the cell chose, none for those of the
    /// connection.
    pub chosen: Namespace,
    /// Date of its start, in ISO 8601.
    pub started_at: String,
    /// Date of its end, empty while it runs.
    pub ended_at: String,
    /// How it ended.
    pub outcome: RunOutcome,
    /// What went wrong, `null` without an error.
    pub error: Option<ErrorDetail>,
    /// What its last statement did, `null` before its end.
    pub report: Option<RunReport>,
    /// Results it read, for a run on the notebook.
    pub reads: Vec<RunRead>,
    /// Columns of its result, empty when it returned no rows.
    pub columns: Vec<RunColumn>,
    /// Rows received.
    pub row_count: u64,
    /// Volume received, in bytes.
    pub received_bytes: u64,
    /// Time of the server until the columns, in microseconds.
    pub execution_us: u64,
    /// Time of the transfer of the rows, in microseconds.
    pub transfer_us: u64,
}

/// Result that a run read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct RunRead {
    /// Cell read.
    pub cell_id: i64,
    /// Run whose result was read.
    pub run_id: i64,
}

/// Run to record as it starts.
#[derive(Debug, Clone)]
pub(crate) struct StartedRun {
    /// Cell that runs.
    pub cell_id: i64,
    /// Its text.
    pub text: String,
    /// Connection it runs on, `None` for the results of the notebook.
    pub connection_id: Option<i64>,
    /// Engine that writes the values.
    pub engine: Engine,
}

/// End of a run.
#[derive(Debug, Clone)]
pub(crate) struct EndedRun {
    /// How it ended.
    pub outcome: RunOutcome,
    /// What went wrong.
    pub error: Option<ErrorDetail>,
    /// What its last statement did.
    pub report: Option<RunReport>,
    /// Current database and schema of the session.
    pub namespace: DefaultNamespace,
    /// Rows received.
    pub row_count: u64,
    /// Volume received, in bytes.
    pub received_bytes: u64,
    /// Time of the server until the columns, in microseconds.
    pub execution_us: u64,
    /// Time of the transfer of the rows, in microseconds.
    pub transfer_us: u64,
}

/// Records the start of `run`, and returns its number with the name of its
/// cell; the last attempt goes, unless it is the last success. A run on the
/// notebook records the present results it reads. `None` if the cell is not in
/// the notebook `notebook_id`.
pub(crate) fn start(
    db: &Connection,
    notebook_id: i64,
    run: &StartedRun,
) -> Result<Option<(i64, String)>, DocumentsError> {
    let transaction = db.unchecked_transaction()?;
    let cell: Option<String> = transaction
        .query_row(
            "SELECT name FROM notebook_cells WHERE id = ?1 AND notebook_id = ?2",
            params![run.cell_id, notebook_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(cell) = cell else {
        return Ok(None);
    };
    transaction.execute(
        "DELETE FROM notebook_runs WHERE cell_id = ?1 AND outcome != ?2",
        params![run.cell_id, RunOutcome::Success.key()],
    )?;
    transaction.execute(
        "INSERT INTO notebook_runs
             (cell_id, text, source, connection_id, engine, chosen_database, chosen_schema)
         SELECT id, ?2, ?3, ?4, ?5, database_name, schema_name
         FROM notebook_sql_cells WHERE id = ?1",
        params![
            run.cell_id,
            run.text,
            if run.connection_id.is_some() {
                "connection"
            } else {
                "notebook"
            },
            run.connection_id,
            run.engine.key()
        ],
    )?;
    let id = transaction.last_insert_rowid();
    if run.connection_id.is_none() {
        for read in links::read_by(&transaction, notebook_id, &run.text)? {
            transaction.execute(
                "INSERT INTO notebook_run_reads (run_id, cell_id, read_run_id)
                 SELECT ?1, cell_id, max(id) FROM notebook_runs
                 WHERE cell_id = ?2 AND outcome = ?3 GROUP BY cell_id",
                params![id, read, RunOutcome::Success.key()],
            )?;
        }
    }
    transaction.commit()?;
    Ok(Some((id, cell)))
}

/// Records the columns of the result of the run `run_id`.
pub(crate) fn save_columns(
    db: &Connection,
    run_id: i64,
    columns: &[ResultColumn],
) -> Result<(), DocumentsError> {
    let transaction = db.unchecked_transaction()?;
    for (position, column) in (0_i64..).zip(columns) {
        let origin = column.type_info.origin.as_ref();
        let of_origin = |read: fn(&ColumnOrigin) -> &str| origin.map_or("", read);
        transaction.execute(
            "INSERT INTO notebook_run_columns (run_id, position, name, type_family, type_name,
                 origin_schema, origin_table, origin_column, origin_primary_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                run_id,
                position,
                column.name,
                serde_json::to_value(column.type_info.family)?.as_str(),
                column.type_info.name,
                of_origin(|origin| &origin.schema),
                of_origin(|origin| &origin.table),
                of_origin(|origin| &origin.column),
                origin.is_some_and(|origin| origin.primary_key),
            ],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

/// Records the end of the run `run_id`; a success replaces the former one of
/// its cell.
pub(crate) fn end(db: &Connection, run_id: i64, ended: &EndedRun) -> Result<(), DocumentsError> {
    let json = |value: Option<serde_json::Result<String>>| {
        value.transpose().map(Option::unwrap_or_default)
    };
    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        &format!(
            "UPDATE notebook_runs SET outcome = ?2, error = ?3, report = ?4, database_name = ?5,
                 schema_name = ?6, row_count = ?7, received_bytes = ?8, execution_us = ?9,
                 transfer_us = ?10, ended_at = {NOW}
             WHERE id = ?1"
        ),
        params![
            run_id,
            ended.outcome.key(),
            json(ended.error.as_ref().map(serde_json::to_string))?,
            json(ended.report.as_ref().map(serde_json::to_string))?,
            ended.namespace.database_name,
            ended.namespace.schema_name,
            stored_count(ended.row_count),
            stored_count(ended.received_bytes),
            stored_count(ended.execution_us),
            stored_count(ended.transfer_us)
        ],
    )?;
    if ended.outcome == RunOutcome::Success {
        transaction.execute(
            "DELETE FROM notebook_runs WHERE id != ?1
             AND cell_id = (SELECT cell_id FROM notebook_runs WHERE id = ?1)",
            params![run_id],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

/// `count` as SQLite stores it, on 64 signed bits.
fn stored_count(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// Count of the column `index` of `row`, which `stored_count` wrote.
fn read_count(row: &Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let count: i64 = row.get(index)?;
    Ok(u64::try_from(count).unwrap_or_default())
}

/// Columns of the results of the runs of the notebook `id`, by run.
fn columns_by_run(
    db: &Connection,
    id: i64,
) -> Result<BTreeMap<i64, Vec<RunColumn>>, DocumentsError> {
    let mut statement = db.prepare(
        "SELECT columns.run_id, columns.name, type_family, type_name, origin_schema,
                origin_table, origin_column, origin_primary_key
         FROM notebook_run_columns AS columns
         JOIN notebook_runs AS runs ON runs.id = columns.run_id
         JOIN notebook_cells AS cells ON cells.id = runs.cell_id
         WHERE cells.notebook_id = ?1 ORDER BY columns.run_id, columns.position",
    )?;
    let mut rows = statement.query(params![id])?;
    let mut columns: BTreeMap<i64, Vec<RunColumn>> = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let origin = ColumnOrigin {
            schema: row.get(4)?,
            table: row.get(5)?,
            column: row.get(6)?,
            primary_key: row.get(7)?,
        };
        let family: TypeFamily = serde_json::from_value(row.get::<_, String>(2)?.into())?;
        columns.entry(row.get(0)?).or_default().push(RunColumn {
            name: row.get(1)?,
            right_aligned: family.is_right_aligned(),
            type_info: ColumnTypeInfo {
                family,
                name: row.get(3)?,
                origin: (!origin.column.is_empty()).then_some(origin),
            },
        });
    }
    Ok(columns)
}

/// Runs kept of the cells of the notebook `id` of the user, the oldest first;
/// `None` if it does not exist, is closed or belongs to another user.
pub(crate) fn list(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Option<Vec<CellRun>>, DocumentsError> {
    if !super::cells::is_open(db, user_id, id)? {
        return Ok(None);
    }
    let mut columns = columns_by_run(db, id)?;
    let mut reads = reads_by_run(db, id)?;
    let mut statement = db.prepare(
        "SELECT runs.id, cell_id, runs.text, connection_id, database_name, schema_name,
                started_at, ended_at, outcome, error, report, row_count, received_bytes,
                execution_us, transfer_us, chosen_database, chosen_schema,
                source = 'notebook'
         FROM notebook_runs AS runs JOIN notebook_cells AS cells ON cells.id = runs.cell_id
         WHERE cells.notebook_id = ?1 ORDER BY runs.id",
    )?;
    let mut rows = statement.query(params![id])?;
    let mut runs = Vec::new();
    while let Some(row) = rows.next()? {
        let run_id = row.get(0)?;
        let error: String = row.get(9)?;
        let report: String = row.get(10)?;
        runs.push(CellRun {
            id: run_id,
            cell_id: row.get(1)?,
            text: row.get(2)?,
            connection_id: row.get(3)?,
            on_notebook: row.get(17)?,
            namespace: DefaultNamespace {
                database_name: row.get(4)?,
                schema_name: row.get(5)?,
            }
            .into_namespace(),
            chosen: DefaultNamespace {
                database_name: row.get(15)?,
                schema_name: row.get(16)?,
            }
            .into_namespace(),
            started_at: row.get(6)?,
            ended_at: row.get(7)?,
            outcome: row.get(8)?,
            error: (!error.is_empty())
                .then(|| serde_json::from_str(&error))
                .transpose()?,
            report: (!report.is_empty())
                .then(|| serde_json::from_str(&report))
                .transpose()?,
            reads: reads.remove(&run_id).unwrap_or_default(),
            columns: columns.remove(&run_id).unwrap_or_default(),
            row_count: read_count(row, 11)?,
            received_bytes: read_count(row, 12)?,
            execution_us: read_count(row, 13)?,
            transfer_us: read_count(row, 14)?,
        });
    }
    Ok(Some(runs))
}

/// Results that the runs of the notebook `id` read, by run.
fn reads_by_run(db: &Connection, id: i64) -> Result<BTreeMap<i64, Vec<RunRead>>, DocumentsError> {
    let mut statement = db.prepare(
        "SELECT reads.run_id, reads.cell_id, read_run_id
         FROM notebook_run_reads AS reads JOIN notebook_cells AS cells ON cells.id = reads.cell_id
         WHERE cells.notebook_id = ?1 ORDER BY reads.run_id, cells.position",
    )?;
    let mut rows = statement.query(params![id])?;
    let mut reads: BTreeMap<i64, Vec<RunRead>> = BTreeMap::new();
    while let Some(row) = rows.next()? {
        reads.entry(row.get(0)?).or_default().push(RunRead {
            cell_id: row.get(1)?,
            run_id: row.get(2)?,
        });
    }
    Ok(reads)
}

/// Deletes the runs of the cell `cell_id` of the open notebook `id`: it is as
/// if it had never run. Returns `false` if the cell does not exist or belongs
/// to another user.
fn delete_result(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
) -> Result<bool, DocumentsError> {
    if !super::cells::is_cell(db, user_id, id, cell_id)? {
        return Ok(false);
    }
    db.execute(
        "DELETE FROM notebook_runs WHERE cell_id = ?1 AND outcome != ?2",
        params![cell_id, RunOutcome::Running.key()],
    )?;
    Ok(true)
}

/// Result of a run to read: the engine that wrote its values, and its
/// columns.
pub(crate) struct KeptResult {
    /// Engine that wrote the values.
    pub engine: Engine,
    /// Its columns.
    pub columns: Vec<ResultColumn>,
}

/// Result of the run `run_id` of the notebook `id`, `None` if it does not
/// exist.
fn kept_result(
    db: &Connection,
    user_id: i64,
    id: i64,
    run_id: i64,
) -> Result<Option<KeptResult>, DocumentsError> {
    if !super::cells::is_open(db, user_id, id)? {
        return Ok(None);
    }
    let engine: Option<String> = db
        .query_row(
            "SELECT engine FROM notebook_runs WHERE id = ?1",
            params![run_id],
            |row| row.get(0),
        )
        .optional()?;
    let columns = columns_by_run(db, id)?.remove(&run_id);
    Ok(engine
        .as_deref()
        .and_then(Engine::from_key)
        .zip(columns)
        .map(|(engine, columns)| KeptResult {
            engine,
            columns: columns
                .into_iter()
                .map(|column| ResultColumn {
                    name: column.name,
                    type_info: column.type_info,
                })
                .collect(),
        }))
}

/// Up to `count` rows of the run `run_id`, from the row `first`; empty when
/// its table is gone.
pub(crate) fn rows(
    file: &ResultFile,
    run_id: i64,
    result: &KeptResult,
    first: u64,
    count: u64,
) -> Result<Vec<Vec<Cell>>, FileError> {
    let read = || {
        let table: Option<ResultTable> = file
            .tables()?
            .into_iter()
            .find(|(id, _)| *id == run_id)
            .map(|(_, table)| table);
        match table {
            Some(table) => file.rows(&table, result.engine, &result.columns, first, count),
            None => Ok(Vec::new()),
        }
    };
    Ok(read().map_err(ResultFileError::from)?)
}

/// Routes of the runs.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/notebooks/{id}/runs", get(list_runs))
        .route(
            "/api/notebooks/{id}/runs/{run_id}/rows/{page}",
            get(read_page),
        )
        .route(
            "/api/notebooks/{id}/cells/{cell_id}/result",
            delete(remove_result),
        )
}

/// `GET /api/notebooks/{id}/runs`: runs kept of the cells.
async fn list_runs(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Vec<CellRun>>, ApiError> {
    let runs = state.with_db(move |db, _| list(db, user.id, id)).await?;
    runs.map(Json).ok_or(ApiError::NotFound)
}

/// `GET /api/notebooks/{id}/runs/{run_id}/rows/{page}`: page `page` of the
/// rows of a run, from 0, of `PAGE_ROWS` rows but the last one.
async fn read_page(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, run_id, page)): Path<(i64, i64, u32)>,
) -> Result<Json<Vec<Vec<Cell>>>, ApiError> {
    let result = state
        .with_db(move |db, _| kept_result(db, user.id, id, run_id))
        .await?
        .ok_or(ApiError::NotFound)?;
    let file = files::open(&state, id, false)
        .await?
        .ok_or(ApiError::NotFound)?;
    let first = u64::from(page) * PAGE_ROWS;
    let rows = files::blocking(move || rows(&file, run_id, &result, first, PAGE_ROWS)).await?;
    Ok(Json(rows))
}

/// `DELETE /api/notebooks/{id}/cells/{cell_id}/result`: deletes the result of
/// a cell, and its runs.
async fn remove_result(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| delete_result(db, user.id, id, cell_id))
        .await?;
    if found {
        files::agree(&state, id).await;
    }
    no_content_or_not_found(found)
}

/// Marks as failed the runs that were going on when Prisme stopped, and
/// returns their number.
pub(crate) fn interrupt_unfinished(db: &Connection) -> Result<usize, DocumentsError> {
    let error = serde_json::to_string(&ErrorDetail::SessionClosed)?;
    Ok(db.execute(
        &format!(
            "UPDATE notebook_runs SET outcome = ?1, error = ?2, ended_at = {NOW}
             WHERE outcome = ?3"
        ),
        params![RunOutcome::Error.key(), error, RunOutcome::Running.key()],
    )?)
}
