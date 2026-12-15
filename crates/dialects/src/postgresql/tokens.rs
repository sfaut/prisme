//! Syntax of PostgreSQL that `sqlparser` (0.64) does not parse, rewritten on
//! the tokens into a form it parses, with the same reads and the same
//! writes, before the statement is parsed (`parse.rs`). The forms are those
//! measured on PostgreSQL 12 to 19 (`docs/SQL-COMPARISON.md`, section 8).
//!
//! In a query:
//!
//! - `TABLE t` where a query starts: `SELECT * FROM t`;
//! - `LIMIT ALL`: `LIMIT NULL`, the same for PostgreSQL, which `sqlparser`
//!   keeps in its tree as a limit written
//!   (<https://www.postgresql.org/docs/current/queries-limit.html>);
//! - `GROUP BY DISTINCT`, `GROUP BY ALL`: the `DISTINCT` or `ALL` is dropped;
//! - `FOR NO KEY UPDATE`: `FOR UPDATE`;
//! - `EXCLUDE {CURRENT ROW | GROUP | TIES | NO OTHERS}` of a window frame:
//!   dropped;
//! - `ROWS FROM (f(), g())`: the functions, `f(), g()`;
//! - `SEARCH {DEPTH | BREADTH} FIRST BY a, b SET c` of a recursive `WITH`:
//!   dropped;
//! - `AT LOCAL` after a time: dropped;
//! - `xmlelement(NAME a, ...)`, `xmlpi(NAME a, ...)`: the name is dropped.
//!
//! In a definition:
//!
//! - `CREATE RECURSIVE VIEW`: the `RECURSIVE` is dropped;
//! - `WITH [CASCADED | LOCAL] CHECK OPTION` of a view, `WITH [NO] DATA` at
//!   the end of a `CREATE ... AS`: dropped;
//! - `GENERATED ALWAYS AS (expression) VIRTUAL`: `STORED`;
//! - `LIKE t INCLUDING ALL` in a `CREATE TABLE`: the options are dropped;
//! - `[NOT] NULL` of a `CREATE DOMAIN`: dropped;
//! - `DROP INDEX CONCURRENTLY`: the `CONCURRENTLY` is dropped;
//! - `CREATE DATABASE name` and its options: the options are dropped;
//! - `[NOT] DEFERRABLE` among the modes of a transaction: dropped.
//!
//! Only the classification, the default limit and the syntax errors read
//! the tree that comes out; the query runs as the user wrote it.
//!
//! Workaround: `sqlparser` does not parse this syntax (`docs/DEVELOPER.md`, section "Workarounds").

use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::rewriting::Rewriting;

/// Tokens of a PostgreSQL text, rewritten into a form `sqlparser` parses.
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

/// Words of the options of `LIKE` in a `CREATE TABLE`
/// (<https://www.postgresql.org/docs/current/sql-createtable.html>).
const LIKE_OPTIONS: [&str; 10] = [
    "ALL",
    "COMMENTS",
    "COMPRESSION",
    "CONSTRAINTS",
    "DEFAULTS",
    "GENERATED",
    "IDENTITY",
    "INDEXES",
    "STATISTICS",
    "STORAGE",
];

