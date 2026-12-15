//! Statements of a PostgreSQL session, read row by row (`execute`, then
//! `ResultStream`), never loading the whole result in memory
//! (`docs/ROADMAP-POSTGRESQL.md`, decision 6).
//!
//! A statement goes in one round trip (`Wire::send`); its columns come
//! first (`RowDescription`), then its rows, its tag (`CommandComplete`) and
//! the transaction state (`ReadyForQuery`). A statement without rows is
//! read to its end before `execute` returns, so that its failure is that of
//! `execute`, as on every engine. The types and the relations its columns
//! name that the session does not know yet (made since it opened) are read
//! through a connection of its own (`Lookup`): the connection of the
//! statement is busy sending its rows.
//!
//! A reading given up before its end (`discard`) cancels the statement,
//! then drains its messages: a result of many rows is not read for
//! nothing.

use fallible_iterator::FallibleIterator;
use futures_util::future::BoxFuture;
use postgres_protocol::message::backend::Message;
use prisme_dialects::verb::StatementVerb;

use super::driver::{connect, rows};
use super::outcome;
use super::values::{CellForm, Relations, Types, cell, relations_query, types_query};
use super::wire::{ServerError, Wire, WireError, cancel, server_error};
use crate::api::{ColumnMeta, ConnectorError, Rows};
use crate::columns::{Cell, ColumnTypeInfo};
use crate::outcome::{Notice, StatementOutcome};
use crate::server::ServerTarget;

/// Verbs of the tags after which the names and the columns of the
/// relations known may have changed, or been rolled back.
const CATALOG_CHANGES: [&str; 4] = ["ALTER", "DROP", "ROLLBACK", "COMMIT"];

/// What a statement reads of its session besides its connection.
pub(super) struct Context<'a> {
    /// Types of the database.
    pub types: &'a mut Types,
    /// Relations already asked, for the origins of the columns.
    pub relations: &'a mut Relations,
    /// Connection of the lookups of types and relations.
    pub lookup: &'a mut Lookup,
    /// Notices of the last statement, for `Session::notices`.
    pub notices: &'a mut Vec<Notice>,
    /// Digits of the currency of the session after its point.
    pub money_scale: usize,
}

/// Connection of a session that reads the types and the relations its
/// statements name, opened the first time it is needed.
pub(super) struct Lookup {
    /// Settings of the connections of the session.
    target: ServerTarget,
    /// The connection, once opened.
    wire: Option<Wire>,
}

impl Lookup {
    /// Lookups on the server of `target`, without a connection yet.
    pub(super) fn new(target: &ServerTarget) -> Self {
        Self {
            target: target.bare(),
            wire: None,
        }
    }

    /// Rows of `sql`, on the connection of the lookups; `None` when it
    /// cannot open or the query fails: a type or an origin is then left
    /// unknown, as a detail of the result.
    async fn rows(&mut self, sql: &str) -> Option<Vec<Vec<Option<String>>>> {
        if self.wire.as_ref().is_none_or(Wire::is_broken) {
            self.wire = Some(connect(&self.target, &[]).await.ok()?);
        }
        rows(self.wire.as_mut()?, sql).await.ok()
    }

    /// Closes its connection.
    pub(super) async fn close(self) {
        if let Some(wire) = self.wire {
            wire.close().await;
        }
    }
}

/// A column as `RowDescription` describes it.
struct Field {
    /// Its name.
    name: String,
    /// OID of its type.
    type_oid: u32,
    /// Modifier of its type, `-1` for none.
    modifier: i32,
    /// OID of the relation it reads, 0 for none.
    table_oid: u32,
    /// Number of its column in that relation, 0 for none.
    column_id: i16,
}

/// Result of a statement being read, row by row.
pub(super) struct ResultStream<'a> {
    /// Connection of the session, borrowed until the end of the reading.
    wire: &'a mut Wire,
    /// What the statement reads of its session.
    context: Context<'a>,
    /// Columns of the result, empty for a statement without rows.
    columns: Vec<ColumnMeta>,
    /// How the values of each column are written.
    forms: Vec<CellForm>,
    /// Tag of its `CommandComplete`, once read.
    tag: Option<String>,
    /// Failure of the statement, received before its end.
    failure: Option<ServerError>,
    /// Is the statement read to its end (`ReadyForQuery`)?
    done: bool,
}

/// Runs the statement `sql` on `wire` and returns its result, to read row
/// by row. The reader traces the statement once read (`sql_log::record`):
/// only it knows the transfer time and the end of the result.
pub(super) async fn execute<'a>(
    wire: &'a mut Wire,
    context: Context<'a>,
    sql: &str,
) -> Result<ResultStream<'a>, ConnectorError> {
    wire.send(sql).await?;
    let mut stream = ResultStream {
        wire,
        context,
        columns: Vec::new(),
        forms: Vec::new(),
        tag: None,
        failure: None,
        done: false,
    };
    loop {
        match stream.wire.next().await? {
            Message::RowDescription(body) => {
                let mut fields = Vec::new();
                let mut described = body.fields();
                while let Some(field) = described.next().map_err(WireError::Io)? {
                    fields.push(Field {
                        name: field.name().to_string(),
                        type_oid: field.type_oid(),
                        modifier: field.type_modifier(),
                        table_oid: field.table_oid(),
                        column_id: field.column_id(),
                    });
                }
                stream.describe(&fields).await;
                return Ok(stream);
            }
            Message::NoData | Message::EmptyQueryResponse => {
                // Read to its end: its failure is that of `execute`.
                while stream.next_message().await?.is_some() {}
                return Ok(stream);
            }
            Message::ErrorResponse(body) => {
                let error = server_error(&body);
                stream.wire.drain().await?;
                stream.end_of(None);
                return Err(WireError::Server(Box::new(error)).into());
            }
            Message::CopyInResponse(_) => stream.wire.refuse_copy().await?,
            Message::ReadyForQuery(_) => {
                stream.done = true;
                return Ok(stream);
            }
            _ => {}
        }
    }
}

