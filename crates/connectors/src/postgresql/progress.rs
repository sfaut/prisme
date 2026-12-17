//! Progress of the running statement of a PostgreSQL connection, as the
//! server tells it (`docs/SQL-COMPARISON.md`, section 3.19): the phase and
//! the share of that phase done, for the commands that have a view of
//! their progress (`pg_stat_progress_create_index`, `_vacuum`, `_cluster`,
//! `_analyze` since 13, `_copy` since 14); else what the statement waits
//! for (`wait_event_type` and `wait_event` of `pg_stat_activity`: a lock
//! held by another session, a read of the disk), any statement included.
//!
//! The connection of the statement is busy with it: the readings go through
//! a second connection of the same account, which sees its own sessions. It
//! opens at the first reading, so that a statement that ends before costs
//! nothing, without the initialisation queries of the session, and stays
//! open for the next ones. Its readings stay out of the history of the
//! queries (`sql_log`): Prisme sends them, not the user.

use futures_util::future::BoxFuture;
use tokio::sync::Mutex;

use super::driver::connect;
use super::wire::Wire;
use crate::api::{ExecutionProgress, ProgressReader};
use crate::server::ServerTarget;

/// Reader of the progress of the statements of a connection.
pub(super) struct PostgresqlProgress {
    /// Settings of the readings' connection: those of the session, without
    /// its initialisation queries nor its read-only mode.
    target: ServerTarget,
    /// Query of a reading, for the process of the session and the views of
    /// its server.
    reading: String,
    /// Connection of the readings, opened at the first one.
    reader: Mutex<Option<Wire>>,
}

impl PostgresqlProgress {
    /// Reader of the statements of the process `process` of a session
    /// opened with `target`, on a server of major version `major`.
    pub(super) fn new(target: &ServerTarget, process: i32, major: u32) -> Self {
        Self {
            target: target.bare(),
            reading: reading(process, major),
            reader: Mutex::new(None),
        }
    }
}

/// Phase and share of the phase done, of each view of the progress the
/// server of major version `major` has: the counters of the work of the
/// phase, when it counts its work and its total.
fn phases(major: u32) -> Vec<&'static str> {
    let mut views = vec![
        "SELECT pid, phase, CASE
             WHEN phase LIKE '%scanning table' AND blocks_total > 0
                 THEN blocks_done::float8 / blocks_total
             WHEN (phase LIKE '%loading tuples%' OR phase LIKE '%scanning index')
                 AND tuples_total > 0 THEN tuples_done::float8 / tuples_total
             WHEN phase LIKE 'waiting for%' AND lockers_total > 0
                 THEN lockers_done::float8 / lockers_total
         END
         FROM pg_stat_progress_create_index",
        "SELECT pid, phase, CASE
             WHEN phase = 'scanning heap' AND heap_blks_total > 0
                 THEN heap_blks_scanned::float8 / heap_blks_total
             WHEN phase = 'vacuuming heap' AND heap_blks_total > 0
                 THEN heap_blks_vacuumed::float8 / heap_blks_total
         END
         FROM pg_stat_progress_vacuum",
        "SELECT pid, phase, CASE
             WHEN phase = 'seq scanning heap' AND heap_blks_total > 0
                 THEN heap_blks_scanned::float8 / heap_blks_total
         END
         FROM pg_stat_progress_cluster",
    ];
    if major >= 13 {
        views.push(
            "SELECT pid, phase, CASE
                 WHEN phase = 'acquiring sample rows' AND sample_blks_total > 0
                     THEN sample_blks_scanned::float8 / sample_blks_total
                 WHEN phase = 'acquiring inherited sample rows' AND child_tables_total > 0
                     THEN child_tables_done::float8 / child_tables_total
             END
             FROM pg_stat_progress_analyze",
        );
    }
    if major >= 14 {
        // `COPY` has no phases: its command stands for one; it knows its
        // total in bytes when it reads a file.
        views.push(
            "SELECT pid, command, CASE
                 WHEN bytes_total > 0 THEN bytes_processed::float8 / bytes_total
             END
             FROM pg_stat_progress_copy",
        );
    }
    views
}

/// Query of a reading: the state of the process `process` and what it
/// waits for, with its phase and the share of it done, when a view of the
/// progress of the server of major version `major` has its line.
fn reading(process: i32, major: u32) -> String {
    let phases = phases(major).join(" UNION ALL ");
    format!(
        "SELECT a.state, a.wait_event_type, a.wait_event, p.phase, p.share \
         FROM pg_stat_activity a LEFT JOIN ({phases}) p (pid, phase, share) ON p.pid = a.pid \
         WHERE a.pid = {process}"
    )
}