/// Rewrites what starts at the `k`th significant token, in the statement
/// that starts at `start`, and gives the position of the next one to read.
fn step(rewriting: &mut Rewriting, start: usize, k: usize) -> usize {
    if rewriting.word(k, "TABLE") && starts_query(rewriting, start, k) {
        rewriting.replace(k, Token::make_keyword("SELECT"));
        rewriting.insert(k + 1, [Token::Mul, Token::make_keyword("FROM")]);
    } else if rewriting.word(k, "LIMIT") && rewriting.word(k + 1, "ALL") {
        rewriting.replace(k + 1, Token::make_keyword("NULL"));
        return k + 2;
    } else if rewriting.word(k, "GROUP")
        && rewriting.word(k + 1, "BY")
        && (rewriting.word(k + 2, "DISTINCT") || rewriting.word(k + 2, "ALL"))
    {
        rewriting.drop(k + 2, k + 3);
        return k + 3;
    } else if rewriting.word(k, "FOR")
        && rewriting.word(k + 1, "NO")
        && rewriting.word(k + 2, "KEY")
        && rewriting.word(k + 3, "UPDATE")
    {
        rewriting.drop(k + 1, k + 3);
        return k + 4;
    } else if rewriting.word(k, "EXCLUDE") {
        let end = if rewriting.word(k + 1, "CURRENT") && rewriting.word(k + 2, "ROW")
            || rewriting.word(k + 1, "NO") && rewriting.word(k + 2, "OTHERS")
        {
            k + 3
        } else if rewriting.word(k + 1, "GROUP") || rewriting.word(k + 1, "TIES") {
            k + 2
        } else {
            return k + 1;
        };
        rewriting.drop(k, end);
        return end;
    } else if rewriting.word(k, "ROWS")
        && rewriting.word(k + 1, "FROM")
        && *rewriting.token(k + 2) == Token::LParen
    {
        let end = rewriting.after_parentheses(k + 2);
        rewriting.drop(k, k + 3);
        rewriting.drop(end - 1, end);
        // The `FROM` of the query before it stays: `FROM f(), g()`.
        return k + 3;
    } else if rewriting.word(k, "SEARCH")
        && (rewriting.word(k + 1, "DEPTH") || rewriting.word(k + 1, "BREADTH"))
        && rewriting.word(k + 2, "FIRST")
        && rewriting.word(k + 3, "BY")
    {
        let end = after_search(rewriting, k + 4);
        rewriting.drop(k, end);
        return end;
    } else if rewriting.word(k, "AT") && rewriting.word(k + 1, "LOCAL") {
        rewriting.drop(k, k + 2);
        return k + 2;
    } else if (rewriting.word(k, "XMLELEMENT") || rewriting.word(k, "XMLPI"))
        && *rewriting.token(k + 1) == Token::LParen
        && rewriting.word(k + 2, "NAME")
    {
        let end = if *rewriting.token(k + 4) == Token::Comma {
            k + 5
        } else {
            k + 4
        };
        rewriting.drop(k + 2, end);
        return end;
    } else if k == start {
        statement_step(rewriting, k);
    } else if rewriting.word(k, "WITH") {
        with_step(rewriting, start, k);
    } else if rewriting.word(k, "GENERATED")
        && rewriting.word(k + 1, "ALWAYS")
        && rewriting.word(k + 2, "AS")
    {
        let end = rewriting.after_parentheses(k + 3);
        if rewriting.word(end, "VIRTUAL") {
            rewriting.replace(end, Token::make_keyword("STORED"));
        }
        return end;
    } else if (rewriting.word(k, "INCLUDING") || rewriting.word(k, "EXCLUDING"))
        && LIKE_OPTIONS
            .iter()
            .any(|option| rewriting.word(k + 1, option))
    {
        rewriting.drop(k, k + 2);
        return k + 2;
    } else if rewriting.word(k, "DEFERRABLE") && in_transaction_modes(rewriting, start) {
        let from = if rewriting.word(k - 1, "NOT") {
            k - 1
        } else {
            k
        };
        if from > start && *rewriting.token(from - 1) == Token::Comma {
            rewriting.drop(from - 1, k + 1);
        } else if *rewriting.token(k + 1) == Token::Comma {
            rewriting.drop(from, k + 2);
            return k + 2;
        } else {
            rewriting.drop(from, k + 1);
        }
    } else if rewriting.word(k, "NULL")
        && !rewriting.word(k - 1, "DEFAULT")
        && is_create_domain(rewriting, start)
        && depth(rewriting, start, k) == 0
    {
        let from = if rewriting.word(k - 1, "NOT") {
            k - 1
        } else {
            k
        };
        rewriting.drop(from, k + 1);
    }
    k + 1
}

/// Rewrites the first words of the statement at `k`.
fn statement_step(rewriting: &mut Rewriting, k: usize) {
    if rewriting.word(k, "DROP")
        && rewriting.word(k + 1, "INDEX")
        && rewriting.word(k + 2, "CONCURRENTLY")
    {
        rewriting.drop(k + 2, k + 3);
    } else if rewriting.word(k, "CREATE") {
        let mut n = k + 1;
        if rewriting.word(n, "OR") && rewriting.word(n + 1, "REPLACE") {
            n += 2;
        }
        if rewriting.word(n, "TEMP") || rewriting.word(n, "TEMPORARY") {
            n += 1;
        }
        if rewriting.word(n, "RECURSIVE") && rewriting.word(n + 1, "VIEW") {
            rewriting.drop(n, n + 1);
        } else if rewriting.word(k + 1, "DATABASE") {
            let end = statement_end(rewriting, k);
            rewriting.drop(k + 3, end);
        }
    }
}

