//! Default row limit (see `docs/roadmaps/V1.md`, section 2.3).
//!
//! If the user wrote no limit, Prisme adds `LIMIT N + 1`: it shows N rows,
//! and the extra row, if it arrives, reports a truncated result. A limit
//! written by the user goes through as is.
//!
//! The AST decides whether a limit is needed. The insertion then happens in
//! the original text, at a position computed on the tokens: the user's query
//! keeps its exact form (comments, case, spaces), which printing the AST back
//! would not guarantee. The `LIMIT` goes before a possible `FOR UPDATE` /
//! `FOR SHARE`, `LOCK IN SHARE MODE` or `PROCEDURE ANALYSE()` (MariaDB),
//! and never inside a trailing comment.
//!
//! SQLite refuses a `LIMIT` after a `VALUES`
//! (`docs/reference/SQL-COMPARISON.md`, section 6), DuckDB after a `DESCRIBE`,
//! a `SHOW`, a `SUMMARIZE`, a `CALL` or a `PRAGMA` (section 7), PostgreSQL
//! after a `SHOW`, an `EXPLAIN` or a `FETCH`: such a statement goes as is, and
//! reading stops by itself after the extra row. A `PIVOT` of DuckDB, a
//! statement of its own, takes a `LIMIT` at its end, as a query; so does a
//! `TABLE t` of PostgreSQL, whose `LIMIT ALL` is a limit written. In
//! ClickHouse, the `LIMIT` goes before `OFFSET` and `SETTINGS`, `LIMIT n BY` is
//! none, and a set operation, whose last `LIMIT` is that of its last `SELECT`
//! alone, goes as is (`clickhouse/query.rs`).

use sqlparser::ast::{Expr, LimitClause, SetExpr, Statement, Value};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::clickhouse::statements::ClickhouseStatement;
use crate::duckdb::statements::DuckdbStatement;
use crate::offsets::OffsetIndex;
use crate::parse::{Parsed, parse_statements, tokenize};
use crate::{Dialect, SessionDialect};

/// What Prisme did with the limit of a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitOutcome {
    /// No limit written: Prisme added `LIMIT max_rows + 1`.
    Added,
    /// The user wrote a limit (`LIMIT`, `FETCH FIRST`): it applies as is.
    UserLimit,
    /// The query returns no rows to limit (`SHOW`, `EXPLAIN`, write, DDL...).
    NotApplicable,
    /// No limit written, and the dialect takes none after the query
    /// (`VALUES` of SQLite): it goes through as is, and reading must stop by
    /// itself after `max_rows + 1` rows.
    Capped,
    /// The query could not be parsed: it goes through as is, and reading must
    /// stop by itself after `max_rows + 1` rows.
    Unparsed,
}

impl LimitOutcome {
    /// Is the result limited by Prisme to `max_rows + 1` rows, by the limit
    /// it added or by its reading?
    pub fn set_by_prisme(self) -> bool {
        self == Self::Added || self.stopped_by_reading()
    }

    /// Must reading stop by itself after `max_rows + 1` rows, the query
    /// going to the server without a limit?
    pub fn stopped_by_reading(self) -> bool {
        matches!(self, Self::Capped | Self::Unparsed)
    }
}

/// Query ready to run, with what was done with its limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitedQuery {
    /// Text to send to the server.
    pub sql: String,
    /// Handling applied to the limit.
    pub outcome: LimitOutcome,
}

/// Errors that prevent running the typed text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LimitError {
    /// The text contains no query.
    #[error("no query to run")]
    Empty,

    /// The text contains several queries: one at a time.
    #[error("{0} queries received: one query at a time")]
    MultipleStatements(usize),
}

