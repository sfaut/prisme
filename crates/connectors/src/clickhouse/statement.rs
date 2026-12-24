//! Statements of a ClickHouse session, read row by row, never loading the
//! whole result in memory.
//!
//! The answer to a statement is a stream of lines: the names of the columns,
//! their types, then the rows; an empty body is that of a statement without
//! rows. The totals of `WITH TOTALS` and the extremes are ordinary last rows
//! (`docs/roadmaps/CLICKHOUSE.md`, decision 15): the empty line before them is
//! left out. An empty text is an empty line too, in a result of one column:
//! the rows are asked with the line break `\r\n`
//! (`output_format_tsv_crlf_end_of_line`), which the line before the totals
//! does not take, a `\r` inside a value being escaped. An account in
//! `readonly=1` refuses that setting: a result of one column of texts then
//! shows an empty row before its totals.
//!
//! A line `__exception__` can announce a failure, or be a row: only the end
//! of the body tells, broken after a failure. The lines from it on wait for
//! that end.
//!
//! A reading given up before its end (`discard`) stops the statement, then
//! drains its answer meanwhile: closing the connection would leave it running, its
//! session locked, until its next rows.

use std::ops::Range;
use std::sync::Mutex;
use std::time::Duration;

use futures_util::future::{BoxFuture, Either, select};
use prisme_dialects::clickhouse::mutation;
use prisme_dialects::verb::StatementVerb;
use reqwest::Response;
use tokio::sync::{OwnedMutexGuard, watch};

use super::http::{EXCEPTION_MARK, Exception, HttpError};
use super::link::Link;
use super::outcome::{self, Summary};
use super::values::{CellForm, cell, column_type, fields, literal, texts};
use crate::api::{ColumnMeta, ConnectorError, Rows};
use crate::columns::{Cell, TypeFamily};
use crate::outcome::StatementOutcome;
use crate::sql_log;

/// Code of a statement sent while another one holds the session
/// (`SESSION_IS_LOCKED`): it did not run.
const SESSION_LOCKED: u32 = 373;

/// Code of a stop that finds no statement, from 26.3
/// (`NOTHING_TO_KILL`); before, the answer is empty.
const NOTHING_TO_KILL: u32 = 785;

/// Delay between two tries of a statement on a locked session, or of a stop
/// that comes before its statement.
const RETRY_DELAY: Duration = Duration::from_millis(100);

/// Tries of the same.
pub(super) const TRIES: usize = 20;

/// Query of what a mutation of the session waits for
/// (`mutations_sync`): 0, nothing.
const MUTATIONS_SYNC_QUERY: &str = "SELECT toString(getSetting('mutations_sync'))";

/// The statement a session runs, shared with what stops it or follows it
/// from another task.
pub(super) struct Running {
    /// Identifier of the statement on the server, from its request to the
    /// end of its answer.
    query: Mutex<Option<String>>,
    /// Was the session ended (`Canceller::terminate`)?
    ended: watch::Sender<bool>,
}

impl Default for Running {
    fn default() -> Self {
        Self {
            query: Mutex::new(None),
            ended: watch::Sender::new(false),
        }
    }
}

impl Running {
    /// Identifier of the running statement.
    pub(super) fn query(&self) -> Option<String> {
        self.lock().clone()
    }

    /// Tells which statement runs.
    fn set(&self, query: Option<String>) {
        *self.lock() = query;
    }

    /// The identifier, that no panic leaves half written.
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.query
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Ends the session: its statement, and those to come, fail.
    pub(super) fn end(&self) {
        self.ended.send_replace(true);
    }

    /// What `future` gives, unless the session ends before it.
    async fn unless_ended<F: Future>(&self, future: F) -> Result<F::Output, HttpError> {
        let mut ended = self.ended.subscribe();
        let end = std::pin::pin!(ended.wait_for(|ended| *ended));
        match select(end, std::pin::pin!(future)).await {
            Either::Left(_) => Err(HttpError::Ended),
            Either::Right((output, _)) => Ok(output),
        }
    }

    /// Stops the running statement, through requests beside its session.
    /// The stop can come before the server knows the statement: it is sent
    /// again as long as that statement runs and is not found, `tries` times.
    pub(super) async fn stop(&self, beside: &Link, tries: usize) -> Result<(), ConnectorError> {
        let Some(query) = self.query() else {
            return Ok(());
        };
        let sql = format!("KILL QUERY WHERE query_id = {} ASYNC", literal(&query));
        for _ in 0..tries {
            let killed = sql_log::traced(&sql, beside.rows(&sql), |_| None).await;
            match killed {
                Ok(rows) if !rows.is_empty() => return Ok(()),
                Err(error) if error.code() != Some(NOTHING_TO_KILL) => return Err(error.into()),
                _ if self.query().as_ref() != Some(&query) => return Ok(()),
                _ => tokio::time::sleep(RETRY_DELAY).await,
            }
        }
        Ok(())
    }
}

