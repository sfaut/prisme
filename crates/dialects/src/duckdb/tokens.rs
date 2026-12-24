//! Syntax of DuckDB inside a query that `sqlparser` (0.64) does not parse,
//! rewritten on the tokens into a form it parses, with the same reads and the
//! same writes, before the statement is parsed (`parse.rs`):
//!
//! - `ASOF JOIN`, `ASOF LEFT JOIN`: the `ASOF` is dropped, a join remains;
//! - `POSITIONAL JOIN`: a `CROSS JOIN`;
//! - `**` (power): `^`;
//! - `USING SAMPLE ...` of a query, `TABLESAMPLE ...` of a table: dropped;
//! - `LIMIT 10%`, `LIMIT 10 PERCENT`: `LIMIT 10`;
//! - `#1` (a column by its position): `1`;
//! - `GLOB` as an operator: `LIKE`;
//! - a list comprehension `[x * 2 FOR x IN list IF x > 0]`: the list of its
//!   expressions, `[x * 2, x, list, x > 0]`;
//! - `AT (VERSION => 3)`, `AT (TIMESTAMP => ...)` after a table: dropped.
//!
//! The rewritten tokens keep their place in the text: an error of the parser
//! still names its line and column. Only the classification, the default
//! limit and the syntax errors read the tree that comes out; the query runs
//! as the user wrote it. The forms are those measured on DuckDB 2.0.1
//! (`docs/reference/SQL-COMPARISON.md`, section 7).
//!
//! Workaround: `sqlparser` does not parse this syntax
//! (`docs/guides/DEVELOPER.md`, section "Workarounds").

use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::rewriting::Rewriting;

/// Tokens of a DuckDB text, rewritten into a form `sqlparser` parses.
pub(crate) fn rewrite(tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    let mut rewriting = Rewriting::new(tokens);
    run(&mut rewriting);
    rewriting.finish()
}

/// What can be open around a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A parenthesis.
    Paren,
    /// A square bracket; `comprehension` once its `FOR` was read.
    Bracket {
        /// Has its `FOR` been read: a list comprehension?
        comprehension: bool,
        /// Has the `IN` of its `FOR` been read?
        source: bool,
    },
}

/// Significant position after the sample that starts at `k`:
/// `10%`, `10 PERCENT`, `2 ROWS`, `reservoir(2 ROWS)`, then its method in
/// parentheses `(bernoulli, 3)`, then `REPEATABLE (3)`.
fn after_sample(rewriting: &Rewriting, k: usize) -> usize {
    let mut k = k;
    match rewriting.token(k) {
        Token::Number(..) => {
            k += 1;
            if *rewriting.token(k) == Token::Mod
                || rewriting.word(k, "PERCENT")
                || rewriting.word(k, "ROWS")
            {
                k += 1;
            }
        }
        Token::Word(_) if *rewriting.token(k + 1) == Token::LParen => {
            k = rewriting.after_parentheses(k + 1);
        }
        _ => return k,
    }
    k = rewriting.after_parentheses(k);
    if rewriting.word(k, "REPEATABLE") {
        k = rewriting.after_parentheses(k + 1);
    }
    k
}

/// Rewrites the whole text.
fn run(rewriting: &mut Rewriting) {
    let mut open: Vec<Open> = Vec::new();
    let mut k = 0;
    while k < rewriting.len() {
        k = step(rewriting, k, &mut open);
    }
}

/// Rewrites what starts at the `k`th significant token, and gives the
/// position of the next one to read.
fn step(rewriting: &mut Rewriting, k: usize, open: &mut Vec<Open>) -> usize {
    match rewriting.token(k).clone() {
        Token::LParen => open.push(Open::Paren),
        Token::LBracket => open.push(Open::Bracket {
            comprehension: false,
            source: false,
        }),
        Token::RParen | Token::RBracket => {
            open.pop();
        }
        Token::Mul if rewriting.touching(k) && *rewriting.token(k + 1) == Token::Mul => {
            rewriting.replace(k, Token::Caret);
            rewriting.drop(k + 1, k + 2);
            return k + 2;
        }
        Token::Sharp
            if rewriting.touching(k) && matches!(rewriting.token(k + 1), Token::Number(..)) =>
        {
            rewriting.drop(k, k + 1);
        }
        Token::Word(_) => return word_step(rewriting, k, open),
        _ => {}
    }
    k + 1
}