/// Applies the default limit of `max_rows` rows to the query `sql`, read in
/// the lexical settings of the session.
pub fn apply_default_limit(
    sql: &str,
    dialect: impl Into<SessionDialect>,
    max_rows: u64,
) -> Result<LimitedQuery, LimitError> {
    let session: SessionDialect = dialect.into();
    let dialect = session.dialect;
    let unchanged = |outcome| LimitedQuery {
        sql: sql.to_string(),
        outcome,
    };

    let Ok(statements) = parse_statements(sql, session) else {
        return Ok(unchanged(LimitOutcome::Unparsed));
    };
    let locks = match statements.as_slice() {
        [] => return Err(LimitError::Empty),
        [Parsed::Sql(Statement::Query(query))] => {
            if query.limit_clause.is_some() || query.fetch.is_some() {
                return Ok(unchanged(LimitOutcome::UserLimit));
            }
            if !returns_rows(&query.body) {
                return Ok(unchanged(LimitOutcome::NotApplicable));
            }
            if !dialect.spec().values_take_limit && ends_with_values(&query.body) {
                return Ok(unchanged(LimitOutcome::Capped));
            }
            !query.locks.is_empty()
        }
        [Parsed::Clickhouse(ClickhouseStatement::Query(query))] => {
            return Ok(match query.limit_position {
                _ if query.limit.is_some() => unchanged(LimitOutcome::UserLimit),
                None => unchanged(LimitOutcome::Capped),
                Some(end) => match OffsetIndex::new(sql).offset(end) {
                    Some(position) => with_limit(sql, position, max_rows),
                    None => unchanged(LimitOutcome::Unparsed),
                },
            });
        }
        [Parsed::Duckdb(DuckdbStatement::Pivot { limit: true, .. })] => {
            return Ok(unchanged(LimitOutcome::UserLimit));
        }
        [Parsed::Duckdb(DuckdbStatement::Pivot { limit: false, .. })] => false,
        [statement] if dialect.spec().rules.rows_without_limit(statement) => {
            return Ok(unchanged(LimitOutcome::Capped));
        }
        [_] => return Ok(unchanged(LimitOutcome::NotApplicable)),
        _ => return Err(LimitError::MultipleStatements(statements.len())),
    };

    let Ok(tokens) = tokenize(sql, session) else {
        return Ok(unchanged(LimitOutcome::Unparsed));
    };
    let index = OffsetIndex::new(sql);
    let Some(position) = insertion_position(&index, &tokens, locks) else {
        return Ok(unchanged(LimitOutcome::Unparsed));
    };

    Ok(with_limit(sql, position, max_rows))
}

/// The query `sql` with the default limit inserted at the byte `position`.
fn with_limit(sql: &str, position: usize, max_rows: u64) -> LimitedQuery {
    LimitedQuery {
        sql: format!(
            "{} LIMIT {}{}",
            &sql[..position],
            max_rows + 1,
            &sql[position..]
        ),
        outcome: LimitOutcome::Added,
    }
}

/// Number of rows allowed by the limit written by the user (`LIMIT n`,
/// `LIMIT m, n`, `FETCH FIRST n ROWS`), when it is a literal number; `None`
/// without a written limit, for a computed limit or a percentage. The
/// interface uses it for the progress bar.
pub fn written_limit(sql: &str, dialect: impl Into<SessionDialect>) -> Option<u64> {
    let session: SessionDialect = dialect.into();
    if session.dialect == Dialect::Clickhouse {
        return match parse_statements(sql, session).ok()?.as_slice() {
            [Parsed::Clickhouse(ClickhouseStatement::Query(query))] => query.limit?.rows,
            _ => None,
        };
    }
    let statements = Parser::parse_sql(session.parser_dialect().as_ref(), sql).ok()?;
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    let expression = match (&query.limit_clause, &query.fetch) {
        (Some(LimitClause::LimitOffset { limit, .. }), _) => limit.as_ref()?,
        (Some(LimitClause::OffsetCommaLimit { limit, .. }), _) => limit,
        (None, Some(fetch)) if !fetch.percent => fetch.quantity.as_ref()?,
        _ => return None,
    };
    match expression {
        Expr::Value(value) => match &value.value {
            Value::Number(number, _) => number.parse().ok(),
            _ => None,
        },
        _ => None,
    }
}

/// Tells whether the body of a query returns rows to the client.
pub(crate) fn returns_rows(body: &SetExpr) -> bool {
    match body {
        // SELECT ... INTO writes into a table or variables: nothing to limit.
        SetExpr::Select(select) => select.into.is_none(),
        SetExpr::Query(query) => returns_rows(&query.body),
        SetExpr::SetOperation { .. } | SetExpr::Values(_) | SetExpr::Table(_) => true,
        // WITH ... INSERT / UPDATE / DELETE / MERGE.
        _ => false,
    }
}

