//! Progress of the running statement of a MySQL or MariaDB connection, as
//! the server tells it in `information_schema.PROCESSLIST`: the stage named
//! by `STATE` ("Copying to tmp table"), and on MariaDB the share of the
//! statement, from its stages (`STAGE`, `MAX_STAGE`) and the share of the
//! current one (`PROGRESS`). MariaDB counts stages only for some statements
//! (an `ALTER TABLE` by copy, an index added); MySQL tells the stage alone
//! (`docs/SQL-COMPARISON.md`, section 3.19).
//!
//! The connection of the statement is busy with it: the readings go through
//! a second connection of the same account, which sees its own threads. It
//! opens at the first reading, so that a statement that ends before costs
//! nothing, without the initialisation queries of the session, and stays
//! open for the next ones. Its readings stay out of the history of the
//! queries (`sql_log`): Prisme sends them, not the user.

use futures_util::future::BoxFuture;
use mysql_async::Conn;
use mysql_async::prelude::Queryable;
use tokio::sync::Mutex;

use super::driver::{MysqlTarget, connect};
use crate::api::{ExecutionProgress, ProgressReader};

/// Reader of the progress of the statements of a connection.
pub(super) struct MysqlProgress {
    /// Settings of the readings' connection: those of the session, without
    /// its initialisation queries.
    target: MysqlTarget,
    /// Id of the session's connection on the server (`Conn::id()`).
    connection_id: u32,
    /// Is the server MariaDB, which tells the share of some statements?
    mariadb: bool,
    /// Connection of the readings, opened at the first one.
    reader: Mutex<Option<Conn>>,
}

impl MysqlProgress {
    /// Reader of the statements of the connection `connection_id` of a
    /// session opened with `target`.
    pub(super) fn new(target: &MysqlTarget, connection_id: u32, mariadb: bool) -> Self {
        Self {
            target: MysqlTarget {
                init_statements: Vec::new(),
                ..target.clone()
            },
            connection_id,
            mariadb,
            reader: Mutex::new(None),
        }
    }

    /// Query of a reading: the command of the connection, its stage, and on
    /// MariaDB its stages and the share of the current one.
    fn reading(&self) -> String {
        let id = self.connection_id;
        let stages = if self.mariadb {
            "STAGE, MAX_STAGE, PROGRESS"
        } else {
            "NULL, NULL, NULL"
        };
        format!(
            "SELECT COMMAND, STATE, {stages} FROM information_schema.PROCESSLIST WHERE ID = {id}"
        )
    }
}

/// A line of `PROCESSLIST`, each value as text: command, stage, current
/// stage, number of stages, share of the current stage in percent.
type Line = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

impl ProgressReader for MysqlProgress {
    /// The stage and the share of the running statement; `None` while the
    /// connection runs nothing, or when the reading fails, which closes the
    /// connection of the readings: the next one opens it again.
    fn read(&self) -> BoxFuture<'_, Option<ExecutionProgress>> {
        Box::pin(async move {
            let mut reader = self.reader.lock().await;
            if reader.is_none() {
                *reader = Some(connect(&self.target).await.ok()?);
            }
            let connection = reader.as_mut()?;
            let line = match connection.query_first::<Line, _>(self.reading()).await {
                Ok(line) => line?,
                Err(_) => {
                    *reader = None;
                    return None;
                }
            };
            progress_of(line)
        })
    }
}

impl Drop for MysqlProgress {
    /// Closes the connection of the readings, in the background.
    fn drop(&mut self) {
        let reader = self.reader.get_mut().take();
        if let (Some(connection), Ok(runtime)) = (reader, tokio::runtime::Handle::try_current()) {
            runtime.spawn(async move {
                // The reading ends: a failure to disconnect changes nothing.
                let _ = connection.disconnect().await;
            });
        }
    }
}

/// Progress told by a line of `PROCESSLIST`; `None` for a connection that
/// runs nothing (`Sleep`), or a line that tells nothing.
fn progress_of((command, state, stage, max_stage, share): Line) -> Option<ExecutionProgress> {
    if command.as_deref() == Some("Sleep") {
        return None;
    }
    let number = |text: Option<String>| text.and_then(|text| text.parse::<f64>().ok());
    let fraction = match (number(stage), number(max_stage), number(share)) {
        (Some(stage), Some(max_stage), Some(share)) if max_stage > 0.0 => {
            Some(statement_share(stage, max_stage, share))
        }
        _ => None,
    };
    let stage = state.filter(|state| !state.is_empty());
    (fraction.is_some() || stage.is_some()).then_some(ExecutionProgress { fraction, stage })
}

/// Share of a statement of MariaDB, from 0 to 1: the stages done, then the
/// share of the current one (`PROGRESS`, in percent), out of `max_stage`.
fn statement_share(stage: f64, max_stage: f64, share: f64) -> f64 {
    ((stage.max(1.0) - 1.0 + share / 100.0) / max_stage).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of `PROCESSLIST`.
    fn line(values: [Option<&str>; 5]) -> Line {
        let [command, state, stage, max_stage, share] = values.map(|value| value.map(String::from));
        (command, state, stage, max_stage, share)
    }

    #[test]
    fn reads_the_stage_and_the_share_of_a_statement() {
        // MariaDB, rebuild by copy: stage 1 of 2, half of it done.
        let copying = line([
            Some("Query"),
            Some("copy to tmp table"),
            Some("1"),
            Some("2"),
            Some("50.000"),
        ]);
        assert_eq!(
            progress_of(copying),
            Some(ExecutionProgress {
                fraction: Some(0.25),
                stage: Some("copy to tmp table".to_string()),
            })
        );
        // MySQL: the stage alone; MariaDB without stages counted alike.
        for counted in [None, Some("0")] {
            let sleeping = line([Some("Query"), Some("User sleep"), counted, counted, counted]);
            assert_eq!(
                progress_of(sleeping),
                Some(ExecutionProgress {
                    fraction: None,
                    stage: Some("User sleep".to_string()),
                })
            );
        }
        assert_eq!(
            progress_of(line([Some("Sleep"), Some(""), None, None, None])),
            None
        );
        assert_eq!(
            progress_of(line([Some("Query"), Some(""), None, None, None])),
            None
        );
    }

    #[test]
    fn counts_the_stages_done_before_the_current_one() {
        assert_eq!(statement_share(2.0, 4.0, 0.0), 0.25);
        assert_eq!(statement_share(4.0, 4.0, 100.0), 1.0);
        assert_eq!(statement_share(0.0, 2.0, 0.0), 0.0);
    }
}
