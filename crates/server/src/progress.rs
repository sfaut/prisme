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
/// out, the last one told standing, and one without a share keeps the last
/// share told at the same stage: an engine may tell it only part of the
/// time (MariaDB), and a progress bar does not go back; a share of another
/// stage tells nothing of this one (PostgreSQL counts the work of each
/// phase apart, and not that of some). The reading stops when `changed`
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
            let progress = kept(told.as_ref(), progress);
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

/// A reading, with the share of the last one told when it has none and the
/// stage has not changed.
fn kept(told: Option<&ExecutionProgress>, reading: ExecutionProgress) -> ExecutionProgress {
    let same_stage = told.filter(|told| told.stage == reading.stage);
    ExecutionProgress {
        fraction: reading
            .fraction
            .or_else(|| same_stage.and_then(|told| told.fraction)),
        ..reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reading of `fraction` at `stage`.
    fn reading(fraction: Option<f64>, stage: &str) -> ExecutionProgress {
        ExecutionProgress {
            fraction,
            stage: Some(stage.to_string()),
            ..ExecutionProgress::default()
        }
    }

    #[test]
    fn keeps_the_last_share_told_when_a_reading_has_none() {
        let told = reading(Some(0.7), "altering table");
        assert_eq!(
            kept(Some(&told), reading(None, "altering table")),
            reading(Some(0.7), "altering table")
        );
        assert_eq!(
            kept(Some(&told), reading(Some(0.9), "Enabling keys")),
            reading(Some(0.9), "Enabling keys")
        );
        assert_eq!(
            kept(None, reading(None, "User sleep")),
            reading(None, "User sleep")
        );
    }

    #[test]
    fn leaves_the_share_of_a_stage_to_that_stage() {
        let scanned = reading(Some(1.0), "building index: scanning table");
        assert_eq!(
            kept(
                Some(&scanned),
                reading(None, "building index: sorting live tuples")
            ),
            reading(None, "building index: sorting live tuples")
        );
    }
}
