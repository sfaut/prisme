//! Execution of the queries of a session: one query on the session's
//! connection, or the queries of a batch in parallel, each on its own
//! connection, opened on the session's current database, with their rows
//! streamed to the client in batches that follow their arrival
//! (`RowBatches`): a row received does not wait for others to show. A
//! statement that gives several results (`CALL` of a procedure, compound
//! statement of MariaDB) shows each one as a query of its own, announced as
//! it comes (`ServerMessage::NextResult`).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::task::Poll;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::future::join_all;
use prisme_connectors::api::{self, ConnectorError, Namespace, OpenOptions};
use prisme_connectors::columns::Cell;
use prisme_connectors::drivers;
use prisme_connectors::outcome::StatementOutcome;
use prisme_connectors::sql_log::{self, Sent};
use prisme_dialects::classify::{
    StatementKind, attaches_for_writing, changes_database, classify, classify_with,
};
use prisme_dialects::limit::{LimitOutcome, LimitedQuery, apply_default_limit, written_limit};
use prisme_dialects::qualified::unqualified_names;
use prisme_dialects::temporary::TableName;
use prisme_splitter::{Statement, pieces_in, statement_at, statements_in};
use tokio::sync::Semaphore;
use tracing::Instrument;

use super::limits::{NO_LIMIT, RunLimits, limit_error, qualified_refusal, report, write_refusal};
use super::outbox::SessionStopped;
use super::protocol::{SelectionRange, ServerMessage};
use super::session::{Language, Session, Summary};
use crate::console::{self, Action};
use crate::error_detail::ErrorDetail;
use crate::progress;

/// Weight of a batch at which it leaves, in bytes of its cells in JSON: the
/// page parses its message within a frame (about 8 ms for 1 MB of short
/// cells), whatever the width of the rows. A heavier row leaves alone.
const BATCH_BYTES: usize = 1_000_000;

/// Longest wait of the first row of the first batch of a result: the first
/// rows of a result that arrives without a pause show at once.
const FIRST_BATCH_WAIT: Duration = Duration::from_millis(20);

/// Longest wait of the first row of the next batches: a result that arrives
/// without a pause updates the page about as often as the page applies its
/// messages (every 100 ms).
const BATCH_WAIT: Duration = Duration::from_millis(100);

/// Maximum number of queries run at the same time (one connection each).
const MAX_PARALLEL: usize = 8;

/// How the reading of the rows of a query ended.
enum RowsRead {
    /// Every row read, or up to the first beyond the limit Prisme set
    /// (`truncated`).
    All {
        /// Rows sent to the client.
        row_count: usize,
        /// Did rows remain beyond the limit?
        truncated: bool,
        /// Wait of the last read, which found the end of the rows: for a
        /// statement that gives several results, the time its next result
        /// took to come.
        last_read: Duration,
    },
    /// Reading stopped before the end: a failure of the source, or a stop
    /// asked.
    Stopped {
        /// Rows sent to the client before the stop.
        row_count: usize,
        /// Why reading stopped.
        detail: ErrorDetail,
    },
}

