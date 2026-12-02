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
//! (`docs/SQL-COMPARISON.md`, section 7).
//!
//! Workaround: `sqlparser` does not parse this syntax (`docs/DEVELOPER.md`, section "Workarounds").

use sqlparser::tokenizer::{Token, TokenWithSpan};

/// Tokens of a DuckDB text, rewritten into a form `sqlparser` parses.
pub(crate) fn rewrite(tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    let mut rewriting = Rewriting::new(tokens);
    rewriting.run();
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

/// Rewriting of a text, token after token.
struct Rewriting {
    /// The tokens of the text, rewritten in place.
    tokens: Vec<TokenWithSpan>,
    /// Indexes of the tokens that are not whitespace, in order.
    significant: Vec<usize>,
    /// Tokens dropped.
    dropped: Vec<bool>,
}

impl Rewriting {
    /// Rewriting of `tokens`, nothing changed yet.
    fn new(tokens: Vec<TokenWithSpan>) -> Self {
        let significant = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| !matches!(token.token, Token::Whitespace(_)))
            .map(|(index, _)| index)
            .collect();
        let dropped = vec![false; tokens.len()];
        Self {
            tokens,
            significant,
            dropped,
        }
    }

    /// The tokens left, rewritten.
    fn finish(self) -> Vec<TokenWithSpan> {
        self.tokens
            .into_iter()
            .zip(self.dropped)
            .filter(|(_, dropped)| !dropped)
            .map(|(token, _)| token)
            .collect()
    }

    /// The `k`th significant token, `Token::EOF` past the end.
    fn token(&self, k: usize) -> &Token {
        self.significant
            .get(k)
            .map_or(&Token::EOF, |&index| &self.tokens[index].token)
    }

    /// Is the `k`th significant token the unquoted word `word` (in any case)?
    fn word(&self, k: usize, word: &str) -> bool {
        matches!(self.token(k), Token::Word(w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(word))
    }

    /// Do the `k`th and the next significant tokens touch, without
    /// whitespace between them?
    fn touching(&self, k: usize) -> bool {
        matches!(
            (self.significant.get(k), self.significant.get(k + 1)),
            (Some(&a), Some(&b)) if b == a + 1
        )
    }

    /// Drops the significant tokens `from..to`.
    fn drop(&mut self, from: usize, to: usize) {
        for k in from..to.min(self.significant.len()) {
            self.dropped[self.significant[k]] = true;
        }
    }

    /// Replaces the `k`th significant token by `token`, at its place.
    fn replace(&mut self, k: usize, token: Token) {
        let index = self.significant[k];
        self.tokens[index].token = token;
    }

    /// Significant position after the parentheses opened at `k`, balanced;
    /// `k` itself if no parenthesis opens there.
    fn after_parentheses(&self, k: usize) -> usize {
        if *self.token(k) != Token::LParen {
            return k;
        }
        let mut depth = 0usize;
        let mut k = k;
        while k < self.significant.len() {
            match self.token(k) {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
            k += 1;
        }
        k
    }

    /// Significant position after the sample that starts at `k`:
    /// `10%`, `10 PERCENT`, `2 ROWS`, `reservoir(2 ROWS)`, then its method in
    /// parentheses `(bernoulli, 3)`, then `REPEATABLE (3)`.
    fn after_sample(&self, k: usize) -> usize {
        let mut k = k;
        match self.token(k) {
            Token::Number(..) => {
                k += 1;
                if *self.token(k) == Token::Mod || self.word(k, "PERCENT") || self.word(k, "ROWS") {
                    k += 1;
                }
            }
            Token::Word(_) if *self.token(k + 1) == Token::LParen => {
                k = self.after_parentheses(k + 1);
            }
            _ => return k,
        }
        k = self.after_parentheses(k);
        if self.word(k, "REPEATABLE") {
            k = self.after_parentheses(k + 1);
        }
        k
    }

    /// Rewrites the whole text.
    fn run(&mut self) {
        let mut open: Vec<Open> = Vec::new();
        let mut k = 0;
        while k < self.significant.len() {
            k = self.step(k, &mut open);
        }
    }

    /// Rewrites what starts at the `k`th significant token, and gives the
    /// position of the next one to read.
    fn step(&mut self, k: usize, open: &mut Vec<Open>) -> usize {
        match self.token(k).clone() {
            Token::LParen => open.push(Open::Paren),
            Token::LBracket => open.push(Open::Bracket {
                comprehension: false,
                source: false,
            }),
            Token::RParen | Token::RBracket => {
                open.pop();
            }
            Token::Mul if self.touching(k) && *self.token(k + 1) == Token::Mul => {
                self.replace(k, Token::Caret);
                self.drop(k + 1, k + 2);
                return k + 2;
            }
            Token::Sharp if self.touching(k) && matches!(self.token(k + 1), Token::Number(..)) => {
                self.drop(k, k + 1);
            }
            Token::Word(_) => return self.word_step(k, open),
            _ => {}
        }
        k + 1
    }

    /// Rewrites what starts at the word at the `k`th significant token.
    fn word_step(&mut self, k: usize, open: &mut [Open]) -> usize {
        if self.word(k, "ASOF") && (self.word(k + 1, "JOIN") || self.word(k + 1, "LEFT")) {
            self.drop(k, k + 1);
        } else if self.word(k, "POSITIONAL") && self.word(k + 1, "JOIN") {
            self.replace(k, Token::make_keyword("CROSS"));
        } else if self.word(k, "USING") && self.word(k + 1, "SAMPLE") {
            let end = self.after_sample(k + 2);
            self.drop(k, end);
            return end;
        } else if self.word(k, "TABLESAMPLE") {
            let end = self.after_sample(k + 1);
            self.drop(k, end);
            return end;
        } else if self.word(k, "LIMIT") && matches!(self.token(k + 1), Token::Number(..)) {
            if *self.token(k + 2) == Token::Mod || self.word(k + 2, "PERCENT") {
                self.drop(k + 2, k + 3);
            }
            return k + 2;
        } else if self.word(k, "GLOB") && *self.token(k + 1) != Token::LParen {
            self.replace(k, Token::make_keyword("LIKE"));
        } else if self.word(k, "AT")
            && *self.token(k + 1) == Token::LParen
            && (self.word(k + 2, "VERSION") || self.word(k + 2, "TIMESTAMP"))
            && *self.token(k + 3) == Token::RArrow
        {
            let end = self.after_parentheses(k + 1);
            self.drop(k, end);
            return end;
        } else if let Some(Open::Bracket {
            comprehension,
            source,
        }) = open.last_mut()
        {
            if self.word(k, "FOR") && !*comprehension {
                *comprehension = true;
                self.replace(k, Token::Comma);
            } else if *comprehension && !*source && self.word(k, "IN") {
                *source = true;
                self.replace(k, Token::Comma);
            } else if *comprehension && *source && self.word(k, "IF") {
                self.replace(k, Token::Comma);
            }
        }
        k + 1
    }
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
