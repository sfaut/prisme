//! Statements of a DuckDB session, run on the thread of its connection: the
//! head of a result (its columns and its first row) comes back to the
//! reader at once, then the other rows through a bounded channel, which
//! holds the thread while the reader is behind.
//!
//! A statement whose result is its count of rows changed, or nothing
//! (`ResultType::ChangedRows`, `Nothing`), runs to its end (`drain`) before
//! its head is sent. A statement that returns rows is read as a stream, one
//! data chunk after the other. When its reader goes away (limit of rows,
//! editor closed), a read is dropped, which aborts nothing; any other
//! statement is drained to its end, never dropped: DuckDB 2.0 aborts a
//! write given up before its end, and the transaction around it
//! (`docs/roadmaps/DUCKDB.md`, decision 36).

use duckdb_neo::connection::Connection;
use duckdb_neo::data_chunk::DataChunk;
use duckdb_neo::error::DuckDBError;
use duckdb_neo::logical_type::LogicalType;
use duckdb_neo::query_result::{QueryResult, ResultType, StatementType};
use duckdb_neo::{Parameters, Result};

use super::outcome::Ending;
use super::values::{Column, cells, columns, varchar};
use crate::api::{ConnectorError, ZonedText};
use crate::blocking::{self, Head, HeadSender, Message, RowSender, Streamed};
use crate::columns::Cell;

/// Runs `sql` on `connection`: sends its head through `head`, then its
/// other rows and its end through `rows`. The server traces it, as it reads
/// it (`Session::execute`).
pub(super) fn run(
    connection: &Connection,
    zoned_text: ZonedText,
    sql: &str,
    head: HeadSender<Ending>,
    rows: RowSender<Ending>,
) {
    let mut result = match connection.query(sql, Parameters::None) {
        Ok(result) => result,
        Err(error) => {
            let _ = head.send(Err(error.into()));
            return;
        }
    };
    let changed = match result.result_type() {
        Ok(ResultType::ChangedRows) => Some(true),
        Ok(ResultType::Nothing) => Some(false),
        Ok(_) => None,
        // An expanding statement tells its output once it ran a step.
        Err(error) if error.code == DuckDBError::InputMetadataDeferred => None,
        Err(error) => {
            let _ = head.send(Err(error.into()));
            return;
        }
    };
    if let Some(counted) = changed {
        let ending = result.drain().map(|count| Ending {
            changed: counted.then_some(count as u64),
        });
        let _ = head.send(
            ending
                .map(|ending| Head {
                    columns: Vec::new(),
                    first: None,
                    ending: Some(ending),
                })
                .map_err(ConnectorError::from),
        );
        return;
    }
    stream(connection, zoned_text, result, head, rows);
}

/// Sends the rows of `result`, a result of `connection`, as a stream, then
/// its end; drains a statement that is not a read when its reader goes
/// away.
fn stream<'a>(
    connection: &'a Connection,
    zoned_text: ZonedText,
    result: QueryResult<'a>,
    head: HeadSender<Ending>,
    rows: RowSender<Ending>,
) {
    let read = is_read(&result);
    let mut reader = Reader {
        connection,
        zoned_text,
        varchar: None,
        result,
        chunk: None,
        row: 0,
        columns: Vec::new(),
    };
    let first = match reader.first() {
        Ok(first) => first,
        Err(error) => {
            let _ = head.send(Err(error.into()));
            return;
        }
    };
    let columns = reader
        .columns
        .iter()
        .map(|column| column.meta.clone())
        .collect();
    let ended = first.is_none();
    let started = Head {
        columns,
        first,
        ending: ended.then(Ending::default),
    };
    if head.send(Ok(started)).is_err() {
        reader.give_up(read);
        return;
    }
    if ended {
        return;
    }
    let message = match blocking::send_rows(&rows, || Ok(reader.next()?)) {
        Streamed::Abandoned => {
            reader.give_up(read);
            return;
        }
        Streamed::Failed(error) => Message::Failed(error),
        Streamed::Ended => Message::End(Ending::default()),
    };
    let _ = rows.blocking_send(message);
}

/// Is the statement of `result` a read, which aborts nothing when it is
/// dropped before its end?
fn is_read(result: &QueryResult<'_>) -> bool {
    matches!(
        result.statement_type(),
        Ok(StatementType::Select | StatementType::Explain)
    )
}