/// Checks the query `sql` against the switches of `limits` (its writes, the
/// tables it names without their database), then gives its kind and its
/// text with the default limit of `limits`. `temporary` tells the temporary
/// tables of the session.
///
/// # Errors
///
/// The detail of the refusal, or of a text that cannot be limited.
pub(super) fn prepared(
    sql: &str,
    language: Language,
    limits: &RunLimits,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Result<(StatementKind, LimitedQuery), ErrorDetail> {
    let kind = classify_with(sql, language.dialect, temporary);
    if let Some(refusal) = write_refusal(&kind, &limits.writes) {
        return Err(refusal);
    }
    if limits.writes.read_only && attaches_for_writing(sql, language.dialect) {
        return Err(ErrorDetail::WriteReadOnly);
    }
    let unqualified = unqualified_names(sql, language.dialect, temporary);
    if let Some(refusal) = qualified_refusal(&unqualified, &limits.writes) {
        return Err(refusal);
    }
    let limited = if limits.max_rows == NO_LIMIT {
        LimitedQuery {
            sql: sql.to_string(),
            outcome: match written_limit(sql, language.dialect) {
                Some(_) => LimitOutcome::UserLimit,
                None => LimitOutcome::NotApplicable,
            },
        }
    } else {
        apply_default_limit(sql, language.dialect, limits.max_rows as u64)
            .map_err(|error| limit_error(&error))?
    };
    Ok((kind, limited))
}

/// Message of the columns of the query `query`, before its rows: their
/// names, alignments and types, the text sent (`limited`), the rows
/// expected, and how long the source took to answer (`execution`).
fn columns_message(
    query: u32,
    columns: &[api::ColumnMeta],
    limited: &LimitedQuery,
    expected_rows: Option<u64>,
    execution: Duration,
) -> ServerMessage {
    ServerMessage::Columns {
        query,
        columns: columns.iter().map(|column| column.name.clone()).collect(),
        right_aligned: columns.iter().map(|column| column.right_aligned).collect(),
        types: columns
            .iter()
            .map(|column| column.type_info.clone())
            .collect(),
        sql: limited.sql.clone(),
        limit: report(limited.outcome),
        expected_rows,
        execution_us: u64::try_from(execution.as_micros()).unwrap_or(u64::MAX),
        executed_at: unix_millis(),
    }
}

impl Session<'_> {
    /// Runs the query `query` of the batch on the session's connection. The
    /// current namespace is read again only if the query can change it.
    ///
    /// Returns `false` if the query failed (the error has then already gone
    /// to the client).
    pub(super) async fn run_on_session(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        query: u32,
        sql: &str,
        limits: &RunLimits,
    ) -> Result<bool, SessionStopped> {
        self.outbox.send(ServerMessage::Started { query }).await?;
        let Some(summary) = self
            .run_query(connection, language, query, sql, limits)
            .await?
        else {
            return Ok(false);
        };
        let namespace = if changes_database(sql, language.dialect) {
            match connection.current_namespace().await {
                Ok(namespace) => {
                    let namespace = namespace.unwrap_or_default();
                    self.remember_namespace(&namespace);
                    namespace
                }
                Err(error) => {
                    let detail = ErrorDetail::of_connector(&error, Some(language.flavor));
                    self.outbox.error(Some(summary.query), detail).await?;
                    return Ok(false);
                }
            }
        } else {
            self.current_namespace()
        };
        self.done(summary, namespace).await?;
        Ok(true)
    }

    /// Runs the queries one after the other on the session's connection, in
    /// the order of the text: a batch that writes or sets the session. After a
    /// failure, the next queries do not run.
    pub(super) async fn run_in_sequence(
        &self,
        connection: &mut dyn api::Session,
        statements: &[&Statement],
        language: Language,
        limits: &RunLimits,
    ) -> Result<(), SessionStopped> {
        let mut failed = false;
        for (query, statement) in (0_u32..).zip(statements.iter()) {
            if failed {
                let detail = if self.is_cancelled(query) {
                    ErrorDetail::QueryInterrupted
                } else {
                    ErrorDetail::QuerySkipped
                };
                self.outbox.error(Some(query), detail).await?;
                continue;
            }
            failed = !self
                .run_on_session(connection, language, query, &statement.sql, limits)
                .await?;
        }
        Ok(())
    }

    /// Runs all the queries in parallel, `MAX_PARALLEL` at most at a time, each
    /// on its own connection opened on the namespace `namespace`.
    pub(super) async fn run_in_parallel(
        &self,
        statements: &[&Statement],
        language: Language,
        limits: &RunLimits,
        namespace: &Namespace,
    ) -> Result<(), SessionStopped> {
        // All the queries start, but wait for a permit before opening their connection.
        let permits = Semaphore::new(MAX_PARALLEL);
        let mut runs = Vec::with_capacity(statements.len());
        for (query, statement) in (0_u32..).zip(statements.iter()) {
            runs.push(self.run_with_permit(
                &permits,
                language,
                query,
                &statement.sql,
                limits,
                namespace,
            ));
        }
        let results = join_all(runs).await;
        results.into_iter().collect()
    }

    /// Waits for a permit among `permits`, then runs the query on a new connection.
    pub(super) async fn run_with_permit(
        &self,
        permits: &Semaphore,
        language: Language,
        query: u32,
        sql: &str,
        limits: &RunLimits,
        namespace: &Namespace,
    ) -> Result<(), SessionStopped> {
        let _permit = permits.acquire().await.map_err(|_| SessionStopped)?;
        if self.is_cancelled(query) {
            return self
                .outbox
                .error(Some(query), ErrorDetail::QueryInterrupted)
                .await;
        }
        self.outbox.send(ServerMessage::Started { query }).await?;
        self.run_on_new_connection(language, query, sql, limits, namespace)
            .await
    }

    /// Runs a query on a new connection, opened like the session's on the
    /// namespace `namespace` (none when empty), without a `USE` of its own;
    /// an engine that does not change namespaces opens it on that of its
    /// settings, and attaches the databases of the session's connection.
    pub(super) async fn run_on_new_connection(
        &self,
        language: Language,
        query: u32,
        sql: &str,
        limits: &RunLimits,
        namespace: &Namespace,
    ) -> Result<(), SessionStopped> {
        let target = self.source.shared.target(&self.source.target);
        let options = OpenOptions {
            // An empty path opens on no database.
            namespace: self.source.switches_namespace().then(|| namespace.clone()),
            ..self.source.options.clone()
        };
        let mut connection = match drivers::of(target.engine).open(&target, options).await {
            Ok(connection) => connection,
            Err(error) => {
                let detail = ErrorDetail::of_connector(&error, Some(language.flavor));
                return self.outbox.error(Some(query), detail).await;
            }
        };
        let result = match self
            .run_query(connection.as_mut(), language, query, sql, limits)
            .await
        {
            Ok(Some(summary)) => self.done(summary, namespace.clone()).await,
            Ok(None) => Ok(()),
            Err(stopped) => Err(stopped),
        };
        connection.close().await;
        result
    }

    /// Runs a query and streams its columns and its rows, then traces it for
    /// the history of the queries (`sql_log`): its execution time, until the
    /// columns, and the transfer time of its rows. Each further result of
    /// the statement becomes a query of its own (`next_result`).
    ///
    /// Returns the summary of the last result, or `None` if the query failed
    /// (the error has then already gone to the client).
    pub(super) async fn run_query(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        query: u32,
        sql: &str,
        limits: &RunLimits,
    ) -> Result<Option<Summary>, SessionStopped> {
        // The statement counts as work in progress until its result is read.
        let _running = self.state.updates.activity.statement();
        let max_rows = limits.max_rows;
        let namespace = self.current_namespace();
        let database = namespace.innermost();
        let temporary = |table: &TableName| self.is_temporary(table, database);
        let (kind, limited) = match prepared(sql, language, limits, &temporary) {
            Ok(prepared) => prepared,
            Err(refusal) => {
                self.outbox.error(Some(query), refusal).await?;
                return Ok(None);
            }
        };

        let started = Instant::now();
        let canceller = connection.canceller();
        let notices = connection.info().capabilities.notices;
        let _running = self
            .cancellation
            .track(self.batch, query, Arc::clone(&canceller));
        // Stop requested while the connection was opening: the query does not start.
        if self.is_cancelled(query) {
            self.outbox
                .error(Some(query), ErrorDetail::QueryInterrupted)
                .await?;
            return Ok(None);
        }
        // The progress of the query, from its start to the end of its rows.
        let outbox = self.outbox.clone();
        let _following = progress::follow(connection, move |progress| {
            let outbox = outbox.clone();
            async move {
                outbox
                    .send(ServerMessage::Progress { query, progress })
                    .await
                    .is_ok()
            }
        });
        let executing = Instant::now();
        // Only the session's connection writes: the parallel queries only read.
        let follow = |succeeded| self.follow_temporary(sql, language, database, succeeded);
        let mut stream = match connection.execute(&limited.sql).await {
            Ok(stream) => {
                follow(true);
                stream
            }
            Err(error) => {
                follow(false);
                let detail = self.failure(query, language, &error);
                sql_log::record(&Sent {
                    sql: &limited.sql,
                    duration: executing.elapsed(),
                    error: Some(&detail.to_string()),
                    interrupted: matches!(detail, ErrorDetail::QueryInterrupted),
                    ..Sent::default()
                });
                self.outbox.error(Some(query), detail).await?;
                return Ok(None);
            }
        };
        let execution = executing.elapsed();
        let transferring = Instant::now();
        let returns_rows = !stream.columns().is_empty();
        let trace =
            |rows: usize, truncated: bool, affected_rows: u64, error: Option<&ErrorDetail>| {
                let text = error.map(ToString::to_string);
                sql_log::record(&Sent {
                    sql: &limited.sql,
                    duration: execution,
                    transfer: transferring.elapsed(),
                    rows: returns_rows.then_some(rows as u64),
                    affected_rows,
                    truncated,
                    error: text.as_deref(),
                    interrupted: matches!(error, Some(ErrorDetail::QueryInterrupted)),
                });
            };
        let expected_rows = match limited.outcome {
            LimitOutcome::UserLimit => written_limit(sql, language.dialect),
            outcome => outcome.set_by_prisme().then_some(max_rows as u64),
        };
        let verb = kind.verb();
        // Query of the result being read, and the guards of the further
        // results, which a stop of their own interrupts too.
        let mut current = query;
        let mut tracked = Vec::new();
        let mut execution = execution;
        let mut result_started = started;
        let mut read_rows = 0;
        let (row_count, truncated) = loop {
            self.outbox
                .send(columns_message(
                    current,
                    stream.columns(),
                    &limited,
                    expected_rows,
                    execution,
                ))
                .await?;
            let read = self
                .stream_rows(
                    [query, current],
                    language,
                    stream.as_mut(),
                    &*canceller,
                    &limited,
                    max_rows,
                )
                .await?;
            let (row_count, truncated, last_read) = match read {
                RowsRead::All {
                    row_count,
                    truncated,
                    last_read,
                } => (row_count, truncated, last_read),
                RowsRead::Stopped { row_count, detail } => {
                    stream.discard().await;
                    trace(read_rows + row_count, false, 0, Some(&detail));
                    self.outbox.error(Some(current), detail).await?;
                    return Ok(None);
                }
            };
            read_rows += row_count;
            // Reading stopped at the limit leaves the rest of the statement unread.
            let next = if truncated {
                Ok(false)
            } else {
                stream.next_result().await
            };
            if next.as_ref().is_ok_and(|more| !more) {
                break (row_count, truncated);
            }
            let ended = Summary {
                query: current,
                row_count,
                truncated,
                verb,
                outcome: StatementOutcome::default(),
                elapsed_ms: result_started.elapsed().as_millis(),
            };
            self.done(ended, self.current_namespace()).await?;
            current = self.queries.fetch_add(1, Ordering::SeqCst);
            tracked.push(
                self.cancellation
                    .track(self.batch, current, Arc::clone(&canceller)),
            );
            self.outbox
                .send(ServerMessage::NextResult {
                    statement: query,
                    query: current,
                    tab: 0,
                    ordinal: 0,
                })
                .await?;
            self.outbox
                .send(ServerMessage::Started { query: current })
                .await?;
            // The query of the next result failed: its result tells it.
            if let Err(error) = next {
                let detail = self.failure(current, language, &error);
                stream.discard().await;
                trace(read_rows, false, 0, Some(&detail));
                self.outbox.error(Some(current), detail).await?;
                return Ok(None);
            }
            execution = last_read;
            result_started = Instant::now()
                .checked_sub(last_read)
                .unwrap_or_else(Instant::now);
        };

        let mut outcome = stream.outcome(verb);
        stream.discard().await;
        trace(read_rows, truncated, outcome.affected.unwrap_or(0), None);
        if notices && !returns_rows && outcome.lacks_notices() {
            // The next statement would clear them: they are read at once.
            let reading = connection
                .notices()
                .instrument(console::action_span(Action::Diagnostics));
            match reading.await {
                Ok(notices) => outcome.notices = notices,
                Err(error) => tracing::warn!("cannot read the warnings of the query: {error}"),
            }
        }
        Ok(Some(Summary {
            query: current,
            row_count,
            truncated,
            verb,
            outcome,
            elapsed_ms: result_started.elapsed().as_millis(),
        }))
    }

    /// Reads the rows of a result from `stream` and sends them to the client
    /// in batches, until the last one, the first beyond a limit Prisme set
    /// on `limited` (the source is then interrupted through `canceller` if
    /// the query has no limit), a failure or a stop asked.
    ///
    /// `[statement, query]`: the query of the statement, and that of the
    /// result, which its messages carry; a stop of either one stops the
    /// reading.
    async fn stream_rows(
        &self,
        [statement, query]: [u32; 2],
        language: Language,
        stream: &mut (dyn api::Rows<'_> + '_),
        canceller: &dyn api::Canceller,
        limited: &LimitedQuery,
        max_rows: usize,
    ) -> Result<RowsRead, SessionStopped> {
        let capped = limited.outcome.set_by_prisme();
        let mut batches = RowBatches::new();
        let mut row_count = 0;
        let mut truncated = false;
        let mut last_read = Duration::ZERO;
        loop {
            let reading = Instant::now();
            let read = {
                let next = stream.next_row();
                tokio::pin!(next);
                match futures_util::poll!(next.as_mut()) {
                    Poll::Ready(read) => read,
                    Poll::Pending => {
                        // The source pauses: the rows already read leave
                        // while the next one is awaited. The read stays the
                        // same future: interrupting it would cut a packet of
                        // the protocol.
                        if let Some(rows) = batches.take() {
                            self.outbox
                                .send(ServerMessage::Rows { query, rows })
                                .await?;
                        }
                        next.await
                    }
                }
            };
            let row = match read {
                Ok(Some(row)) => row,
                Ok(None) => {
                    last_read = reading.elapsed();
                    break;
                }
                Err(error) => {
                    let detail = self.failure(query, language, &error);
                    return Ok(RowsRead::Stopped { row_count, detail });
                }
            };
            if self.is_cancelled(query) || self.is_cancelled(statement) {
                // The server has already received KILL QUERY: reading stops.
                let detail = ErrorDetail::QueryInterrupted;
                return Ok(RowsRead::Stopped { row_count, detail });
            }
            if capped && row_count == max_rows {
                // Row N + 1: the result is truncated, no need to read further.
                truncated = true;
                if limited.outcome.stopped_by_reading() {
                    // Without LIMIT, the source would keep sending rows: it is interrupted.
                    let interrupting = canceller
                        .interrupt()
                        .instrument(console::action_span(Action::Cancel));
                    if let Err(error) = interrupting.await {
                        tracing::warn!("cannot interrupt the query: {error}");
                    }
                }
                break;
            }
            row_count += 1;
            if let Some(rows) = batches.push(row) {
                self.outbox
                    .send(ServerMessage::Rows { query, rows })
                    .await?;
            }
        }
        if let Some(rows) = batches.take() {
            self.outbox
                .send(ServerMessage::Rows { query, rows })
                .await?;
        }
        Ok(RowsRead::All {
            row_count,
            truncated,
            last_read,
        })
    }

    /// Has stopping the query `query` of this batch been requested?
    fn is_cancelled(&self, query: u32) -> bool {
        self.cancellation.is_cancelled(self.batch, query)
    }

    /// Detail of a failed query: "interrupted" if the stop was requested (the
    /// server's error is then that of `KILL QUERY`).
    pub(super) fn failure(
        &self,
        query: u32,
        language: Language,
        error: &ConnectorError,
    ) -> ErrorDetail {
        if self.is_cancelled(query) {
            ErrorDetail::QueryInterrupted
        } else {
            ErrorDetail::of_connector(error, Some(language.flavor))
        }
    }

    /// Announces the end of a result.
    pub(super) async fn done(
        &self,
        summary: Summary,
        namespace: Namespace,
    ) -> Result<(), SessionStopped> {
        self.outbox
            .send(ServerMessage::Done {
                query: summary.query,
                row_count: summary.row_count,
                truncated: summary.truncated,
                verb: summary.verb,
                outcome: summary.outcome,
                elapsed_ms: summary.elapsed_ms,
                namespace,
            })
            .await
    }
}

