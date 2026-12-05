//! Statements of a SQLite session, run on the thread of its connection: the
//! head of a result (its columns and its first row) comes back to the
//! reader at once, then the other rows through a bounded channel, which
//! holds the thread while the reader is behind. A reader that goes away
//! ends the reading; the statement is then reset, as SQLite allows at any
//! row.
//!
//! The first row is read before the head is sent: a statement fails at its
//! first step as at its preparation (a constraint, a read-only database),
//! and the type of a column without a declared type is that of its first
//! value (`values`). What it wrote is read once it ran (`outcome`).

use rusqlite::Connection;

use super::outcome::{Counters, Ending};
use super::values::{cells, classes, columns, describe};
use crate::blocking::{self, Head, HeadSender, Message, RowSender, Streamed};

/// Runs `sql` on `connection`: sends its head through `head`, then its
/// other rows and its end through `rows`. The server traces it, as it reads
/// it (`Session::execute`).
pub(super) fn run(
    connection: &Connection,
    sql: &str,
    head: HeadSender<Ending>,
    rows: RowSender<Ending>,
) {
    let counters = Counters::of(connection);
    let mut statement = match connection.prepare(sql) {
        Ok(statement) => statement,
        Err(error) => {
            let _ = head.send(Err(error.into()));
            return;
        }
    };
    let described = describe(connection, &statement);
    let mut result = statement.raw_query();
    let (first, classes) = match result.next() {
        Ok(row) => row.map(|row| (cells(row), classes(row))).unzip(),
        Err(error) => {
            let _ = head.send(Err(error.into()));
            return;
        }
    };
    let columns = columns(described, classes.as_deref());
    if first.is_none() {
        // A result without rows ended with its first step.
        drop(result);
        let _ = head.send(Ok(Head {
            columns,
            first,
            ending: Some(counters.ending(connection)),
        }));
        return;
    }
    let started = Head {
        columns,
        first,
        ending: None,
    };
    if head.send(Ok(started)).is_err() {
        return;
    }
    let message = match blocking::send_rows(&rows, || Ok(result.next()?.map(cells))) {
        // The reader went away: the statement is reset.
        Streamed::Abandoned => return,
        Streamed::Failed(error) => Message::Failed(error),
        Streamed::Ended => {
            drop(result);
            Message::End(counters.ending(connection))
        }
    };
    let _ = rows.blocking_send(message);
}

#[cfg(test)]
mod tests {
    use tokio::sync::{mpsc, oneshot};

    use prisme_dialects::verb::StatementVerb;

    use super::super::outcome::outcome;
    use super::*;
    use crate::api::ConnectorError;
    use crate::blocking::ROWS_AHEAD;
    use crate::columns::{Cell, ColumnOrigin, TypeFamily};
    use crate::outcome::{OutcomeCounts, StatementOutcome};

    /// Head, rows and end of a statement read by `read`.
    type Read = (Head<Ending>, Vec<Vec<Cell>>, Ending);