/// What a statement needs of its session.
pub(super) struct Context<'a> {
    /// Requests of the session.
    pub link: &'a Link,
    /// The statement it runs.
    pub running: &'a Running,
    /// Its turn on the session, which serves one request at a time.
    pub _turn: OwnedMutexGuard<()>,
    /// Identifier of the statement.
    pub query: String,
    /// Does the server count the rows of an insert once, whatever the
    /// materialized views it feeds?
    pub exact_counts: bool,
}

/// Runs the statement `sql` and returns its result, to read row by row. The
/// reader traces the statement once read (`sql_log::record`): only it knows
/// the transfer time and the end of the result.
pub(super) async fn execute<'a>(
    context: Context<'a>,
    sql: &str,
) -> Result<ClickhouseRows<'a>, HttpError> {
    if context.running.query().is_some() {
        // A result dropped before its end, its connection with it: its
        // statement may still run, until its next rows.
        let _ = context
            .running
            .stop(&context.link.without_session(), 1)
            .await;
    }
    context.running.set(Some(context.query.clone()));
    let response = match context.running.unless_ended(send(&context, sql)).await {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => {
            context.running.set(None);
            return Err(error);
        }
        // `terminate` stops the statement, which stays the one that runs.
        Err(ended) => return Err(ended),
    };
    let mut rows = ClickhouseRows {
        summary: Summary::of(&response),
        response: Some(response),
        sql: sql.to_string(),
        buffer: Vec::new(),
        start: 0,
        searched: 0,
        failing: false,
        columns: Vec::new(),
        forms: Vec::new(),
        started_only: false,
        context,
    };
    if let Some(names) = rows.next_line().await? {
        let names = texts(rows.line(names));
        let types = match rows.next_line().await? {
            Some(types) => texts(rows.line(types)),
            None => Vec::new(),
        };
        rows.describe(names, types);
    } else {
        rows.started_only = starts_only(rows.context.link, sql).await;
    }
    Ok(rows)
}

/// Sends the statement `sql`. A session still locked by a statement just
/// stopped refuses it before running it: it is sent again.
async fn send(context: &Context<'_>, sql: &str) -> Result<Response, HttpError> {
    let mut parameters = vec![("query_id", context.query.clone())];
    if !context.link.identity.refuses_settings() {
        parameters.push(("output_format_tsv_crlf_end_of_line", "1".to_string()));
    }
    let mut tries = 1;
    loop {
        match context.link.send(sql, &parameters).await {
            Err(error) if error.code() == Some(SESSION_LOCKED) && tries < TRIES => {
                tries += 1;
                tokio::time::sleep(RETRY_DELAY).await;
            }
            sent => return sent,
        }
    }
}

/// Did the statement `sql`, which succeeded, only start its change? A
/// mutation goes on after its answer, unless the statement or the session
/// asks to wait for it (`mutations_sync`).
async fn starts_only(link: &Link, sql: &str) -> bool {
    let Some(mutation) = mutation(sql) else {
        return false;
    };
    match mutation.waits {
        Some(waits) => !waits,
        None => sql_log::traced(
            MUTATIONS_SYNC_QUERY,
            link.rows(MUTATIONS_SYNC_QUERY),
            |_| None,
        )
        .await
        .is_ok_and(|rows| rows.first().and_then(|row| row.first()) == Some(&Some("0".into()))),
    }
}

/// Result of a statement being read, row by row.
pub(super) struct ClickhouseRows<'a> {
    /// What the statement needs of its session.
    context: Context<'a>,
    /// Its text, in which a failure tells its position.
    sql: String,
    /// Answer being read; `None` once read to its end.
    response: Option<Response>,
    /// Bytes received, from `start` those not read yet.
    buffer: Vec<u8>,
    /// First byte of the next line.
    start: usize,
    /// First byte of the buffer where no line break was looked for.
    searched: usize,
    /// Was a line `__exception__` met? The lines from it on wait for the end
    /// of the answer.
    failing: bool,
    /// Columns of the result, empty for a statement without rows.
    columns: Vec<ColumnMeta>,
    /// How the values of each column are written.
    forms: Vec<CellForm>,
    /// What the server counted, as its headers tell it.
    summary: Summary,
    /// Did the statement only start its change?
    started_only: bool,
}

