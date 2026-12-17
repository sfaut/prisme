//! Statements of a MySQL or MariaDB session, read row by row (`execute`,
//! then `ResultStream`), never loading the whole result in memory; their
//! columns (`values`) and their outcome (`outcome`), read from the OK packet
//! that ends them. A statement that runs several queries (`CALL` of a
//! procedure, compound statement of MariaDB) gives a result for each of its
//! `SELECT`s, one after the other (`next_result`).

use futures_util::future::BoxFuture;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, QueryResult, TextProtocol};
use prisme_dialects::verb::StatementVerb;

use super::outcome;
use super::values::{self, CellForm, cell};
use crate::api::{ColumnMeta, ConnectorError, Rows};
use crate::columns::{Cell, ColumnTypeInfo};
use crate::outcome::StatementOutcome;

/// Result of a query being read, row by row.
pub(crate) struct ResultStream<'a> {
    /// Driver result, which keeps the connection borrowed until the end of the reading.
    result: QueryResult<'a, 'static, TextProtocol>,
    /// How the values of each column are written, read once from its metadata.
    forms: Vec<CellForm>,
}

/// Runs the query `sql` and returns its result, to read row by row. The
/// reader traces the statement once read (`sql_log::record`): only it knows
/// the transfer time and the end of the result.
pub(crate) async fn execute<'a>(
    connection: &'a mut Conn,
    sql: &'a str,
) -> Result<ResultStream<'a>, ConnectorError> {
    let result = connection.query_iter(sql).await?;
    let forms = result.columns_ref().iter().map(values::form).collect();
    Ok(ResultStream { result, forms })
}

impl ResultStream<'_> {
    /// Column names. Empty for a query that returns no rows.
    pub(crate) fn column_names(&self) -> Vec<String> {
        self.result
            .columns_ref()
            .iter()
            .map(|column| column.name_str().into_owned())
            .collect()
    }

    /// Type and origin of each column, from the result's metadata (see the
    /// `values` module).
    pub(crate) fn column_types(&self) -> Vec<ColumnTypeInfo> {
        self.result
            .columns_ref()
            .iter()
            .map(|column| ColumnTypeInfo {
                origin: values::origin(
                    &column.schema_str(),
                    &column.org_table_str(),
                    &column.org_name_str(),
                    column.flags(),
                ),
                ..values::describe(
                    column.column_type(),
                    column.flags(),
                    column.column_length(),
                    column.decimals(),
                    column.character_set(),
                )
            })
            .collect()
    }

    /// Reads the next row, or `None` at the end of the result.
    pub(crate) async fn next_row(&mut self) -> Result<Option<Vec<Cell>>, ConnectorError> {
        let Some(row) = self.result.next().await? else {
            return Ok(None);
        };
        let cells = row
            .unwrap_raw()
            .into_iter()
            .zip(&self.forms)
            .map(|(value, &form)| value.and_then(|value| cell(value, form)))
            .collect();
        Ok(Some(cells))
    }

    /// Moves to the next result, once every row of the current one is read:
    /// the driver, at the end of the rows, has already read the start of
    /// the next one. `false` if it has no columns: the OK packet that ends
    /// the statement, or the error of its next query, which the driver
    /// keeps for its next read.
    pub(crate) async fn next_result(&mut self) -> Result<bool, ConnectorError> {
        let columns = self.result.columns_ref();
        if columns.is_empty() {
            // Gives the error kept, or nothing at the end of the statement.
            self.result.next().await?;
            return Ok(false);
        }
        self.forms = columns.iter().map(values::form).collect();
        Ok(true)
    }

    /// Outcome of the statement of verb `verb`, in its neutral form, from
    /// the OK packet that ends it (`outcome` module): to read once the rows
    /// are read.
    pub(crate) fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        let info = self.result.info();
        let packet = outcome::OkPacket {
            affected: self.result.affected_rows(),
            last_insert_id: self.result.last_insert_id(),
            warnings: self.result.warnings(),
            info: &info,
        };
        outcome::outcome(verb, &packet)
    }

    /// Gives up reading: the remaining rows are read and dropped by the
    /// driver, so that the connection becomes usable again. After a
    /// `kill_query`, the server sends no more and the interruption error is
    /// ignored.
    pub(crate) async fn discard(self) {
        // The error expected here is the interruption's: nothing to do with it.
        let _ = self.result.drop_result().await;
    }
}

/// Columns of a result, from the metadata the server sent with it.
pub(super) fn columns_of(stream: &ResultStream<'_>) -> Vec<ColumnMeta> {
    stream
        .column_names()
        .into_iter()
        .zip(stream.column_types())
        .map(|(name, type_info)| ColumnMeta {
            name,
            right_aligned: type_info.family.is_right_aligned(),
            type_info,
        })
        .collect()
}

/// Result of a statement being read.
pub(super) struct MysqlRows<'a> {
    /// Result of the driver.
    pub(super) stream: ResultStream<'a>,
    /// Its columns, read once.
    pub(super) columns: Vec<ColumnMeta>,
}

impl<'a> Rows<'a> for MysqlRows<'a> {
    fn columns(&self) -> &[ColumnMeta] {
        &self.columns
    }

    fn next_row(&mut self) -> BoxFuture<'_, Result<Option<Vec<Cell>>, ConnectorError>> {
        Box::pin(async move { self.stream.next_row().await })
    }

    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        self.stream.outcome(verb)
    }

    fn next_result(&mut self) -> BoxFuture<'_, Result<bool, ConnectorError>> {
        Box::pin(async move {
            if !self.stream.next_result().await? {
                return Ok(false);
            }
            self.columns = columns_of(&self.stream);
            Ok(true)
        })
    }

    fn discard(self: Box<Self>) -> BoxFuture<'a, ()> {
        Box::pin(self.stream.discard())
    }
}
