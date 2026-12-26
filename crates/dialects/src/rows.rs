//! Whether a query returns rows, told from its text: a cell of a notebook
//! shows one result at most (`docs/roadmaps/NOTEBOOK.md`, decision 15), and a
//! second one is refused before anything runs.

use sqlparser::ast::Statement;

use crate::SessionDialect;
use crate::classify::{StatementKind, changes_database, classify};
use crate::parse::{Parsed, parse_statements};

/// Does the query `sql`, read in the dialect of its session, return rows: a
/// read (`SELECT`, `SHOW`, `EXPLAIN`...), or a write with a `RETURNING` or an
/// `OUTPUT` clause? A statement whose rows only its run tells (`CALL`, a
/// compound statement, a text Prisme cannot parse) counts for none.
pub fn returns_rows(sql: &str, dialect: impl Into<SessionDialect>) -> bool {
    let session: SessionDialect = dialect.into();
    match classify(sql, session) {
        // `USE` is a read without rows.
        StatementKind::Read => !changes_database(sql, session),
        StatementKind::Write(_) => {
            parse_statements(sql, session).is_ok_and(|statements| statements.iter().any(gives_rows))
        }
        _ => false,
    }
}

/// Does the write `statement` give rows back?
fn gives_rows(statement: &Parsed) -> bool {
    let Parsed::Sql(statement) = statement else {
        return false;
    };
    match statement {
        Statement::Insert(insert) => insert.returning.is_some() || insert.output.is_some(),
        Statement::Update(update) => update.returning.is_some() || update.output.is_some(),
        Statement::Delete(delete) => delete.returning.is_some() || delete.output.is_some(),
        Statement::Merge(merge) => merge.output.is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;

    #[test]
    fn a_read_returns_rows() {
        for (sql, dialect) in [
            ("SELECT 1", Dialect::MySql),
            ("SHOW TABLES", Dialect::MariaDb),
            ("EXPLAIN SELECT 1", Dialect::Postgresql),
            ("WITH a AS (SELECT 1) SELECT * FROM a", Dialect::Duckdb),
            ("SELECT count() FROM t", Dialect::Clickhouse),
            ("PRAGMA table_info(t)", Dialect::Sqlite),
        ] {
            assert!(returns_rows(sql, dialect), "{sql}");
        }
    }

    #[test]
    fn a_write_returns_rows_when_it_asks_for_them() {
        for (sql, dialect, expected) in [
            ("INSERT INTO t VALUES (1)", Dialect::Postgresql, false),
            (
                "INSERT INTO t VALUES (1) RETURNING id",
                Dialect::Postgresql,
                true,
            ),
            ("UPDATE t SET a = 1 RETURNING *", Dialect::Duckdb, true),
            ("DELETE FROM t RETURNING a", Dialect::MariaDb, true),
            ("DELETE FROM t", Dialect::MariaDb, false),
            ("CREATE TABLE t (a INT)", Dialect::MySql, false),
        ] {
            assert_eq!(returns_rows(sql, dialect), expected, "{sql}");
        }
    }

    #[test]
    fn the_rest_returns_none() {
        for (sql, dialect) in [
            ("USE shop", Dialect::MySql),
            ("SET @a = 1", Dialect::MySql),
            ("BEGIN", Dialect::Postgresql),
            ("CALL p()", Dialect::MySql),
            ("SELEC 1", Dialect::MySql),
        ] {
            assert!(!returns_rows(sql, dialect), "{sql}");
        }
    }
}
