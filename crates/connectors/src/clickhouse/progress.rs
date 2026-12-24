//! Progress of the running statement of a ClickHouse session, as
//! `system.processes` tells it (`docs/reference/SQL-COMPARISON.md`, section 9,
//! "Progress"): the share read of what it expects to read, and its memory.
//! The rows read are not told (`docs/roadmaps/CLICKHOUSE.md`, decision 30),
//! nor anything when the server expects no count. The readings go beside the session, which its statement holds,
//! and stay out of the history of the queries (`sql_log`): Prisme sends
//! them, not the user.

use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::link::Link;
use super::statement::Running;
use super::values::literal;
use crate::api::{ExecutionProgress, ProgressReader};

/// Reader of the progress of the statements of a session.
pub(super) struct ClickhouseProgress {
    /// Requests beside the session.
    pub beside: Link,
    /// The statement the session runs.
    pub running: Arc<Running>,
}

impl ProgressReader for ClickhouseProgress {
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>> {
        Box::pin(async move {
            let query = self.running.query()?;
            let sql = format!(
                "SELECT read_rows, total_rows_approx, memory_usage \
                 FROM system.processes WHERE query_id = {}",
                literal(&query)
            );
            let rows = self.beside.rows(&sql).await.ok()?;
            let counts = rows.first()?.iter().map(|count| {
                // The memory can be below zero, once freed by another thread.
                count.as_deref().and_then(|count| count.parse().ok())
            });
            progress_of(&counts.collect::<Vec<Option<u64>>>())
        })
    }
}

/// Progress of a line of the reading: rows read, rows expected, memory.
fn progress_of(counts: &[Option<u64>]) -> Option<ExecutionProgress> {
    let &[Some(rows), Some(expected), memory] = counts else {
        return None;
    };
    (expected > 0).then(|| ExecutionProgress {
        // A share for display: the precision lost beyond 2^53 rows is not seen.
        #[expect(clippy::cast_precision_loss)]
        fraction: Some((rows as f64 / expected as f64).min(1.0)),
        stage: None,
        memory: memory.filter(|memory| *memory > 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_share_of_the_rows_expected() {
        let progress = progress_of(&[Some(25), Some(100), Some(4096)]).unwrap();
        assert_eq!(progress.fraction, Some(0.25));
        assert_eq!(progress.memory, Some(4096));
        // More rows than expected, a memory below zero; nothing expected.
        let over = progress_of(&[Some(150), Some(100), None]).unwrap();
        assert_eq!(over.fraction, Some(1.0));
        assert_eq!(over.memory, None);
        assert_eq!(progress_of(&[Some(150), Some(0), Some(0)]), None);
    }
}
