//! Trace of the SQL sent to the servers: one `tracing` event per statement,
//! under the target `TARGET`, at the `debug` level, with its text, its
//! durations and its outcome (`Sent`). The server turns these events into
//! the history of the queries shown in the interface's console; it adds the
//! context (user, connection, action) through spans of the same target.
//!
//! The connector traces the statements it sends itself, initialisation
//! queries, server identity, current database, `USE`, `KILL QUERY` and the
//! catalog (`traced` for a driver that awaits, `traced_blocking` for one
//! that blocks, the error of each driver told by `TracedError`); a result
//! read in streaming (`execute`) is traced by its reader, which alone knows
//! its transfer time and its end (`record`).
//!
//! The secrets of a statement (passwords of `CREATE USER`, `SET PASSWORD`...)
//! are masked before it is traced (`secret_mask.rs`).

use std::future::Future;
use std::time::{Duration, Instant};

use crate::secret_mask::masked;

/// Target of the trace events, and of the spans that give their context.
pub const TARGET: &str = "prisme_sql";

/// Statement sent to a server, and its outcome.
#[derive(Debug, Default)]
pub struct Sent<'a> {
    /// Text of the statement, as sent (parameters bound for display).
    pub sql: &'a str,
    /// Execution time: until the result, or, for a result read in
    /// streaming, until its columns.
    pub duration: Duration,
    /// Transfer time of the rows of a result read in streaming; zero when
    /// not measured.
    pub transfer: Duration,
    /// Number of rows read, `None` for a statement without a result set.
    pub rows: Option<u64>,
    /// Rows changed by a write.
    pub affected_rows: u64,
    /// Were rows beyond the limit dropped?
    pub truncated: bool,
    /// Failure message, `None` on success.
    pub error: Option<&'a str>,
    /// Did the user stop the statement? Its failure is then a stop, which
    /// the history shows as a warning.
    pub interrupted: bool,
}

/// Traces a statement sent to a server, its secrets masked.
pub fn record(sent: &Sent<'_>) {
    tracing::debug!(
        target: TARGET,
        sql = masked(sent.sql).as_ref(),
        duration_us = micros(sent.duration),
        transfer_us = micros(sent.transfer),
        returns_rows = sent.rows.is_some(),
        rows = sent.rows.unwrap_or(0),
        affected_rows = sent.affected_rows,
        truncated = sent.truncated,
        error = sent.error.unwrap_or(""),
        interrupted = sent.interrupted,
    );
}

/// Error of a driver, as the trace tells it.
pub(crate) trait TracedError {
    /// Message of the failure.
    fn message(&self) -> String;

    /// Did the user stop the statement?
    fn interrupted(&self) -> bool {
        false
    }
}

impl TracedError for mysql_async::Error {
    fn message(&self) -> String {
        self.to_string()
    }
}

/// Traces the statement `sql`, run in `duration`, from its `result`, with
/// the number of rows that `rows_of` counts in it.
fn trace<T, E: TracedError>(
    sql: &str,
    duration: Duration,
    result: &Result<T, E>,
    rows_of: impl FnOnce(&T) -> Option<u64>,
) {
    match result {
        Ok(value) => record(&Sent {
            sql,
            duration,
            rows: rows_of(value),
            ..Sent::default()
        }),
        Err(error) => record(&Sent {
            sql,
            duration,
            error: Some(&error.message()),
            interrupted: error.interrupted(),
            ..Sent::default()
        }),
    }
}

/// Runs a statement and traces it, with the number of rows that `rows_of`
/// counts in its result (`None` without a result set).
pub(crate) async fn traced<T, E, F>(
    sql: &str,
    query: F,
    rows_of: fn(&T) -> Option<u64>,
) -> Result<T, E>
where
    E: TracedError,
    F: Future<Output = Result<T, E>>,
{
    let started = Instant::now();
    let result = query.await;
    trace(sql, started.elapsed(), &result, rows_of);
    result
}

/// Runs a statement with a driver that blocks, and traces it, without a
/// count of rows.
pub(crate) fn traced_blocking<T, E: TracedError>(
    sql: &str,
    run: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let started = Instant::now();
    let result = run();
    trace(sql, started.elapsed(), &result, |_| None);
    result
}

/// Text of a prepared statement with its parameters in place of their
/// markers, as quoted strings, for display only: the statement goes to the
/// server with its parameters apart. A `?` takes the next parameter; a
/// numbered marker (`?1`, `$1`) the parameter of its number, from 1.
pub(crate) fn bound(sql: &str, parameters: &[&str]) -> String {
    let quoted = |parameter: &str| format!("'{}'", parameter.replace('\'', "''"));
    let mut next = parameters.iter();
    let mut text = String::with_capacity(sql.len());
    let mut characters = sql.char_indices().peekable();
    while let Some((start, character)) = characters.next() {
        if character != '?' && character != '$' {
            text.push(character);
            continue;
        }
        let mut end = start + 1;
        while let Some((at, digit)) = characters.peek().copied()
            && digit.is_ascii_digit()
        {
            end = at + 1;
            characters.next();
        }
        let number = &sql[start + 1..end];
        let parameter = if number.is_empty() {
            (character == '?').then(|| next.next()).flatten()
        } else {
            number
                .parse::<usize>()
                .ok()
                .and_then(|number| parameters.get(number.checked_sub(1)?))
        };
        match parameter {
            Some(parameter) => text.push_str(&quoted(parameter)),
            None => text.push_str(&sql[start..end]),
        }
    }
    text
}

/// Duration in microseconds, saturated.
fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_the_parameters_for_display() {
        assert_eq!(
            bound("SELECT a FROM t WHERE s = ? AND u = ?", &["x'y", "z"]),
            "SELECT a FROM t WHERE s = 'x''y' AND u = 'z'"
        );
        assert_eq!(bound("SELECT ?", &[]), "SELECT ?");
    }

    #[test]
    fn binds_the_numbered_parameters_by_their_number() {
        assert_eq!(
            bound("ATTACH ?1 AS ?2", &["a.db", "s"]),
            "ATTACH 'a.db' AS 's'"
        );
        assert_eq!(
            bound("SELECT f(?1), g(?1), $2, $3, $", &["x", "y"]),
            "SELECT f('x'), g('x'), 'y', $3, $"
        );
    }
}