impl<'a> ResultStream<'a> {
    /// Columns of the result from their `fields`, the types and the
    /// relations unknown read first through the lookups.
    async fn describe(&mut self, fields: &[Field]) {
        let mut types: Vec<u32> = fields
            .iter()
            .map(|field| field.type_oid)
            .filter(|oid| !self.context.types.knows(*oid))
            .collect();
        types.sort_unstable();
        types.dedup();
        if !types.is_empty()
            && let Some(rows) = self.context.lookup.rows(&types_query(&types)).await
        {
            self.context.types.add(rows);
        }
        let mut relations: Vec<u32> = fields
            .iter()
            .map(|field| field.table_oid)
            .filter(|oid| *oid != 0 && !self.context.relations.knows(*oid))
            .collect();
        relations.sort_unstable();
        relations.dedup();
        if !relations.is_empty()
            && let Some(rows) = self.context.lookup.rows(&relations_query(&relations)).await
        {
            self.context.relations.add(&relations, rows);
        }
        for field in fields {
            let (family, name) = self.context.types.describe(field.type_oid, field.modifier);
            let type_info = ColumnTypeInfo {
                family,
                name,
                origin: self
                    .context
                    .relations
                    .origin(field.table_oid, field.column_id),
            };
            self.columns.push(ColumnMeta {
                name: field.name.clone(),
                right_aligned: family.is_right_aligned(),
                type_info,
            });
            self.forms.push(CellForm::of(field.type_oid));
        }
    }

    /// Reads the next message of the statement, a row or its end: the row,
    /// `None` at its end, its failure once its end is read.
    async fn next_message(&mut self) -> Result<Option<Vec<Cell>>, ConnectorError> {
        if self.done {
            return Ok(None);
        }
        loop {
            match self.wire.next().await? {
                Message::DataRow(body) => {
                    let buffer = body.buffer();
                    let mut ranges = body.ranges();
                    let mut cells = Vec::with_capacity(self.forms.len());
                    let mut column = 0;
                    while let Some(range) = ranges.next().map_err(WireError::Io)? {
                        let form = self.forms.get(column).copied().unwrap_or(CellForm::Text);
                        cells.push(range.and_then(|range| {
                            cell(&buffer[range], form, self.context.money_scale)
                        }));
                        column += 1;
                    }
                    return Ok(Some(cells));
                }
                Message::CommandComplete(body) => {
                    self.tag = body.tag().ok().map(str::to_string);
                }
                Message::ErrorResponse(body) => self.failure = Some(server_error(&body)),
                Message::CopyInResponse(_) => self.wire.refuse_copy().await?,
                Message::ReadyForQuery(_) => {
                    self.done = true;
                    let tag = self.tag.clone();
                    self.end_of(tag.as_deref());
                    return match self.failure.take() {
                        Some(error) => Err(WireError::Server(Box::new(error)).into()),
                        None => Ok(None),
                    };
                }
                // The rows of a `COPY ... TO STDOUT`, which Prisme does not read.
                _ => {}
            }
        }
    }

    /// Keeps what the session reads of a statement that ended with the tag
    /// `tag`: its notices, and the relations to read again after a change
    /// of the catalog.
    fn end_of(&mut self, tag: Option<&str>) {
        *self.context.notices = self.wire.notices.clone();
        let verb = tag.and_then(|tag| tag.split(' ').next()).unwrap_or("");
        if CATALOG_CHANGES.contains(&verb) {
            self.context.relations.clear();
        }
    }

    /// Reads the next row, or `None` at the end of the result.
    pub(super) async fn next_row(&mut self) -> Result<Option<Vec<Cell>>, ConnectorError> {
        self.next_message().await
    }

    /// Outcome of the statement of verb `verb`, from its tag and its
    /// notices: to read once the rows are read.
    pub(super) fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        outcome::outcome(
            verb,
            self.tag.as_deref(),
            !self.columns.is_empty(),
            self.wire.notices.clone(),
        )
    }

    /// Gives up reading: a statement still running is cancelled, then its
    /// messages are read and dropped up to its end, so that the session
    /// becomes usable again; the error of the cancellation is ignored.
    pub(super) async fn discard(mut self) {
        if self.done || self.wire.is_broken() {
            return;
        }
        let key = self.wire.key;
        let target = self.context.lookup.target.clone();
        // A cancellation that arrives once the statement has ended finds the
        // connection waiting for the next one, and is ignored by the server.
        let _ = cancel(&target.settings, key).await;
        while !self.done && !self.wire.is_broken() {
            // The failure is the cancellation's, or the end of the connection.
            let _ = self.next_message().await;
        }
    }
}

/// Result of a statement being read.
pub(super) struct PostgresqlRows<'a> {
    /// Result being read.
    pub(super) stream: ResultStream<'a>,
}

impl<'a> Rows<'a> for PostgresqlRows<'a> {
    fn columns(&self) -> &[ColumnMeta] {
        &self.stream.columns
    }

    fn next_row(&mut self) -> BoxFuture<'_, Result<Option<Vec<Cell>>, ConnectorError>> {
        Box::pin(async move { self.stream.next_row().await })
    }

    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        self.stream.outcome(verb)
    }

    fn discard(self: Box<Self>) -> BoxFuture<'a, ()> {
        Box::pin(self.stream.discard())
    }
}