/// Rewrites what starts at the `WITH` at `k`: the check option of a view,
/// `WITH [NO] DATA` at the end of a statement.
fn with_step(rewriting: &mut Rewriting, start: usize, k: usize) {
    let mut n = k + 1;
    if rewriting.word(n, "CASCADED") || rewriting.word(n, "LOCAL") {
        n += 1;
    }
    if rewriting.word(n, "CHECK") && rewriting.word(n + 1, "OPTION") {
        rewriting.drop(k, n + 2);
        return;
    }
    let data = if rewriting.word(k + 1, "NO") {
        k + 2
    } else {
        k + 1
    };
    if rewriting.word(data, "DATA") && statement_end(rewriting, start) == data + 1 {
        rewriting.drop(k, data + 1);
    }
}

/// Position after the `a, b SET c` of a `SEARCH ... FIRST BY` at `k`.
fn after_search(rewriting: &Rewriting, k: usize) -> usize {
    let mut k = k;
    while k < rewriting.len() && !rewriting.word(k, "SET") {
        k += 1;
    }
    k + 2
}

/// Does a query start at the `TABLE` at `k`: first word of the statement, or
/// after a parenthesis, a set operator, an `AS` or an `EXPLAIN`?
/// `LOCK TABLE`, `CREATE TABLE`, `TRUNCATE TABLE`... name a table.
fn starts_query(rewriting: &Rewriting, start: usize, k: usize) -> bool {
    if k == start {
        return true;
    }
    matches!(rewriting.token(k - 1), Token::LParen | Token::RParen)
        || [
            "UNION",
            "INTERSECT",
            "EXCEPT",
            "ALL",
            "DISTINCT",
            "AS",
            "EXPLAIN",
            "ANALYZE",
            "VERBOSE",
        ]
        .iter()
        .any(|word| rewriting.word(k - 1, word))
}

/// Does the statement at `start` set the modes of a transaction (`BEGIN`,
/// `START TRANSACTION`, `SET TRANSACTION`, `SET SESSION CHARACTERISTICS`)?
fn in_transaction_modes(rewriting: &Rewriting, start: usize) -> bool {
    let word = |n: usize, word: &str| rewriting.word(start + n, word);
    word(0, "BEGIN")
        || word(0, "START") && word(1, "TRANSACTION")
        || word(0, "SET")
            && (word(1, "TRANSACTION") || word(1, "SESSION") && word(2, "CHARACTERISTICS"))
}

/// Parentheses open at the `k`th significant token, from the statement at
/// `start`.
fn depth(rewriting: &Rewriting, start: usize, k: usize) -> usize {
    (start..k).fold(0, |depth, n| match rewriting.token(n) {
        Token::LParen => depth + 1,
        Token::RParen => depth.saturating_sub(1),
        _ => depth,
    })
}

/// Is the statement at `start` a `CREATE DOMAIN`?
fn is_create_domain(rewriting: &Rewriting, start: usize) -> bool {
    rewriting.word(start, "CREATE") && rewriting.word(start + 1, "DOMAIN")
}

/// Significant position of the end of the statement at `start`: its `;`, or
/// the end of the text.
fn statement_end(rewriting: &Rewriting, start: usize) -> usize {
    (start..rewriting.len())
        .find(|&n| *rewriting.token(n) == Token::SemiColon)
        .unwrap_or(rewriting.len())
}

#[cfg(test)]
mod tests {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::Tokenizer;

    use super::*;

