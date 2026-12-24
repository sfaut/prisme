//! Progress of the running statement of a DuckDB connection, as DuckDB
//! estimates it: the share of the rows it processed out of those it
//! announced (`QueryProgressTracker` of `duckdb-neo`). DuckDB names no
//! stages. It estimates most plans (a scan, an aggregate, a write), but not
//! all: a recursive CTE stays at 0 %, a total it never moves
//! (`docs/reference/SQL-COMPARISON.md`, section 7).
//!
//! A tracker reads only the statements of its own connection: each
//! connection of a session, the parallel ones included, follows its own.

use duckdb_neo::connection::Connection;
use duckdb_neo::query_progress::QueryProgressTracker;
use futures_util::future::BoxFuture;

use crate::api::{ConnectorError, ExecutionProgress, ProgressReader};

/// Reader of the progress of the statements of a DuckDB connection.
pub(super) struct DuckdbProgress {
    /// Tracker of the connection, which it does not keep open.
    tracker: QueryProgressTracker,
}

impl DuckdbProgress {
    /// Follows the progress of the statements of `connection` from now on.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB refuses the settings of the progress on the
    /// connection.
    pub(super) fn of(connection: &Connection) -> Result<Self, ConnectorError> {
        Ok(Self {
            tracker: QueryProgressTracker::new(connection)?,
        })
    }
}

impl ProgressReader for DuckdbProgress {
    /// The share DuckDB estimates, `None` while nothing runs, once the
    /// connection is closed, or when the reading fails.
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>> {
        let read = self.tracker.snapshot().ok().flatten();
        Box::pin(async move {
            read.map(|progress| ExecutionProgress {
                fraction: Some((progress.percentage / 100.0).clamp(0.0, 1.0)),
                stage: None,
                ..ExecutionProgress::default()
            })
        })
    }
}