/// Do the queries only read? They can then run in parallel, each on its own
/// connection. A write, a setting of the session, a control of the
/// transaction, a query that changes the current namespace (`USE`, which
/// the next queries of the text follow) or a query Prisme cannot parse
/// needs the session's connection and the order of the text.
pub(super) fn reads_only(statements: &[&Statement], language: Language) -> bool {
    statements.iter().all(|statement| {
        classify(&statement.sql, language.dialect) == StatementKind::Read
            && !changes_database(&statement.sql, language.dialect)
    })
}

/// Rows of a result gathered into the batches of the `rows` messages. A
/// batch leaves at the first of these moments:
///
/// - the source pauses: the next row has not arrived yet (`take`, called by
///   the reading of the rows), so a result that arrives slowly shows as it
///   arrives;
/// - it weighs `BATCH_BYTES`: a message of heavy rows stays small;
/// - its first row has waited `FIRST_BATCH_WAIT` for the first batch of the
///   result, `BATCH_WAIT` for the next ones: a result that never pauses
///   shows its first rows at once, then updates regularly.
///
/// The number of rows of a batch thus follows the arrival of the rows: one
/// packet of the target server for a slow result, more rows when the client
/// reads slowly, since the rows then wait in the network buffer and the
/// source no longer pauses.
pub(super) struct RowBatches {
    /// Batch being filled.
    batch: Vec<Vec<Cell>>,
    /// Weight of the batch, in bytes of its cells in JSON.
    bytes: usize,
    /// Instant its first row was added; `None` while it is empty.
    opened_at: Option<Instant>,
    /// Has a batch of the result already left?
    sent: bool,
}

