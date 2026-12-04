//! Progress of the running statements, one rhythm for every progress bar:
//! the share of a query of a notebook, that of a full export, the counters
//! of an export, each told at most every `PROGRESS_INTERVAL`.
//!
//! `follow` reads how far a statement has gone, as its engine tells it
//! (`ProgressReader`), for as long as it runs: a task reads it every
//! interval, and hands each new reading to its follower, until the
//! `Following` it returns is dropped. An engine that tells nothing
//! (`Capabilities::execution_progress` off, SQLite) costs no task.

use std::future::Future;
use std::time::Duration;

use prisme_connectors::api::{ExecutionProgress, Session};
use tokio::task::JoinHandle;

/// Least interval between two tellings of a progress.
pub(crate) const PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

/// Reading of the progress of a running statement; dropped, it stops.
pub(crate) struct Following {
    /// Task that reads the progress.
    task: JoinHandle<()>,
}

impl Drop for Following {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Reads the progress of the statement `session` runs next, every
/// `PROGRESS_INTERVAL`, and calls `changed` with each reading that differs
/// from the previous one; a reading that tells nothing (`None`) is left
/// out, the last one told standing. The reading stops when `changed`
/// answers false (its receiver is gone), or when the `Following` is
/// dropped. `None` for an engine that tells nothing of its statements.
pub(crate) fn follow<F, Fut>(session: &dyn Session, mut changed: F) -> Option<Following>
where
    F: FnMut(ExecutionProgress) -> Fut + Send + 'static,
    Fut: Future<Output = bool> + Send,
{
    if !session.info().capabilities.execution_progress {
        return None;
    }
    let reader = session.progress_reader();
    let task = tokio::spawn(async move {
        let mut told: Option<ExecutionProgress> = None;
        loop {
            tokio::time::sleep(PROGRESS_INTERVAL).await;
            let Some(progress) = reader.read().await else {
                continue;
            };
            if told.as_ref() == Some(&progress) {
                continue;
            }
            told = Some(progress.clone());
            if !changed(progress).await {
                return;
            }
        }
    });
    Some(Following { task })
}
