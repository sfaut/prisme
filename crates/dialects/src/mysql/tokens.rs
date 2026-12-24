//! Syntax of MySQL and MariaDB that `sqlparser` (0.64) does not parse,
//! rewritten on the tokens into a form it parses, with the same reads and
//! the same writes, before the statement is parsed (`parse.rs`). The forms
//! are those of the commands measured on MySQL 8.0.11 and 26.10.0, and on
//! MariaDB 10.6.3 and 13.0.2 (`tests/fixtures/mysql/commands.sql`,
//! `tests/fixtures/mariadb/commands.sql`, `docs/reference/SQL-COMPARISON.md`,
//! section 3.23).
//!
//! In a query:
//!
//! - `TABLE t` where a query starts: `SELECT * FROM t`;
//! - `LOCK IN SHARE MODE`: `FOR SHARE`;
//! - `WAIT n` of a lock (`FOR UPDATE WAIT 5`, MariaDB): dropped, as in the
//!   statements that wait for a lock of metadata (`DROP TABLE t WAIT 5`,
//!   `TRUNCATE t WAIT 5`);
//! - `ROWS EXAMINED n` after a `LIMIT` (MariaDB): dropped;
//! - `FOR SYSTEM_TIME ...` after a table of a system-versioned table
//!   (MariaDB): dropped, up to the next clause;
//! - `PROCEDURE ANALYSE(...)` at the end of a query: dropped;
//! - `NEXT VALUE FOR s`, `PREVIOUS VALUE FOR s` (MariaDB): the name of the
//!   sequence, `s`; the sequence counts as read, as `nextval` of PostgreSQL;
//! - `COLUMN_GET(c, name AS type)` (MariaDB): its `AS type` is dropped.
//!
//! In the other statements:
//!
//! - `LOW_PRIORITY` and `QUICK` after `DELETE`, `LOW_PRIORITY` after
//!   `UPDATE`: dropped;
//! - the tables of an `UPDATE` separated by commas (`UPDATE t, u SET`):
//!   joined by `CROSS JOIN`, the same tables;
//! - `EXPLAIN EXTENDED`, `EXPLAIN PARTITIONS`: the word is dropped;
//! - `:=` among the assignments of a `SET`: `=`;
//! - `RENAME TABLE IF EXISTS`: the `IF EXISTS` is dropped;
//! - in a `CREATE TABLE`: the partitions (`PARTITION BY ...`), the
//!   `IGNORE` or `REPLACE` before its query, the system versioning
//!   (`WITH SYSTEM VERSIONING`, `WITHOUT SYSTEM VERSIONING`) and the periods
//!   (`PERIOD FOR p (s, e)`) of MariaDB are dropped; there and in an
//!   `ALTER TABLE`, the `PERSISTENT` of a generated column of MariaDB is
//!   `STORED`.
//!
//! Only the classification, the default limit and the syntax errors read
//! the tree that comes out; the query runs as the user wrote it.
//!
//! Workaround: `sqlparser` does not parse this syntax
//! (`docs/guides/DEVELOPER.md`, section "Workarounds").

use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::rewriting::Rewriting;

/// Tokens of a MySQL or MariaDB text, rewritten into a form `sqlparser`
/// parses.
pub(crate) fn rewrite(tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    let mut rewriting = Rewriting::new(tokens);
    let mut start = 0;
    let mut k = 0;
    while k < rewriting.len() {
        if *rewriting.token(k) == Token::SemiColon {
            start = k + 1;
            k += 1;
            continue;
        }
        k = step(&mut rewriting, start, k);
    }
    rewriting.finish()
}

