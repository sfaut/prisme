//! Whether a result tab can run its query again (its refresh), and why not.
//!
//! A refresh runs the text of the tab again with a click, without the editor:
//! only a statement that reads and gives one result can be run again that
//! way. A write would run a second time, a setting of the session or the
//! control of a transaction would change the session again, and a statement
//! that runs others (a compound statement of MariaDB, an `EXECUTE IMMEDIATE`,
//! the `EXECUTE` of a statement prepared) can give several results, which no
//! longer match one tab each, and runs writes its text does not tell. The
//! rule reads the text only: the same query always gets the same answer,
//! before it runs as after.

use serde::Serialize;
use ts_rs::TS;

use crate::SessionDialect;
use crate::classify::{StatementKind, classify};
use crate::parse::parse_statements;

/// Why a result tab cannot run its query again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RefreshRefusal {
    /// The query writes, or may write: a write under its switches, a write
    /// that no switch allows, a statement of an XA transaction, or a text
    /// that cannot be parsed, whose nature is unknown.
    Write,
    /// The query sets the session or controls its transaction (`SET`,
    /// `BEGIN`, `COMMIT`).
    Session,
    /// The query runs other statements: a compound statement, an
    /// `EXECUTE IMMEDIATE`, an `EXECUTE` of a statement prepared.
    Block,
}

/// Why the result tab of the query `sql`, read in the dialect of its session,
/// cannot run it again; `None` when it can.
pub fn refresh_refusal(sql: &str, dialect: impl Into<SessionDialect>) -> Option<RefreshRefusal> {
    let session: SessionDialect = dialect.into();
    match classify(sql, session) {
        StatementKind::Read => {}
        StatementKind::Setting
        | StatementKind::Transaction
        | StatementKind::ReadWriteTransaction => return Some(RefreshRefusal::Session),
        StatementKind::Write(_)
        | StatementKind::Forbidden
        | StatementKind::XaTransaction
        | StatementKind::Output(_)
        | StatementKind::Unparsed => return Some(RefreshRefusal::Write),
    }
    let Ok(statements) = parse_statements(sql, session) else {
        return Some(RefreshRefusal::Write);
    };
    let rules = session.dialect.spec().rules;
    statements
        .iter()
        .any(|statement| rules.runs_other_statements(statement))
        .then_some(RefreshRefusal::Block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;

    #[test]
    fn lets_a_read_run_again() {
        for (sql, dialect) in [
            ("SELECT 1", Dialect::MySql),
            ("SHOW TABLES", Dialect::MariaDb),
            ("ANALYZE SELECT 1", Dialect::MariaDb),
            (
                "SET STATEMENT max_statement_time = 1 FOR SELECT 1",
                Dialect::MariaDb,
            ),
            ("TABLE t", Dialect::Postgresql),
            ("PRAGMA table_info(t)", Dialect::Sqlite),
            ("DESCRIBE t", Dialect::Duckdb),
        ] {
            assert_eq!(refresh_refusal(sql, dialect), None, "{sql}");
        }
    }

    #[test]
    fn refuses_a_write() {
        for (sql, dialect) in [
            ("UPDATE t SET a = 1", Dialect::MySql),
            ("CALL p()", Dialect::MariaDb),
            ("DO $$ BEGIN END $$", Dialect::Postgresql),
            ("XA START 'x'", Dialect::MySql),
            ("SELEC 1", Dialect::MySql),
        ] {
            assert_eq!(
                refresh_refusal(sql, dialect),
                Some(RefreshRefusal::Write),
                "{sql}"
            );
        }
    }

    #[test]
    fn refuses_a_setting_or_a_transaction() {
        for (sql, dialect) in [
            ("SET @a = 1", Dialect::MySql),
            ("SET search_path TO s", Dialect::Postgresql),
            ("BEGIN", Dialect::Postgresql),
            ("START TRANSACTION READ WRITE", Dialect::MariaDb),
            ("PREPARE s FROM 'SELECT 1'", Dialect::MySql),
        ] {
            assert_eq!(
                refresh_refusal(sql, dialect),
                Some(RefreshRefusal::Session),
                "{sql}"
            );
        }
    }

    #[test]
    fn refuses_a_statement_that_runs_others() {
        for (sql, dialect) in [
            ("BEGIN NOT ATOMIC SELECT 1; SELECT 2; END", Dialect::MariaDb),
            ("WHILE 0 DO SELECT 1; END WHILE", Dialect::MariaDb),
            ("EXECUTE IMMEDIATE 'SELECT 1'", Dialect::MariaDb),
            ("EXECUTE s", Dialect::MySql),
            ("EXECUTE s", Dialect::Postgresql),
            (
                "SET STATEMENT max_statement_time = 1 FOR EXECUTE IMMEDIATE 'SELECT 1'",
                Dialect::MariaDb,
            ),
        ] {
            assert_eq!(
                refresh_refusal(sql, dialect),
                Some(RefreshRefusal::Block),
                "{sql}"
            );
        }
    }
}