/// Rows of a result, read one data chunk after the other.
struct Reader<'a> {
    /// Connection of the result, which casts the values in the time zone of
    /// the session.
    connection: &'a Connection,
    /// How the timestamps with time zone are written.
    zoned_text: ZonedText,
    /// `VARCHAR`, once a column is written in the time zone of the session.
    varchar: Option<LogicalType>,
    /// The result.
    result: QueryResult<'a>,
    /// Chunk being read.
    chunk: Option<DataChunk<'static>>,
    /// Next row of the chunk.
    row: usize,
    /// Columns of the result, read with its first chunk.
    columns: Vec<Column>,
}

impl Reader<'_> {
    /// Reads the first chunk, then the columns, then gives the first row:
    /// an expanding statement tells its columns once it ran.
    fn first(&mut self) -> Result<Option<Vec<Cell>>> {
        self.chunk = self.result.next_chunk()?;
        self.columns = columns(&self.result.schema()?, self.zoned_text)?;
        if self.columns.iter().any(Column::in_session) {
            self.varchar = Some(varchar(self.connection)?);
        }
        self.next()
    }

    /// Next row, `None` after the last one.
    fn next(&mut self) -> Result<Option<Vec<Cell>>> {
        loop {
            let Some(chunk) = &self.chunk else {
                return Ok(None);
            };
            if self.row < chunk.row_count()? {
                let session = self
                    .varchar
                    .as_ref()
                    .map(|varchar| (self.connection, varchar));
                let row = cells(chunk, &self.columns, self.row, session)?;
                self.row += 1;
                return Ok(Some(row));
            }
            self.chunk = self.result.next_chunk()?;
            self.row = 0;
        }
    }

    /// Ends the statement whose reader went away: a read is dropped, any
    /// other statement drained to its end (decision 36).
    fn give_up(mut self, read: bool) {
        if !read {
            let _ = self.result.drain();
        }
    }
}

#[cfg(test)]
mod tests {
    use duckdb_neo::environment::{Environment, StorageLocation};
    use prisme_dialects::verb::StatementVerb;
    use tokio::sync::{mpsc, oneshot};

    use super::super::outcome::outcome;
    use super::*;
    use crate::blocking::{Ending as _, ROWS_AHEAD};
    use crate::columns::TypeFamily;

    /// Head, rows and end of a statement read by `read`.
    type Read = (Head<Ending>, Vec<Vec<Cell>>, Ending);

    /// A connection to a database in memory of an instance of its own.
    fn connection() -> Connection {
        Environment::new()
            .unwrap()
            .open(StorageLocation::InMemory)
            .unwrap()
            .connect()
            .unwrap()
    }

    /// Head and rows of `sql` on `connection`, run as a session runs it.
    fn read(connection: &Connection, sql: &str) -> std::result::Result<Read, ConnectorError> {
        let (head_sender, head) = oneshot::channel();
        let (rows_sender, mut rows) = mpsc::channel(ROWS_AHEAD * 64);
        // The rows are read after the statement ran: enough room for them.
        run(
            connection,
            ZonedText::Session,
            sql,
            head_sender,
            rows_sender,
        );
        let head = head.blocking_recv().unwrap()?;
        let mut read: Vec<Vec<Cell>> = head.first.iter().cloned().collect();
        let mut ending = head.ending;
        while let Some(message) = rows.blocking_recv() {
            match message {
                Message::Row(row) => read.push(row),
                Message::End(end) => ending = Some(end),
                Message::Failed(error) => return Err(error),
            }
        }
        Ok((head, read, ending.unwrap()))
    }

    fn text(value: &str) -> Cell {
        Some(value.to_string())
    }

    #[test]
    fn writes_the_values_as_duckdb_writes_them() {
        let connection = connection();
        let (head, rows, _) = read(
            &connection,
            "SELECT 1, 1e20::DOUBLE, 0.1::DOUBLE + 0.2, 123.4500::DECIMAL(10, 4), 'clé €', '\\xFF'::BLOB, \
             NULL, true, [1, 2], {'a': 1}, 340282366920938463463374607431768211455::UHUGEINT, \
             '13:45:30+02:00'::TIMETZ, 42::VARIANT, CAST('00000111' AS BIT)",
        )
        .unwrap();
        assert_eq!(
            rows,
            [[
                text("1"),
                text("100000000000000000000"),
                text("0.30000000000000004"),
                text("123.4500"),
                text("clé €"),
                text("0xFF"),
                None,
                text("true"),
                text("[1, 2]"),
                text("{'a': 1}"),
                text("340282366920938463463374607431768211455"),
                text("13:45:30+02"),
                text("42"),
                text("00000111"),
            ]]
        );
        let types: Vec<(TypeFamily, &str, bool)> = head
            .columns
            .iter()
            .map(|column| {
                (
                    column.type_info.family,
                    column.type_info.name.as_str(),
                    column.right_aligned,
                )
            })
            .collect();
        assert_eq!(
            types,
            [
                (TypeFamily::Integer, "INTEGER", true),
                (TypeFamily::Float, "DOUBLE", true),
                (TypeFamily::Float, "DOUBLE", true),
                (TypeFamily::Decimal, "DECIMAL(10,4)", true),
                (TypeFamily::Text, "VARCHAR", false),
                (TypeFamily::Binary, "BLOB", false),
                (TypeFamily::Other, "\"NULL\"", false),
                (TypeFamily::Boolean, "BOOLEAN", false),
                (TypeFamily::List, "INTEGER[]", false),
                (TypeFamily::Struct, "STRUCT(a INTEGER)", false),
                (TypeFamily::Integer, "UHUGEINT", true),
                (TypeFamily::Time, "TIME WITH TIME ZONE", true),
                (TypeFamily::Variant, "VARIANT", false),
                (TypeFamily::Bit, "BIT", false),
            ]
        );
    }