impl RowBatches {
    /// Starts the first batch of a result.
    pub(super) fn new() -> Self {
        Self {
            batch: Vec::new(),
            bytes: 0,
            opened_at: None,
            sent: false,
        }
    }

    /// Adds a row; returns the batch if it leaves now, by its weight or by
    /// the wait of its first row.
    pub(super) fn push(&mut self, row: Vec<Cell>) -> Option<Vec<Vec<Cell>>> {
        self.push_at(row, Instant::now())
    }

    /// Adds a row at the instant `now`; returns the batch if it leaves now,
    /// by its weight or by the wait of its first row.
    pub(super) fn push_at(&mut self, row: Vec<Cell>, now: Instant) -> Option<Vec<Vec<Cell>>> {
        let opened_at = *self.opened_at.get_or_insert(now);
        self.bytes += weight(&row);
        self.batch.push(row);
        let wait = if self.sent {
            BATCH_WAIT
        } else {
            FIRST_BATCH_WAIT
        };
        if self.bytes >= BATCH_BYTES || now.duration_since(opened_at) >= wait {
            self.take()
        } else {
            None
        }
    }

    /// Takes the batch, to send it: when the source pauses, or at the end of
    /// the result. `None` if it is empty.
    pub(super) fn take(&mut self) -> Option<Vec<Vec<Cell>>> {
        self.bytes = 0;
        self.opened_at = None;
        if self.batch.is_empty() {
            return None;
        }
        self.sent = true;
        Some(std::mem::take(&mut self.batch))
    }
}

