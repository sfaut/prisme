//! Runs of the cells of the notebooks (`docs/roadmaps/NOTEBOOK.md`, decisions
//! 2 and 12), in the tables `notebook_runs` and `notebook_run_columns`. Their
//! rows are in the file of the notebook (`notebooks/files.rs`).

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{Connection, params};
use serde::Serialize;
use ts_rs::TS;

use crate::documents::{DocumentsError, NOW};
use crate::error_detail::ErrorDetail;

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