/// Rewrites what starts at the word at the `k`th significant token.
fn word_step(rewriting: &mut Rewriting, k: usize, open: &mut [Open]) -> usize {
    if rewriting.word(k, "ASOF") && (rewriting.word(k + 1, "JOIN") || rewriting.word(k + 1, "LEFT"))
    {
        rewriting.drop(k, k + 1);
    } else if rewriting.word(k, "POSITIONAL") && rewriting.word(k + 1, "JOIN") {
        rewriting.replace(k, Token::make_keyword("CROSS"));
    } else if rewriting.word(k, "USING") && rewriting.word(k + 1, "SAMPLE") {
        let end = after_sample(rewriting, k + 2);
        rewriting.drop(k, end);
        return end;
    } else if rewriting.word(k, "TABLESAMPLE") {
        let end = after_sample(rewriting, k + 1);
        rewriting.drop(k, end);
        return end;
    } else if rewriting.word(k, "LIMIT") && matches!(rewriting.token(k + 1), Token::Number(..)) {
        if *rewriting.token(k + 2) == Token::Mod || rewriting.word(k + 2, "PERCENT") {
            rewriting.drop(k + 2, k + 3);
        }
        return k + 2;
    } else if rewriting.word(k, "GLOB") && *rewriting.token(k + 1) != Token::LParen {
        rewriting.replace(k, Token::make_keyword("LIKE"));
    } else if rewriting.word(k, "AT")
        && *rewriting.token(k + 1) == Token::LParen
        && (rewriting.word(k + 2, "VERSION") || rewriting.word(k + 2, "TIMESTAMP"))
        && *rewriting.token(k + 3) == Token::RArrow
    {
        let end = rewriting.after_parentheses(k + 1);
        rewriting.drop(k, end);
        return end;
    } else if let Some(Open::Bracket {
        comprehension,
        source,
    }) = open.last_mut()
    {
        if rewriting.word(k, "FOR") && !*comprehension {
            *comprehension = true;
            rewriting.replace(k, Token::Comma);
        } else if *comprehension && !*source && rewriting.word(k, "IN") {
            *source = true;
            rewriting.replace(k, Token::Comma);
        } else if *comprehension && *source && rewriting.word(k, "IF") {
            rewriting.replace(k, Token::Comma);
        }
    }
    k + 1
}

#[cfg(test)]
mod tests {
    use sqlparser::dialect::DuckDbDialect;
    use sqlparser::parser::Parser;
    use sqlparser::tokenizer::Tokenizer;

    use super::*;

    /// `sql` rewritten, as text, its whitespace folded to single spaces.
    fn rewritten(sql: &str) -> String {
        let tokens = Tokenizer::new(&DuckDbDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
        let text: String = rewrite(tokens)
            .iter()
            .map(|token| token.token.to_string())
            .collect();
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn rewrites_the_syntax_of_duckdb() {
        for (sql, expected) in [
            (
                "SELECT * FROM t AS x ASOF JOIN u AS y ON x.a >= y.a",
                "SELECT * FROM t AS x JOIN u AS y ON x.a >= y.a",
            ),
            (
                "FROM t ASOF LEFT JOIN u USING (a)",
                "FROM t LEFT JOIN u USING (a)",
            ),
            (
                "FROM t AS x POSITIONAL JOIN u AS y",
                "FROM t AS x CROSS JOIN u AS y",
            ),
            ("SELECT 2 ** 3, 2 * 3", "SELECT 2 ^ 3, 2 * 3"),
            (
                "SELECT * FROM t WHERE a > 0 USING SAMPLE 50% (bernoulli, 3) LIMIT 1",
                "SELECT * FROM t WHERE a > 0 LIMIT 1",
            ),
            (
                "SELECT * FROM t USING SAMPLE reservoir(2 ROWS) REPEATABLE (1) ORDER BY a",
                "SELECT * FROM t ORDER BY a",
            ),
            (
                "SELECT * FROM t TABLESAMPLE 10 PERCENT JOIN u USING (a)",
                "SELECT * FROM t JOIN u USING (a)",
            ),
            ("SELECT * FROM t LIMIT 10%", "SELECT * FROM t LIMIT 10"),
            ("SELECT #1, #2 FROM t", "SELECT 1, 2 FROM t"),
            (
                "SELECT 'a' GLOB 'a*', glob('*.csv')",
                "SELECT 'a' LIKE 'a*', glob('*.csv')",
            ),
            (
                "SELECT [x * 2 FOR x IN [1, 2] IF x > 1]",
                "SELECT [x * 2 , x , [1, 2] , x > 1]",
            ),
            (
                "SELECT * FROM t AT (VERSION => 3) WHERE a IN (1)",
                "SELECT * FROM t WHERE a IN (1)",
            ),
            (
                "SELECT ts AT TIME ZONE 'UTC', [1, 2], a IN (1) FROM t",
                "SELECT ts AT TIME ZONE 'UTC', [1, 2], a IN (1) FROM t",
            ),
        ] {
            assert_eq!(rewritten(sql), expected, "{sql}");
        }
    }

    #[test]
    fn parses_what_it_rewrites() {
        for sql in [
            "SELECT * FROM t AS x ASOF JOIN u AS y ON x.a >= y.a",
            "SELECT 2 ** 3",
            "SELECT * FROM t WHERE a > 0 USING SAMPLE 50% (bernoulli, 3) LIMIT 1",
            "SELECT * FROM t TABLESAMPLE reservoir(2 ROWS)",
            "SELECT * FROM t LIMIT 10%",
            "SELECT #1 FROM t",
            "SELECT 1 WHERE 'a' GLOB 'a*'",
            "SELECT [x * 2 FOR x IN [1, 2] IF x > 1]",
            "SELECT * FROM t AT (VERSION => 3)",
            "FROM t AS x POSITIONAL JOIN u AS y",
        ] {
            let tokens = Tokenizer::new(&DuckDbDialect {}, sql)
                .tokenize_with_location()
                .unwrap();
            let parsed = Parser::new(&DuckDbDialect {})
                .with_tokens_with_locations(rewrite(tokens))
                .parse_statements();
            assert!(parsed.is_ok(), "{sql}: {parsed:?}");
        }
    }
}