/// Weight of a row in its message, in bytes: the text of its cells with the
/// quotes and separators of their JSON, `null` for NULL; escapes left out.
fn weight(row: &[Cell]) -> usize {
    let cells: usize = row
        .iter()
        .map(|cell| cell.as_ref().map_or(5, |text| text.len() + 3))
        .sum();
    cells + 2
}

/// Present instant, in milliseconds since the Unix epoch; 0 if the system clock
/// is set before it.
fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Queries to run, in the order of the text: the one under the cursor; without
/// a cursor, those the selected passages touch; without either, all of them.
pub(super) fn chosen_statements<'a>(
    statements: &'a [Statement],
    cursor: Option<usize>,
    selection: &[SelectionRange],
) -> Vec<&'a Statement> {
    if let Some(cursor) = cursor {
        return statement_at(statements, cursor)
            .map(|index| vec![&statements[index]])
            .unwrap_or_default();
    }
    if selection.is_empty() {
        return statements.iter().collect();
    }
    let mut touched = vec![false; statements.len()];
    for range in selection {
        for index in statements_in(statements, range.start, range.end) {
            touched[index] = true;
        }
    }
    statements
        .iter()
        .zip(touched)
        .filter_map(|(statement, touched)| touched.then_some(statement))
        .collect()
}

/// Selected text only, as queries in the order of the text: of each query
/// the passages touch, the part inside them (`pieces_in`). Overlapping or
/// adjacent passages count as one; a query touched by two separate passages
/// gives two queries. Without a passage, none.
pub(super) fn selected_pieces(
    statements: &[Statement],
    selection: &[SelectionRange],
) -> Vec<Statement> {
    let mut ranges: Vec<(usize, usize)> = selection
        .iter()
        .map(|range| (range.start, range.end))
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
        .into_iter()
        .flat_map(|(start, end)| pieces_in(statements, start, end))
        .collect()
}