/// Rewrites what starts at the `k`th significant token, in the statement
/// that starts at `start`, and gives the position of the next one to read.
fn step(rewriting: &mut Rewriting, start: usize, k: usize) -> usize {
    if k == start {
        return statement_step(rewriting, k);
    }
    if rewriting.word(k, "TABLE") && starts_query(rewriting, k) {
        rewriting.replace(k, Token::make_keyword("SELECT"));
        rewriting.insert(k + 1, [Token::Mul, Token::make_keyword("FROM")]);
    } else if rewriting.word(k, "LOCK")
        && rewriting.word(k + 1, "IN")
        && rewriting.word(k + 2, "SHARE")
        && rewriting.word(k + 3, "MODE")
    {
        rewriting.replace(k, Token::make_keyword("FOR"));
        rewriting.replace(k + 1, Token::make_keyword("SHARE"));
        rewriting.drop(k + 2, k + 4);
        return k + 4;
    } else if rewriting.word(k, "WAIT") && matches!(rewriting.token(k + 1), Token::Number(..)) {
        rewriting.drop(k, k + 2);
        return k + 2;
    } else if rewriting.word(k, "ROWS")
        && rewriting.word(k + 1, "EXAMINED")
        && matches!(rewriting.token(k + 2), Token::Number(..))
    {
        rewriting.drop(k, k + 3);
        return k + 3;
    } else if rewriting.word(k, "FOR") && rewriting.word(k + 1, "SYSTEM_TIME") {
        let end = after_system_time(rewriting, k + 2);
        rewriting.drop(k, end);
        return end;
    } else if rewriting.word(k, "PROCEDURE")
        && rewriting.word(k + 1, "ANALYSE")
        && *rewriting.token(k + 2) == Token::LParen
    {
        let end = rewriting.after_parentheses(k + 2);
        rewriting.drop(k, end);
        return end;
    } else if (rewriting.word(k, "NEXT") || rewriting.word(k, "PREVIOUS"))
        && rewriting.word(k + 1, "VALUE")
        && rewriting.word(k + 2, "FOR")
    {
        rewriting.drop(k, k + 3);
        return k + 3;
    } else if rewriting.word(k, "COLUMN_GET") && *rewriting.token(k + 1) == Token::LParen {
        let end = rewriting.after_parentheses(k + 1);
        if let Some(cast) = (k + 2..end.saturating_sub(1))
            .find(|&n| rewriting.word(n, "AS") && depth_between(rewriting, k + 2, n) == 0)
        {
            rewriting.drop(cast, end - 1);
        }
        return end;
    }
    k + 1
}

/// Rewrites the first words of the statement at `k`, and gives the
/// position of the next token to read.
fn statement_step(rewriting: &mut Rewriting, k: usize) -> usize {
    if rewriting.word(k, "TABLE") {
        rewriting.replace(k, Token::make_keyword("SELECT"));
        rewriting.insert(k + 1, [Token::Mul, Token::make_keyword("FROM")]);
        return k + 1;
    }
    if rewriting.word(k, "DELETE") {
        let mut n = k + 1;
        while rewriting.word(n, "LOW_PRIORITY")
            || rewriting.word(n, "QUICK")
            || rewriting.word(n, "IGNORE")
        {
            if !rewriting.word(n, "IGNORE") {
                rewriting.drop(n, n + 1);
            }
            n += 1;
        }
        return n;
    }
    if rewriting.word(k, "UPDATE") {
        if rewriting.word(k + 1, "LOW_PRIORITY") {
            rewriting.drop(k + 1, k + 2);
        }
        join_updated_tables(rewriting, k + 1);
        return k + 1;
    }
    if (rewriting.word(k, "EXPLAIN") || rewriting.word(k, "DESCRIBE") || rewriting.word(k, "DESC"))
        && (rewriting.word(k + 1, "EXTENDED") || rewriting.word(k + 1, "PARTITIONS"))
    {
        rewriting.drop(k + 1, k + 2);
        return k + 2;
    }
    if rewriting.word(k, "SET") {
        let mut depth = 0usize;
        let mut n = k + 1;
        while !matches!(rewriting.token(n), Token::SemiColon | Token::EOF) {
            match rewriting.token(n) {
                Token::LParen => depth += 1,
                Token::RParen => depth = depth.saturating_sub(1),
                Token::Assignment if depth == 0 => rewriting.replace(n, Token::Eq),
                _ => {}
            }
            n += 1;
        }
        return k + 1;
    }
    if rewriting.word(k, "CREATE") && creates_table(rewriting, k) {
        create_table(rewriting, k);
        return k + 1;
    }
    if rewriting.word(k, "ALTER") {
        stored_columns(rewriting, k);
        return k + 1;
    }
    if rewriting.word(k, "RENAME")
        && rewriting.word(k + 1, "TABLE")
        && rewriting.word(k + 2, "IF")
        && rewriting.word(k + 3, "EXISTS")
    {
        rewriting.drop(k + 2, k + 4);
        return k + 4;
    }
    k + 1
}

