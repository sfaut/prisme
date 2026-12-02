//! Statements of a MySQL or MariaDB session, read row by row (`execute`,
//! then `ResultStream`), never loading the whole result in memory; their
//! columns (`values`) and their outcome (`outcome`), read from the OK packet
//! that ends them.

use futures_util::future::BoxFuture;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, QueryResult, TextProtocol};
use prisme_dialects::verb::StatementVerb;

use super::failure::MysqlError;
use super::outcome;
use super::values::{self, cell, is_floating};
use crate::api::{ColumnMeta, ConnectorError, Rows};
use crate::columns::{Cell, ColumnTypeInfo};
use crate::number_text;
use crate::outcome::StatementOutcome;

/// Result of a query being read, row by row.
pub struct ResultStream<'a> {
    /// Driver result, which keeps the connection borrowed until the end of the reading.
    result: QueryResult<'a, 'static, TextProtocol>,
}

/// Runs the query `sql` and returns its result, to read row by row. The
/// reader traces the statement once read (`sql_log::record`): only it knows
/// the transfer time and the end of the result.
pub async fn execute<'a>(
    connection: &'a mut Conn,
    sql: &'a str,
) -> Result<ResultStream<'a>, MysqlError> {
    let result = connection.query_iter(sql).await?;
    Ok(ResultStream { result })
}

impl ResultStream<'_> {
    /// Column names. Empty for a query that returns no rows.
    pub fn column_names(&self) -> Vec<String> {
        self.result
            .columns_ref()
            .iter()
            .map(|column| column.name_str().into_owned())
            .collect()
    }

    /// Type and origin of each column, from the result's metadata (see the
    /// `values` module).
    pub fn column_types(&self) -> Vec<ColumnTypeInfo> {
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
    pub async fn next_row(&mut self) -> Result<Option<Vec<Cell>>, MysqlError> {
        let Some(row) = self.result.next().await? else {
            return Ok(None);
        };
        let columns = row.columns();
        let cells = row
            .unwrap_raw()
            .into_iter()
            .zip(columns.iter())
            .map(|(value, column)| {
                let text = value.and_then(cell);
                if is_floating(column.column_type()) {
                    text.map(|text| number_text::plain_decimal(&text).into_owned())
                } else {
                    text
                }
            })
            .collect();
        Ok(Some(cells))
    }

    /// Number of affected rows, for a write.
    pub fn affected_rows(&self) -> u64 {
        self.result.affected_rows()
    }

    /// Outcome of the statement of verb `verb`, in its neutral form, from
    /// the OK packet that ends it (`outcome` module): to read once the rows
    /// are read.
    pub fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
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
    pub async fn discard(self) {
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
        Box::pin(async move { Ok(self.stream.next_row().await?) })
    }

    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        self.stream.outcome(verb)
    }

    fn discard(self: Box<Self>) -> BoxFuture<'a, ()> {
        Box::pin(self.stream.discard())
    }
}