    #[test]
    fn writes_a_timestamp_with_time_zone_as_the_session_asks() {
        let connection = connection();
        connection
            .execute("SET SESSION TimeZone = 'Europe/Paris'", Parameters::None)
            .unwrap();
        let sql = "SELECT TIMESTAMPTZ '2026-12-02 13:45:30+00', \
                   [TIMESTAMPTZ '2026-07-02 13:45:30+00'], TIMESTAMP '2026-12-02 13:45:30'";
        let (_, rows, _) = read(&connection, sql).unwrap();
        assert_eq!(
            rows,
            [[
                text("2026-12-02 14:45:30+01"),
                text("['2026-07-02 15:45:30+02']"),
                text("2026-12-02 13:45:30"),
            ]]
        );
        let (head_sender, head) = oneshot::channel();
        let (rows_sender, _rows) = mpsc::channel(ROWS_AHEAD);
        run(&connection, ZonedText::Utc, sql, head_sender, rows_sender);
        assert_eq!(
            head.blocking_recv().unwrap().ok().unwrap().first,
            Some(vec![
                text("2026-12-02 13:45:30+00"),
                text("['2026-07-02 13:45:30+00']"),
                text("2026-12-02 13:45:30"),
            ])
        );
    }

    #[test]
    fn reads_every_chunk_of_a_long_result() {
        let (head, rows, ending) = read(&connection(), "SELECT range FROM range(5000)").unwrap();
        assert_eq!(head.columns.len(), 1);
        assert_eq!(rows.len(), 5000);
        assert_eq!(rows[4999], [text("4999")]);
        assert_eq!(ending, Ending::default());
    }

    #[test]
    fn counts_the_rows_a_write_changed() {
        let connection = connection();
        let (head, rows, ending) = read(&connection, "CREATE TABLE t (a INTEGER)").unwrap();
        assert!(head.columns.is_empty() && rows.is_empty());
        assert_eq!(ending.changed, None);
        let (_, _, ending) = read(&connection, "INSERT INTO t VALUES (1), (2)").unwrap();
        assert_eq!(ending.changed, Some(2));
        assert_eq!(
            ending.outcome(StatementVerb::Insert),
            outcome(StatementVerb::Insert, ending)
        );
        let (head, rows, ending) = read(&connection, "UPDATE t SET a = a + 1 RETURNING a").unwrap();
        assert_eq!(head.columns[0].name, "a");
        assert_eq!(rows, [[text("2")], [text("3")]]);
        assert_eq!(ending.changed, None);
    }

    #[test]
    fn runs_a_write_to_its_end_when_its_reader_goes_away() {
        let connection = connection();
        connection
            .execute("CREATE TABLE kept (i BIGINT)", Parameters::None)
            .unwrap();
        for sql in [
            "BEGIN",
            "INSERT INTO kept SELECT range FROM range(100000) RETURNING i",
        ] {
            let (head_sender, head) = oneshot::channel();
            let (rows_sender, rows) = mpsc::channel(1);
            drop(rows);
            run(
                &connection,
                ZonedText::Session,
                sql,
                head_sender,
                rows_sender,
            );
            head.blocking_recv().unwrap().ok().unwrap();
        }
        // The transaction is still valid: the write ran to its end.
        let (_, rows, _) = read(&connection, "SELECT count(*) FROM kept").unwrap();
        assert_eq!(rows, [[text("100000")]]);
        read(&connection, "COMMIT").unwrap();
    }

    #[test]
    fn fails_with_the_error_of_the_engine() {
        let Err(ConnectorError::Query(cause)) = read(&connection(), "SELECT * FROM missing") else {
            panic!("an error of the query");
        };
        assert!(cause.to_string().contains("Catalog Error"), "{cause}");
    }
}