/// Does the body of a query end with a `VALUES`, alone or last of a set
/// operation, where a `LIMIT` would follow it?
fn ends_with_values(body: &SetExpr) -> bool {
    match body {
        SetExpr::Values(_) => true,
        SetExpr::SetOperation { right, .. } => ends_with_values(right),
        _ => false,
    }
}

/// Computes the position, in bytes, where to insert ` LIMIT n` in `sql`.
///
/// It is the end of the last significant token (outside spaces, comments and
/// `;`), before the locking clause, which the tree has if `has_locks` is
/// true, or a `PROCEDURE`.
fn insertion_position(
    index: &OffsetIndex,
    tokens: &[TokenWithSpan],
    has_locks: bool,
) -> Option<usize> {
    // The `PROCEDURE` of MariaDB leaves no trace in the tree, rewritten
    // without it (`mysql/tokens.rs`): the tokens tell it.
    let boundary = match lock_clause_start(tokens) {
        Some(boundary) => boundary,
        None if has_locks => return None,
        None => tokens.len(),
    };
    let last = tokens[..boundary]
        .iter()
        .rev()
        .find(|token| !matches!(token.token, Token::Whitespace(_) | Token::SemiColon))?;
    index.offset(last.span.end)
}

/// Returns the index of the token that opens the locking clause
/// (`FOR UPDATE`, `FOR SHARE`, `FOR NO KEY UPDATE` and `FOR KEY SHARE` of
/// PostgreSQL, `LOCK IN SHARE MODE` of MySQL and MariaDB) or the
/// `PROCEDURE` of MariaDB, outside parentheses: the clauses that follow the
/// `LIMIT`.
fn lock_clause_start(tokens: &[TokenWithSpan]) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match &token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Word(word) if depth == 0 && word.keyword == Keyword::PROCEDURE => {
                return Some(index);
            }
            Token::Word(word)
                if depth == 0 && matches!(word.keyword, Keyword::FOR | Keyword::LOCK) =>
            {
                let next = tokens[index + 1..]
                    .iter()
                    .find(|token| !matches!(token.token, Token::Whitespace(_)));
                if let Some(TokenWithSpan {
                    token: Token::Word(next),
                    ..
                }) = next
                    && match word.keyword {
                        Keyword::FOR => matches!(
                            next.keyword,
                            Keyword::UPDATE | Keyword::SHARE | Keyword::NO | Keyword::KEY
                        ),
                        _ => next.keyword == Keyword::IN,
                    }
                {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_limits_set_by_prisme() {
        let outcomes = [
            LimitOutcome::Added,
            LimitOutcome::UserLimit,
            LimitOutcome::NotApplicable,
            LimitOutcome::Capped,
            LimitOutcome::Unparsed,
        ];
        let set: Vec<bool> = outcomes.iter().map(|o| o.set_by_prisme()).collect();
        let by_reading: Vec<bool> = outcomes.iter().map(|o| o.stopped_by_reading()).collect();
        assert_eq!(set, [true, false, false, true, true]);
        assert_eq!(by_reading, [false, false, false, true, true]);
    }

    /// Applies a limit of 1,000 rows in the MySQL dialect.
    fn limit(sql: &str) -> LimitedQuery {
        apply_default_limit(sql, Dialect::MySql, 1000).unwrap()
    }

    fn added(sql: &str) -> String {
        let query = limit(sql);
        assert_eq!(query.outcome, LimitOutcome::Added, "query: {sql}");
        query.sql
    }

    #[test]
    fn reads_the_limit_written_by_the_user() {
        let read = |sql| written_limit(sql, Dialect::MySql);
        assert_eq!(read("SELECT * FROM t LIMIT 50"), Some(50));
        assert_eq!(read("SELECT * FROM t LIMIT 10, 20"), Some(20));
        assert_eq!(read("SELECT * FROM t LIMIT 20 OFFSET 10"), Some(20));
        assert_eq!(read("SELECT * FROM t"), None);
        assert_eq!(read("SELECT * FROM t LIMIT @n"), None);
        assert_eq!(read("SHOW TABLES"), None);
    }

    #[test]
    fn adds_limit_to_plain_select() {
        assert_eq!(added("SELECT * FROM t"), "SELECT * FROM t LIMIT 1001");
        // Query generated by the navigator, quantifier written in full.
        assert_eq!(
            added("SELECT ALL * FROM `b`.`t`"),
            "SELECT ALL * FROM `b`.`t` LIMIT 1001"
        );
    }

    #[test]
    fn adds_limit_to_a_query_with_a_compound_time_unit() {
        assert_eq!(
            added("SELECT EXTRACT(YEAR_MONTH FROM d) FROM t"),
            "SELECT EXTRACT(YEAR_MONTH FROM d) FROM t LIMIT 1001"
        );
    }

    #[test]
    fn keeps_the_user_text_intact() {
        assert_eq!(
            added("select  a,\n  b -- columns\nfrom t\nwhere x = 'é;' ;"),
            "select  a,\n  b -- columns\nfrom t\nwhere x = 'é;' LIMIT 1001 ;"
        );
    }

    #[test]
    fn inserts_before_trailing_comments() {
        assert_eq!(added("SELECT 1 -- end"), "SELECT 1 LIMIT 1001 -- end");
        assert_eq!(
            added("SELECT 1 /* end */\n"),
            "SELECT 1 LIMIT 1001 /* end */\n"
        );
    }

    #[test]
    fn inserts_after_order_by_and_on_whole_union() {
        assert_eq!(
            added("SELECT a FROM t ORDER BY a DESC"),
            "SELECT a FROM t ORDER BY a DESC LIMIT 1001"
        );
        assert_eq!(
            added("SELECT a FROM t UNION SELECT a FROM u"),
            "SELECT a FROM t UNION SELECT a FROM u LIMIT 1001"
        );
    }

    #[test]
    fn handles_cte_and_subqueries() {
        assert_eq!(
            added("WITH x AS (SELECT 1 AS a LIMIT 5) SELECT * FROM x"),
            "WITH x AS (SELECT 1 AS a LIMIT 5) SELECT * FROM x LIMIT 1001"
        );
        assert_eq!(
            added("SELECT * FROM (SELECT a FROM t LIMIT 3) AS s"),
            "SELECT * FROM (SELECT a FROM t LIMIT 3) AS s LIMIT 1001"
        );
    }

    #[test]
    fn inserts_before_lock_clause() {
        assert_eq!(
            added("SELECT * FROM t WHERE id > 1 FOR UPDATE"),
            "SELECT * FROM t WHERE id > 1 LIMIT 1001 FOR UPDATE"
        );
        assert_eq!(
            added("SELECT * FROM t LOCK IN SHARE MODE"),
            "SELECT * FROM t LIMIT 1001 LOCK IN SHARE MODE"
        );
        assert_eq!(
            added("SELECT * FROM t PROCEDURE ANALYSE()"),
            "SELECT * FROM t LIMIT 1001 PROCEDURE ANALYSE()"
        );
        assert_eq!(
            added("SELECT * FROM t\nFOR SHARE NOWAIT;"),
            "SELECT * FROM t LIMIT 1001\nFOR SHARE NOWAIT;"
        );
    }

    #[test]
    fn handles_multibyte_characters_before_the_insertion_point() {
        assert_eq!(
            added("SELECT 'é€😀' AS `clé`\nFROM t"),
            "SELECT 'é€😀' AS `clé`\nFROM t LIMIT 1001"
        );
    }

    #[test]
    fn keeps_user_limits() {
        for sql in [
            "SELECT * FROM t LIMIT 10",
            "SELECT * FROM t LIMIT 5, 10",
            "SELECT * FROM t LIMIT 10 OFFSET 5",
            "SELECT * FROM t LIMIT 50000000",
            "(SELECT a FROM t) UNION (SELECT a FROM u) LIMIT 3",
        ] {
            assert_eq!(
                limit(sql),
                LimitedQuery {
                    sql: sql.to_string(),
                    outcome: LimitOutcome::UserLimit
                },
                "query: {sql}"
            );
        }
    }

    #[test]
    fn ignores_statements_without_rows() {
        for sql in [
            "SHOW TABLES",
            "EXPLAIN SELECT * FROM t",
            "UPDATE t SET a = 1",
            "DELETE FROM t",
            "INSERT INTO t SELECT * FROM u",
            "CREATE TABLE t (a INT)",
            "CALL p()",
        ] {
            assert_eq!(
                limit(sql).outcome,
                LimitOutcome::NotApplicable,
                "query: {sql}"
            );
            assert_eq!(limit(sql).sql, sql);
        }
    }

    #[test]
    fn limits_the_queries_of_sqlite() {
        // Each query limited runs on SQLite, and stops at the extra row.
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE t (a);
             WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 10)
             INSERT INTO t SELECT n FROM r;",
        )
        .unwrap();
        let count = |sql: &str| {
            let mut statement = db.prepare(sql).unwrap();
            statement.query_map([], |_| Ok(())).unwrap().count()
        };
        for sql in [
            "SELECT a FROM t",
            "select a from t order by a desc;",
            "SELECT a FROM t UNION SELECT a + 10 FROM t",
            "VALUES (1), (2) UNION SELECT a FROM t",
            "WITH r AS (SELECT a FROM t) SELECT * FROM r -- end",
            "SELECT a FROM t WHERE a IN (SELECT a FROM t LIMIT 5)",
            "SELECT [a] FROM t /* ; */",
        ] {
            let limited = apply_default_limit(sql, Dialect::Sqlite, 2).unwrap();
            assert_eq!(limited.outcome, LimitOutcome::Added, "query: {sql}");
            assert_eq!(count(&limited.sql), 3, "query: {}", limited.sql);
        }
        // `LIMIT -1` is a limit written: none.
        for (sql, rows) in [
            ("SELECT a FROM t LIMIT -1", 10),
            ("SELECT a FROM t LIMIT 2, 3", 3),
            ("SELECT a FROM t LIMIT 3 OFFSET 8", 2),
        ] {
            let limited = apply_default_limit(sql, Dialect::Sqlite, 2).unwrap();
            assert_eq!(limited.outcome, LimitOutcome::UserLimit, "query: {sql}");
            assert_eq!(count(&limited.sql), rows, "query: {sql}");
        }
        // SQLite takes no LIMIT after a VALUES: reading stops by itself.
        for sql in [
            "VALUES (1), (2), (3), (4)",
            "SELECT a FROM t UNION VALUES (2)",
        ] {
            let limited = apply_default_limit(sql, Dialect::Sqlite, 2).unwrap();
            assert_eq!(limited.outcome, LimitOutcome::Capped, "query: {sql}");
            assert_eq!(limited.sql, sql);
            assert!(
                db.prepare(&format!("{sql} LIMIT 3")).is_err(),
                "query: {sql}"
            );
        }
        assert_eq!(limit("VALUES ROW(1), ROW(2)").outcome, LimitOutcome::Added);
        assert_eq!(
            written_limit("SELECT a FROM t LIMIT -1", Dialect::Sqlite),
            None
        );
        assert_eq!(
            written_limit("SELECT a FROM t LIMIT 2, 3", Dialect::Sqlite),
            Some(3)
        );
        for sql in [
            "PRAGMA table_info(t)",
            "DELETE FROM t WHERE a > 8 RETURNING a",
            "EXPLAIN QUERY PLAN SELECT a FROM t",
        ] {
            let limited = apply_default_limit(sql, Dialect::Sqlite, 2).unwrap();
            assert_eq!(limited.outcome, LimitOutcome::NotApplicable, "query: {sql}");
        }
    }

    #[test]
    fn leaves_the_queries_into_a_file_or_variables_whole() {
        // A limit would cut the file written, or change the row read.
        for sql in [
            "SELECT * INTO OUTFILE '/tmp/t.csv' FROM t",
            "SELECT * FROM t INTO OUTFILE '/tmp/t.csv' FIELDS TERMINATED BY ','",
            "SELECT a INTO DUMPFILE '/tmp/a.bin' FROM t",
            "SELECT a INTO @v FROM t",
            "SELECT a FROM t INTO @v",
        ] {
            let limited = apply_default_limit(sql, Dialect::MySql, 2).unwrap();
            assert_eq!(limited.outcome, LimitOutcome::NotApplicable, "query: {sql}");
            assert_eq!(limited.sql, sql);
        }
    }

    #[test]
    fn limits_the_queries_of_duckdb() {
        let limit = |sql| apply_default_limit(sql, Dialect::Duckdb, 2).unwrap();
        for (sql, limited) in [
            ("FROM t", "FROM t LIMIT 3"),
            (
                "FROM t SELECT a WHERE a > 0;",
                "FROM t SELECT a WHERE a > 0 LIMIT 3;",
            ),
            ("VALUES (1), (2)", "VALUES (1), (2) LIMIT 3"),
            (
                "SELECT * FROM t USING SAMPLE 10%",
                "SELECT * FROM t USING SAMPLE 10% LIMIT 3",
            ),
            (
                "SELECT * FROM t TABLESAMPLE 50%",
                "SELECT * FROM t TABLESAMPLE 50% LIMIT 3",
            ),
            (
                "PIVOT t ON a USING sum(b) GROUP BY c",
                "PIVOT t ON a USING sum(b) GROUP BY c LIMIT 3",
            ),
            (
                "UNPIVOT t ON a, b INTO NAME n VALUE v",
                "UNPIVOT t ON a, b INTO NAME n VALUE v LIMIT 3",
            ),
        ] {
            let query = limit(sql);
            assert_eq!(query.outcome, LimitOutcome::Added, "{sql}");
            assert_eq!(query.sql, limited, "{sql}");
        }
        for sql in [
            "SELECT * FROM t LIMIT 10%",
            "SELECT * FROM t LIMIT 5",
            "PIVOT t ON a USING sum(b) LIMIT 1",
        ] {
            assert_eq!(limit(sql).outcome, LimitOutcome::UserLimit, "{sql}");
        }
        for sql in [
            "DESCRIBE t",
            "DESCRIBE SELECT 1",
            "SHOW TABLES",
            "SHOW ALL TABLES",
            "SUMMARIZE t",
            "SUMMARIZE SELECT * FROM t",
            "CALL duckdb_settings()",
            "PRAGMA table_info('t')",
            "EXPLAIN SELECT 1",
            "EXECUTE p",
        ] {
            let query = limit(sql);
            assert_eq!(query.outcome, LimitOutcome::Capped, "{sql}");
            assert_eq!(query.sql, sql);
        }
        for sql in ["INSERT INTO t VALUES (1)", "CHECKPOINT", "SET threads = 2"] {
            assert_eq!(limit(sql).outcome, LimitOutcome::NotApplicable, "{sql}");
        }
        // The same statements elsewhere keep their outcome.
        assert_eq!(
            apply_default_limit("SHOW TABLES", Dialect::MySql, 2)
                .unwrap()
                .outcome,
            LimitOutcome::NotApplicable
        );
    }

    #[test]
    fn limits_the_queries_of_postgresql() {
        let limit = |sql| apply_default_limit(sql, Dialect::Postgresql, 2).unwrap();
        for (sql, limited) in [
            ("SELECT * FROM t", "SELECT * FROM t LIMIT 3"),
            ("TABLE t", "TABLE t LIMIT 3"),
            ("TABLE t ORDER BY a", "TABLE t ORDER BY a LIMIT 3"),
            ("VALUES (1), (2)", "VALUES (1), (2) LIMIT 3"),
            (
                "SELECT * FROM t FOR NO KEY UPDATE",
                "SELECT * FROM t LIMIT 3 FOR NO KEY UPDATE",
            ),
            (
                "SELECT a FROM t GROUP BY DISTINCT a",
                "SELECT a FROM t GROUP BY DISTINCT a LIMIT 3",
            ),
        ] {
            let query = limit(sql);
            assert_eq!(query.outcome, LimitOutcome::Added, "{sql}");
            assert_eq!(query.sql, limited, "{sql}");
        }
        for sql in [
            "SELECT * FROM t LIMIT ALL",
            "SELECT * FROM t LIMIT 5",
            "SELECT * FROM t OFFSET 1 ROWS FETCH FIRST 2 ROWS ONLY",
            "SELECT * FROM t ORDER BY a FETCH FIRST 2 ROWS WITH TIES",
            "TABLE t LIMIT 1",
        ] {
            assert_eq!(limit(sql).outcome, LimitOutcome::UserLimit, "{sql}");
        }
        for sql in [
            "SHOW work_mem",
            "SHOW ALL",
            "EXPLAIN SELECT 1",
            "EXPLAIN (ANALYZE, FORMAT JSON) SELECT 1",
            "FETCH 10 FROM c",
            "FETCH ALL IN c",
        ] {
            let query = limit(sql);
            assert_eq!(query.outcome, LimitOutcome::Capped, "{sql}");
            assert_eq!(query.sql, sql);
        }
        for sql in [
            "INSERT INTO t VALUES (1)",
            "CHECKPOINT",
            "SET work_mem = '8MB'",
        ] {
            assert_eq!(limit(sql).outcome, LimitOutcome::NotApplicable, "{sql}");
        }
    }

    #[test]
    fn unparsable_query_passes_unchanged() {
        let sql = "SELECT * FROM t WHERE";
        let query = limit(sql);
        assert_eq!(query.outcome, LimitOutcome::Unparsed);
        assert_eq!(query.sql, sql);
    }

    #[test]
    fn rejects_empty_and_multiple_statements() {
        assert_eq!(
            apply_default_limit("  ; -- none", Dialect::MySql, 1000),
            Err(LimitError::Empty)
        );
        assert_eq!(
            apply_default_limit("SELECT 1; SELECT 2", Dialect::MySql, 1000),
            Err(LimitError::MultipleStatements(2))
        );
    }

    #[test]
    fn limits_the_queries_of_clickhouse() {
        let limit = |sql| apply_default_limit(sql, Dialect::Clickhouse, 2).unwrap();
        for (sql, limited) in [
            ("SELECT a FROM t", "SELECT a FROM t LIMIT 3"),
            ("SELECT a FROM t; -- end", "SELECT a FROM t LIMIT 3; -- end"),
            ("SELECT 1 // LIMIT 5", "SELECT 1 LIMIT 3 // LIMIT 5"),
            (
                "SELECT a FROM t LIMIT 1 BY a SETTINGS max_threads = 1",
                "SELECT a FROM t LIMIT 1 BY a LIMIT 3 SETTINGS max_threads = 1",
            ),
            (
                "SELECT é ? 1 : 2 FROM t ORDER BY a OFFSET 2",
                "SELECT é ? 1 : 2 FROM t ORDER BY a LIMIT 3 OFFSET 2",
            ),
            (
                "SELECT a FROM t SAMPLE 1 / 10 OFFSET 1 / 2 WHERE b",
                "SELECT a FROM t SAMPLE 1 / 10 OFFSET 1 / 2 WHERE b LIMIT 3",
            ),
            (
                "SELECT * EXCEPT (a) FROM t",
                "SELECT * EXCEPT (a) FROM t LIMIT 3",
            ),
            (
                "SELECT a, count() FROM t GROUP BY a WITH TOTALS",
                "SELECT a, count() FROM t GROUP BY a WITH TOTALS LIMIT 3",
            ),
        ] {
            let query = limit(sql);
            assert_eq!(query.sql, limited);
            assert_eq!(query.outcome, LimitOutcome::Added);
        }
        for (sql, outcome) in [
            ("SELECT a FROM t LIMIT 9", LimitOutcome::UserLimit),
            ("SELECT 1 UNION ALL SELECT 2", LimitOutcome::Capped),
            ("(SELECT 1)", LimitOutcome::Capped),
            ("SHOW TABLES", LimitOutcome::Capped),
            ("INSERT INTO t SELECT 1", LimitOutcome::NotApplicable),
        ] {
            assert_eq!(limit(sql).outcome, outcome, "{sql}");
            assert_eq!(limit(sql).sql, sql);
        }
        assert_eq!(
            written_limit("SELECT 1 LIMIT 2, 9", Dialect::Clickhouse),
            Some(9)
        );
        assert_eq!(
            written_limit("SELECT 1 LIMIT 9 BY 1", Dialect::Clickhouse),
            None
        );
    }
}