    /// `sql` rewritten, as text, its whitespace folded to single spaces, and
    /// dropped inside the parentheses, where a dropped token leaves it.
    fn rewritten(sql: &str) -> String {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
        let text: String = rewrite(tokens)
            .iter()
            .map(|token| token.token.to_string())
            .collect();
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( ", "(")
            .replace(" )", ")")
    }

    #[test]
    fn rewrites_the_syntax_of_postgresql() {
        for (sql, expected) in [
            ("TABLE t", "SELECT * FROM t"),
            ("SELECT * FROM t LIMIT ALL", "SELECT * FROM t LIMIT NULL"),
            (
                "TABLE a UNION ALL TABLE b",
                "SELECT * FROM a UNION ALL SELECT * FROM b",
            ),
            (
                "WITH x AS (TABLE t) TABLE x",
                "WITH x AS (SELECT * FROM t) SELECT * FROM x",
            ),
            ("LOCK TABLE t", "LOCK TABLE t"),
            (
                "CREATE TABLE t (a int); TABLE t",
                "CREATE TABLE t (a int); SELECT * FROM t",
            ),
            (
                "SELECT a FROM t GROUP BY DISTINCT ROLLUP (a)",
                "SELECT a FROM t GROUP BY ROLLUP (a)",
            ),
            (
                "SELECT * FROM t FOR NO KEY UPDATE OF t",
                "SELECT * FROM t FOR UPDATE OF t",
            ),
            (
                "SELECT sum(a) OVER (ORDER BY a ROWS UNBOUNDED PRECEDING EXCLUDE CURRENT ROW) FROM t",
                "SELECT sum(a) OVER (ORDER BY a ROWS UNBOUNDED PRECEDING) FROM t",
            ),
            (
                "SELECT * FROM ROWS FROM (f(1), g(2)) WITH ORDINALITY",
                "SELECT * FROM f(1), g(2) WITH ORDINALITY",
            ),
            (
                "WITH RECURSIVE r(n) AS (SELECT 1) SEARCH DEPTH FIRST BY n SET o SELECT * FROM r",
                "WITH RECURSIVE r(n) AS (SELECT 1) SELECT * FROM r",
            ),
            ("SELECT now() AT LOCAL", "SELECT now()"),
            ("SELECT xmlelement(name a, 'x')", "SELECT xmlelement('x')"),
            (
                "CREATE RECURSIVE VIEW v (n) AS VALUES (1)",
                "CREATE VIEW v (n) AS VALUES (1)",
            ),
            (
                "CREATE VIEW v AS SELECT * FROM t WITH LOCAL CHECK OPTION",
                "CREATE VIEW v AS SELECT * FROM t",
            ),
            (
                "CREATE MATERIALIZED VIEW m AS SELECT * FROM t WITH NO DATA",
                "CREATE MATERIALIZED VIEW m AS SELECT * FROM t",
            ),
            (
                "CREATE TABLE x (a int, b int GENERATED ALWAYS AS (a * 2) VIRTUAL)",
                "CREATE TABLE x (a int, b int GENERATED ALWAYS AS (a * 2) STORED)",
            ),
            (
                "CREATE TABLE i (LIKE t INCLUDING ALL)",
                "CREATE TABLE i (LIKE t)",
            ),
            (
                "CREATE DOMAIN d AS int NOT NULL CHECK (VALUE > 0)",
                "CREATE DOMAIN d AS int CHECK (VALUE > 0)",
            ),
            (
                "CREATE DOMAIN d AS int DEFAULT NULL CHECK (VALUE IS NOT NULL)",
                "CREATE DOMAIN d AS int DEFAULT NULL CHECK (VALUE IS NOT NULL)",
            ),
            (
                "GRANT SELECT ON TABLE t TO r",
                "GRANT SELECT ON TABLE t TO r",
            ),
            (
                "INSERT INTO t (a) TABLE s",
                "INSERT INTO t (a) SELECT * FROM s",
            ),
            (
                "CREATE TABLE x (a int, EXCLUDE USING gist (a WITH =))",
                "CREATE TABLE x (a int, EXCLUDE USING gist (a WITH =))",
            ),
            ("DROP INDEX CONCURRENTLY i", "DROP INDEX i"),
            (
                "CREATE DATABASE d TEMPLATE template0 ENCODING 'UTF8'",
                "CREATE DATABASE d",
            ),
            (
                "BEGIN ISOLATION LEVEL SERIALIZABLE, READ ONLY, DEFERRABLE",
                "BEGIN ISOLATION LEVEL SERIALIZABLE, READ ONLY",
            ),
            (
                "SET TRANSACTION NOT DEFERRABLE, READ WRITE",
                "SET TRANSACTION READ WRITE",
            ),
        ] {
            assert_eq!(rewritten(sql), expected, "{sql}");
        }
    }
}