    /// Head and rows of `sql` on `connection`, run as a session runs it.
    fn read(connection: &Connection, sql: &str) -> Result<Read, ConnectorError> {
        let (head_sender, head) = oneshot::channel();
        let (rows_sender, mut rows) = mpsc::channel(ROWS_AHEAD);
        // The rows are read after the statement ran: enough room for them.
        run(connection, sql, head_sender, rows_sender);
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
    fn writes_the_values_as_prisme_shows_them() {
        let connection = Connection::open_in_memory().unwrap();
        let (head, rows, _) = read(
            &connection,
            "SELECT 1, 1e20, 0.1 + 0.2, 1.0, 1e-7, 'clé €', x'00FF', NULL, CAST(x'FF' AS TEXT)",
        )
        .unwrap();
        assert_eq!(
            rows,
            [[
                text("1"),
                text("100000000000000000000"),
                text("0.30000000000000004"),
                text("1"),
                text("0.0000001"),
                text("clé €"),
                text("0x00FF"),
                None,
                text("0xFF"),
            ]]
        );
        let families: Vec<TypeFamily> = head
            .columns
            .iter()
            .map(|column| column.type_info.family)
            .collect();
        assert_eq!(
            families[..8],
            [
                TypeFamily::Integer,
                TypeFamily::Float,
                TypeFamily::Float,
                TypeFamily::Float,
                TypeFamily::Float,
                TypeFamily::Text,
                TypeFamily::Binary,
                TypeFamily::Other,
            ]
        );
    }

    #[test]
    fn types_the_columns_by_their_declared_type_and_their_origin() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE t (id INTEGER PRIMARY KEY, label VARCHAR(20), price NUMERIC(10, 2),
                    at DATETIME, raw BLOB, ratio DOUBLE PRECISION, untyped);
                 INSERT INTO t VALUES (1, 'a', 2.5, '2026-11-23 10:00:00', x'01', 0.5, 'x')",
            )
            .unwrap();
        let (head, _, _) = read(&connection, "SELECT *, id + 1 AS next FROM t").unwrap();
        let types: Vec<(&str, TypeFamily, &str, bool)> = head
            .columns
            .iter()
            .map(|column| {
                (
                    column.name.as_str(),
                    column.type_info.family,
                    column.type_info.name.as_str(),
                    column.right_aligned,
                )
            })
            .collect();
        assert_eq!(
            types,
            [
                ("id", TypeFamily::Integer, "INTEGER", true),
                ("label", TypeFamily::Text, "VARCHAR(20)", false),
                ("price", TypeFamily::Decimal, "NUMERIC(10, 2)", true),
                ("at", TypeFamily::Datetime, "DATETIME", true),
                ("raw", TypeFamily::Binary, "BLOB", false),
                ("ratio", TypeFamily::Float, "DOUBLE PRECISION", true),
                // A column declared without a type has no declared type.
                ("untyped", TypeFamily::Text, "TEXT", false),
                ("next", TypeFamily::Integer, "INTEGER", true),
            ]
        );
        assert_eq!(
            head.columns[0].type_info.origin,
            Some(ColumnOrigin {
                schema: "main".to_string(),
                table: "t".to_string(),
                column: "id".to_string(),
                primary_key: true,
            })
        );
        assert!(
            head.columns[1]
                .type_info
                .origin
                .as_ref()
                .is_some_and(|origin| !origin.primary_key)
        );
        assert_eq!(head.columns[7].type_info.origin, None);
    }

    #[test]
    fn tells_what_a_write_did() {
        let connection = Connection::open_in_memory().unwrap();
        let ending = |sql: &str| read(&connection, sql).unwrap().2;
        ending("CREATE TABLE t (id INTEGER PRIMARY KEY, k TEXT UNIQUE, v INTEGER)");
        let inserted = ending("INSERT INTO t (k, v) VALUES ('a', 1), ('b', 2), ('c', 3)");
        assert_eq!(
            outcome(StatementVerb::Insert, inserted),
            StatementOutcome {
                affected: Some(3),
                counts: OutcomeCounts {
                    inserted: Some(3),
                    ..OutcomeCounts::default()
                },
                ..StatementOutcome::default()
            }
        );
        let one = outcome(
            StatementVerb::Insert,
            ending("INSERT INTO t (k) VALUES ('d')"),
        );
        assert_eq!(one.inserted_id.as_deref(), Some("4"));
        let updated = outcome(StatementVerb::Update, ending("UPDATE t SET v = v"));
        assert_eq!(updated.counts.matched, Some(4));
        // `changes()` still gives 4 after a statement that writes nothing.
        let created = outcome(StatementVerb::Schema, ending("CREATE TABLE u (a)"));
        assert_eq!(created.affected, None);
        let none = outcome(StatementVerb::Delete, ending("DELETE FROM t WHERE k = 'z'"));
        assert_eq!(none.affected, Some(0));
        let read_only = outcome(StatementVerb::Other, ending("SELECT 1"));
        assert_eq!(read_only.affected, None);
        let upsert = outcome(
            StatementVerb::Upsert,
            ending(
                "INSERT INTO t (k, v) VALUES ('a', 9), ('e', 5) ON CONFLICT (k) DO UPDATE SET v = excluded.v",
            ),
        );
        assert_eq!(upsert.affected, Some(2));
        assert_eq!(upsert.counts, OutcomeCounts::default());
    }

    #[test]
    fn fails_at_the_preparation_or_at_the_first_step() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("CREATE TABLE t (k TEXT UNIQUE); INSERT INTO t VALUES ('a')")
            .unwrap();
        for sql in ["SELECT * FROM missing", "INSERT INTO t VALUES ('a')"] {
            assert!(
                matches!(read(&connection, sql), Err(ConnectorError::Query(_))),
                "{sql}"
            );
        }
    }

    #[test]
    fn stops_when_the_reader_goes_away() {
        let connection = Connection::open_in_memory().unwrap();
        let (head_sender, head) = oneshot::channel();
        let (rows_sender, rows) = mpsc::channel(1);
        drop(rows);
        run(
            &connection,
            "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT x FROM c",
            head_sender,
            rows_sender,
        );
        let head = head.blocking_recv().unwrap().unwrap();
        assert_eq!(head.first, Some(vec![text("1")]));
    }
}