impl ClickhouseRows<'_> {
    /// Columns of the result, from the lines of their names and types.
    fn describe(&mut self, names: Vec<Option<String>>, types: Vec<Option<String>>) {
        let types = types.into_iter().chain(std::iter::repeat(None));
        for (name, of_type) in names.into_iter().zip(types) {
            let type_info = column_type(&of_type.unwrap_or_default());
            self.forms.push(CellForm::of(type_info.family));
            self.columns.push(ColumnMeta {
                name: name.unwrap_or_default(),
                right_aligned: type_info.family.is_right_aligned(),
                type_info,
            });
        }
    }

    /// Bytes of the line `line`, without its line break.
    fn line(&self, line: Range<usize>) -> &[u8] {
        let line = &self.buffer[line];
        line.strip_suffix(b"\r").unwrap_or(line)
    }

    /// Is the line `line` no row: the one that comes before the totals?
    fn separates(&self, line: &Range<usize>) -> bool {
        let empty_is_a_row = self.columns.len() == 1
            && self.columns[0].type_info.family == TypeFamily::Text
            // Such a row holds its `\r`, where the setting is accepted.
            && (!line.is_empty() || self.context.link.identity.refuses_settings());
        self.line(line.clone()).is_empty() && !empty_is_a_row
    }

    /// Can the line `line` open the message of a failure? It is the line
    /// `__exception__`, or the empty line that comes before it from 26.3.
    fn announces_exception(&self, line: Range<usize>) -> bool {
        let next = self.buffer.get(line.end + 1..).unwrap_or_default();
        let line = self.line(line);
        line.ends_with(EXCEPTION_MARK) || line.is_empty() && next.starts_with(EXCEPTION_MARK)
    }

    /// Reads the next line, without its `\n`: its place in the buffer, until
    /// the next reading; `None` at the end of the answer.
    async fn next_line(&mut self) -> Result<Option<Range<usize>>, HttpError> {
        loop {
            let ended = self.response.is_none();
            if ended || !self.failing {
                let found = self.buffer[self.searched..]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map(|found| self.searched + found);
                self.searched = found.unwrap_or(self.buffer.len());
                if let Some(end) = found {
                    let line = self.start..end;
                    if ended || !self.announces_exception(line.clone()) {
                        self.start = end + 1;
                        self.searched = self.start;
                        return Ok(Some(line));
                    }
                    self.failing = true;
                }
                if ended {
                    return Ok(None);
                }
            }
            self.receive().await?;
        }
    }

    /// Receives the next bytes of the answer, or its end.
    async fn receive(&mut self) -> Result<(), HttpError> {
        let Some(response) = &mut self.response else {
            return Ok(());
        };
        match self.context.running.unless_ended(response.chunk()).await {
            Ok(Ok(Some(bytes))) => {
                self.buffer.drain(..self.start);
                self.searched -= self.start;
                self.start = 0;
                self.buffer.extend_from_slice(&bytes);
                Ok(())
            }
            Ok(Ok(None)) => {
                self.finish();
                Ok(())
            }
            Ok(Err(error)) => {
                self.finish();
                let rest = std::mem::take(&mut self.buffer);
                let exception = Exception::read_end(&rest[self.start..], &self.sql);
                (self.start, self.searched) = (0, 0);
                Err(exception.map_or_else(
                    || error.into(),
                    |exception| HttpError::Server(Box::new(exception)),
                ))
            }
            Err(ended) => {
                self.response = None;
                self.buffer.clear();
                (self.start, self.searched) = (0, 0);
                Err(ended)
            }
        }
    }

    /// The answer is read to its end: the statement runs no more.
    fn finish(&mut self) {
        self.response = None;
        self.context.running.set(None);
    }

    /// Reads the next row, or `None` at the end of the result.
    async fn read_row(&mut self) -> Result<Option<Vec<Cell>>, HttpError> {
        while let Some(line) = self.next_line().await? {
            if self.separates(&line) {
                continue;
            }
            return Ok(Some(
                fields(self.line(line))
                    .zip(&self.forms)
                    .map(|(field, form)| cell(field, *form))
                    .collect(),
            ));
        }
        Ok(None)
    }
}

impl<'a> Rows<'a> for ClickhouseRows<'a> {
    fn columns(&self) -> &[ColumnMeta] {
        &self.columns
    }

    fn next_row(&mut self) -> BoxFuture<'_, Result<Option<Vec<Cell>>, ConnectorError>> {
        Box::pin(async move { Ok(self.read_row().await?) })
    }

    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        outcome::outcome(
            verb,
            self.summary,
            !self.columns.is_empty(),
            self.started_only,
            self.context.exact_counts,
        )
    }

    fn discard(mut self: Box<Self>) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if self.response.is_none() {
                return;
            }
            let running = self.context.running;
            let beside = self.context.link.without_session();
            let mut stop = std::pin::pin!(running.stop(&beside, TRIES));
            // The server answers the stop only once the rows it is writing
            // are received: they are, while it is asked.
            let mut asked = false;
            while self.response.is_some() {
                self.start = self.buffer.len();
                self.searched = self.start;
                if asked {
                    // The failure is that of the stop.
                    let _ = self.receive().await;
                    continue;
                }
                let stopped = {
                    let received = std::pin::pin!(self.receive());
                    match select(stop.as_mut(), received).await {
                        Either::Left((stopped, _)) => Some(stopped),
                        Either::Right(_) => None,
                    }
                };
                asked = stopped.is_some();
                if let Some(Err(_)) = stopped {
                    // An account that may not read `system.processes` stops
                    // nothing: the connection closes, and the statement
                    // fails at its next rows.
                    self.finish();
                }
            }
        })
    }
}