/// Does the `CREATE` at `k` create a table: `CREATE [OR REPLACE]
/// [TEMPORARY] TABLE`?
fn creates_table(rewriting: &Rewriting, k: usize) -> bool {
    let mut n = k + 1;
    if rewriting.word(n, "OR") && rewriting.word(n + 1, "REPLACE") {
        n += 2;
    }
    if rewriting.word(n, "TEMPORARY") {
        n += 1;
    }
    rewriting.word(n, "TABLE")
}

/// Words that start the query of a `CREATE TABLE`, after its partitions.
const TABLE_QUERY_WORDS: [&str; 7] = [
    "SELECT", "AS", "IGNORE", "REPLACE", "WITH", "TABLE", "VALUES",
];

/// Rewrites the clauses of MariaDB and the partitions of the `CREATE TABLE`
/// at `k`.
fn create_table(rewriting: &mut Rewriting, k: usize) {
    stored_columns(rewriting, k);
    let end = statement_end(rewriting, k);
    let mut depth = 0usize;
    let mut n = k + 1;
    while n < end {
        match rewriting.token(n) {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ if depth == 0 && rewriting.word(n, "PARTITION") && rewriting.word(n + 1, "BY") => {
                let query = (n + 2..end)
                    .scan(0usize, |depth, m| {
                        let at = *depth;
                        match rewriting.token(m) {
                            Token::LParen => *depth += 1,
                            Token::RParen => *depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        Some((m, at))
                    })
                    .find(|&(m, at)| {
                        at == 0 && TABLE_QUERY_WORDS.iter().any(|word| rewriting.word(m, word))
                    })
                    .map_or(end, |(m, _)| m);
                rewriting.drop(n, query);
                n = query;
                continue;
            }
            _ if depth == 0
                && (rewriting.word(n, "IGNORE") || rewriting.word(n, "REPLACE"))
                && (rewriting.word(n + 1, "SELECT")
                    || rewriting.word(n + 1, "AS")
                    || *rewriting.token(n + 1) == Token::LParen) =>
            {
                rewriting.drop(n, n + 1);
            }
            _ if (rewriting.word(n, "WITH") || rewriting.word(n, "WITHOUT"))
                && rewriting.word(n + 1, "SYSTEM")
                && rewriting.word(n + 2, "VERSIONING") =>
            {
                rewriting.drop(n, n + 3);
                n += 3;
                continue;
            }
            _ if depth == 1
                && *rewriting.token(n) == Token::Comma
                && rewriting.word(n + 1, "PERIOD")
                && rewriting.word(n + 2, "FOR") =>
            {
                let close = rewriting.after_parentheses(n + 4);
                rewriting.drop(n, close);
                n = close;
                continue;
            }
            _ => {}
        }
        n += 1;
    }
}

/// Rewrites the `PERSISTENT` of the generated columns of MariaDB, in the
/// statement at `k`, as `STORED`.
fn stored_columns(rewriting: &mut Rewriting, k: usize) {
    for n in k + 1..statement_end(rewriting, k) {
        if rewriting.word(n, "PERSISTENT") && *rewriting.token(n - 1) == Token::RParen {
            rewriting.replace(n, Token::make_keyword("STORED"));
        }
    }
}

/// Position of the `;` that ends the statement at `start`, or of the end.
fn statement_end(rewriting: &Rewriting, start: usize) -> usize {
    (start..rewriting.len())
        .find(|&n| *rewriting.token(n) == Token::SemiColon)
        .unwrap_or(rewriting.len())
}

/// Joins by `CROSS JOIN` the tables of an `UPDATE` that commas separate,
/// from `k` to its `SET`, outside parentheses.
fn join_updated_tables(rewriting: &mut Rewriting, k: usize) {
    let mut depth = 0usize;
    let mut n = k;
    while !matches!(rewriting.token(n), Token::SemiColon | Token::EOF) {
        match rewriting.token(n) {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Word(_) if depth == 0 && rewriting.word(n, "SET") => return,
            Token::Comma if depth == 0 => {
                rewriting.drop(n, n + 1);
                rewriting.insert(
                    n + 1,
                    [Token::make_keyword("CROSS"), Token::make_keyword("JOIN")],
                );
            }
            _ => {}
        }
        n += 1;
    }
}

/// Does a query start at the `k`th significant token, after the start of
/// the statement: after a parenthesis or an operator of sets?
fn starts_query(rewriting: &Rewriting, k: usize) -> bool {
    matches!(rewriting.token(k - 1), Token::LParen | Token::RParen)
        || ["UNION", "INTERSECT", "EXCEPT", "ALL", "DISTINCT"]
            .iter()
            .any(|word| rewriting.word(k - 1, word))
}

/// Words that end the period of a `FOR SYSTEM_TIME`: the clauses that can
/// follow a table.
const AFTER_SYSTEM_TIME: [&str; 22] = [
    "AS",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "LIMIT",
    "JOIN",
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "NATURAL",
    "STRAIGHT_JOIN",
    "ON",
    "USING",
    "UNION",
    "EXCEPT",
    "INTERSECT",
    "WINDOW",
    "FOR",
    "LOCK",
    "INTO",
];

/// Position after the period of a `FOR SYSTEM_TIME` that starts at `k`:
/// `ALL`, or `AS OF`, `BETWEEN`, `FROM` with their values, up to the next
/// clause, comma or closing parenthesis outside parentheses.
fn after_system_time(rewriting: &Rewriting, k: usize) -> usize {
    if rewriting.word(k, "ALL") {
        return k + 1;
    }
    // `AS OF` opens the period: its `AS` is no alias.
    let mut n = if rewriting.word(k, "AS") {
        k + 2
    } else {
        k + 1
    };
    let mut depth = 0usize;
    loop {
        match rewriting.token(n) {
            Token::EOF | Token::SemiColon => return n,
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => return n,
            Token::RParen => depth -= 1,
            Token::Comma if depth == 0 => return n,
            Token::Word(_)
                if depth == 0 && AFTER_SYSTEM_TIME.iter().any(|word| rewriting.word(n, word)) =>
            {
                return n;
            }
            _ => {}
        }
        n += 1;
    }
}

/// Depth of parentheses at `to`, counted from `from`.
fn depth_between(rewriting: &Rewriting, from: usize, to: usize) -> usize {
    (from..to).fold(0usize, |depth, n| match rewriting.token(n) {
        Token::LParen => depth + 1,
        Token::RParen => depth.saturating_sub(1),
        _ => depth,
    })
}

#[cfg(test)]
mod tests {
    use sqlparser::dialect::MySqlDialect;
    use sqlparser::tokenizer::Tokenizer;

    use super::*;

    /// `sql` rewritten, as text, its whitespace folded to single spaces.
    fn rewritten(sql: &str) -> String {
        let tokens = Tokenizer::new(&MySqlDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
        let text: String = rewrite(tokens)
            .iter()
            .map(|token| token.token.to_string())
            .collect();
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn rewrites_the_syntax_of_the_queries() {
        for (sql, expected) in [
            ("TABLE t ORDER BY a", "SELECT * FROM t ORDER BY a"),
            ("SELECT 1 UNION TABLE t", "SELECT 1 UNION SELECT * FROM t"),
            ("INSERT INTO t TABLE u", "INSERT INTO t TABLE u"),
            (
                "SELECT * FROM t LOCK IN SHARE MODE",
                "SELECT * FROM t FOR SHARE",
            ),
            (
                "SELECT * FROM t FOR UPDATE WAIT 5",
                "SELECT * FROM t FOR UPDATE",
            ),
            (
                "SELECT * FROM t LIMIT 10 ROWS EXAMINED 1000",
                "SELECT * FROM t LIMIT 10",
            ),
            (
                "SELECT * FROM t FOR SYSTEM_TIME AS OF TIMESTAMP '2026-01-01' AS x WHERE a = 1",
                "SELECT * FROM t AS x WHERE a = 1",
            ),
            (
                "SELECT * FROM t FOR SYSTEM_TIME BETWEEN (NOW() - INTERVAL 1 DAY) AND NOW(), u",
                "SELECT * FROM t , u",
            ),
            ("SELECT * FROM t FOR SYSTEM_TIME ALL", "SELECT * FROM t"),
            (
                "SELECT * FROM t PROCEDURE ANALYSE(10, 2000)",
                "SELECT * FROM t",
            ),
            (
                "SELECT NEXT VALUE FOR db.s, PREVIOUS VALUE FOR s",
                "SELECT db.s, s",
            ),
            (
                "SELECT COLUMN_GET(c, 'a' AS DECIMAL(10, 2))",
                "SELECT COLUMN_GET(c, 'a' )",
            ),
        ] {
            assert_eq!(rewritten(sql), expected, "{sql}");
        }
    }

    #[test]
    fn rewrites_the_syntax_of_the_other_statements() {
        for (sql, expected) in [
            (
                "DELETE LOW_PRIORITY QUICK IGNORE FROM t",
                "DELETE IGNORE FROM t",
            ),
            (
                "UPDATE LOW_PRIORITY IGNORE t SET a = 1",
                "UPDATE IGNORE t SET a = 1",
            ),
            (
                "UPDATE t, u SET t.a = (SELECT 1 FROM v, w)",
                "UPDATE t CROSS JOIN u SET t.a = (SELECT 1 FROM v, w)",
            ),
            ("EXPLAIN EXTENDED SELECT 1", "EXPLAIN SELECT 1"),
            ("SET @a := 1, @b = (@c := 2)", "SET @a = 1, @b = (@c := 2)"),
            ("RENAME TABLE IF EXISTS a TO b", "RENAME TABLE a TO b"),
            ("DROP TABLE t WAIT 5", "DROP TABLE t"),
            ("SELECT 1; TABLE t", "SELECT 1; SELECT * FROM t"),
            (
                "CREATE TABLE t (a INT) PARTITION BY RANGE (a) (PARTITION p VALUES LESS THAN (1)) IGNORE SELECT 1",
                "CREATE TABLE t (a INT) SELECT 1",
            ),
            (
                "CREATE OR REPLACE TABLE t (a INT, b INT AS (a) PERSISTENT, s DATE, e DATE, PERIOD FOR p (s, e)) WITH SYSTEM VERSIONING",
                "CREATE OR REPLACE TABLE t (a INT, b INT AS (a) STORED, s DATE, e DATE )",
            ),
            (
                "ALTER TABLE t ADD c INT AS (a) PERSISTENT",
                "ALTER TABLE t ADD c INT AS (a) STORED",
            ),
        ] {
            assert_eq!(rewritten(sql), expected, "{sql}");
        }
    }
}