/// A line of a reading, each value as text: state, kind of the wait, wait,
/// phase, share of the phase done.
type Line = [Option<String>; 5];

impl ProgressReader for PostgresqlProgress {
    /// The phase or the wait, and the share, of the running statement;
    /// `None` while the connection runs nothing, or when the reading fails,
    /// which closes the connection of the readings: the next one opens it
    /// again.
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>> {
        Box::pin(async move {
            let mut reader = self.reader.lock().await;
            if reader.is_none() {
                *reader = Some(connect(&self.target, &[]).await.ok()?);
            }
            let connection = reader.as_mut()?;
            let rows = match connection.query(&self.reading).await {
                Ok(rows) => rows,
                Err(_) => {
                    if let Some(connection) = reader.take() {
                        connection.close().await;
                    }
                    return None;
                }
            };
            let line: Line = rows.into_iter().next()?.try_into().ok()?;
            progress_of(line)
        })
    }
}

impl Drop for PostgresqlProgress {
    /// Closes the connection of the readings, in the background.
    fn drop(&mut self) {
        let reader = self.reader.get_mut().take();
        if let (Some(connection), Ok(runtime)) = (reader, tokio::runtime::Handle::try_current()) {
            runtime.spawn(connection.close());
        }
    }
}

/// Progress told by a line of a reading; `None` for a process that runs
/// nothing (`idle`, `idle in transaction`), or a line that tells nothing.
/// The phase of a view of the progress comes first, else the wait, in the
/// words of the server (`Lock: relation`, `IO: DataFileRead`).
fn progress_of([state, wait_kind, wait, phase, share]: Line) -> Option<ExecutionProgress> {
    if state.as_deref() != Some("active") {
        return None;
    }
    let fraction = share
        .and_then(|share| share.parse::<f64>().ok())
        .map(|share| share.clamp(0.0, 1.0));
    let stage = phase
        .filter(|phase| !phase.is_empty())
        .or(match (wait_kind, wait) {
            (Some(kind), Some(wait)) => Some(format!("{kind}: {wait}")),
            _ => None,
        });
    (fraction.is_some() || stage.is_some()).then_some(ExecutionProgress { fraction, stage })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of a reading.
    fn line(values: [Option<&str>; 5]) -> Line {
        values.map(|value| value.map(String::from))
    }

    #[test]
    fn reads_the_phase_and_its_share_before_the_wait() {
        let scanning = line([
            Some("active"),
            Some("IO"),
            Some("DataFileRead"),
            Some("building index: scanning table"),
            Some("0.25"),
        ]);
        assert_eq!(
            progress_of(scanning),
            Some(ExecutionProgress {
                fraction: Some(0.25),
                stage: Some("building index: scanning table".to_string()),
            })
        );
        let sorting = line([
            Some("active"),
            None,
            None,
            Some("building index: sorting live tuples"),
            None,
        ]);
        assert_eq!(
            progress_of(sorting),
            Some(ExecutionProgress {
                fraction: None,
                stage: Some("building index: sorting live tuples".to_string()),
            })
        );
    }

    #[test]
    fn reads_the_wait_of_any_statement() {
        let blocked = line([Some("active"), Some("Lock"), Some("relation"), None, None]);
        assert_eq!(
            progress_of(blocked),
            Some(ExecutionProgress {
                fraction: None,
                stage: Some("Lock: relation".to_string()),
            })
        );
        // Computing, without a wait nor a phase: nothing to tell.
        assert_eq!(
            progress_of(line([Some("active"), None, None, None, None])),
            None
        );
    }

    #[test]
    fn tells_nothing_of_an_idle_process() {
        for state in ["idle", "idle in transaction"] {
            let idle = line([Some(state), Some("Client"), Some("ClientRead"), None, None]);
            assert_eq!(progress_of(idle), None, "{state}");
        }
    }

    #[test]
    fn reads_only_the_views_of_the_version() {
        assert!(!reading(7, 12).contains("pg_stat_progress_analyze"));
        assert!(!reading(7, 13).contains("pg_stat_progress_copy"));
        let latest = reading(7, 19);
        assert!(latest.contains("pg_stat_progress_copy"));
        assert!(latest.ends_with("WHERE a.pid = 7"));
    }
}
