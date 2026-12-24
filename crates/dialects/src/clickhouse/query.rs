//! Clauses of a query of ClickHouse that Prisme needs: the limit written,
//! the place where one can be added, and the clauses that send its rows
//! elsewhere than to Prisme (`FORMAT`, `INTO OUTFILE`).
//!
//! ClickHouse reserves no word: `limit`, `format` or `offset` can name a
//! column. A word opens a clause when an expression ends right before it
//! (`ORDER BY offset LIMIT 5`: `offset` follows `BY`, a name; `LIMIT`
//! follows a name, a clause), and never inside parentheses, brackets or
//! braces.
//!
//! `LIMIT n BY a` keeps `n` rows per value of `a`: it is no limit of the
//! query, and a `LIMIT` can follow it. In a set operation, the clauses that
//! follow a `SELECT` are its own, the last one's too (measured,
//! `docs/reference/SQL-COMPARISON.md`, section 9): no `LIMIT` can be added for
//! the whole, whose reading stops by itself.

use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Location, Token};

use crate::classify::OutputClause;
use crate::words::{expected, word_is};

/// A query, by its clauses.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Query {
    /// Limit written at the end of the query, if any.
    pub limit: Option<WrittenLimit>,
    /// Where a `LIMIT` can be added: the end of the last token before the
    /// clauses that follow it (`OFFSET`, `SETTINGS`). `None` when none can:
    /// a set operation, a query in parentheses.
    pub limit_position: Option<Location>,
}

/// A limit written by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WrittenLimit {
    /// Number of rows, when it is a literal whole number.
    pub rows: Option<u64>,
}

/// Words after which an expression or a name starts: a word that follows
/// one is a name, never a clause.
const OPENING_WORDS: &[&str] = &[
    "SELECT",
    "DISTINCT",
    "FROM",
    "JOIN",
    "BY",
    "WHERE",
    "PREWHERE",
    "HAVING",
    "QUALIFY",
    "ON",
    "USING",
    "AND",
    "OR",
    "NOT",
    "IN",
    "LIKE",
    "ILIKE",
    "BETWEEN",
    "IS",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "AS",
    "INTERVAL",
    "GLOBAL",
    "DIV",
    "MOD",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "WITH",
];

/// Words that open a clause where an expression ends, and name something
/// elsewhere.
const CLAUSE_WORDS: &[&str] = &[
    "LIMIT", "OFFSET", "FETCH", "SAMPLE", "SETTINGS", "FORMAT", "INTO", "PARALLEL",
];

/// Reads the statement from the position of the parser to its end, or to the
/// `PARALLEL WITH` that follows it, brackets balanced, and tells its clauses,
/// with the one that sends its rows elsewhere than to Prisme, if any.
///
/// # Errors
///
/// Returns the error of an empty query, or of a bracket not balanced.
pub(crate) fn parse_query(
    parser: &mut Parser,
) -> Result<(Query, Option<OutputClause>), ParserError> {
    let mut scan = Scan {
        whole: parser.peek_token_ref().token != Token::LParen,
        ..Scan::default()
    };
    while !at_end(parser, scan.ends) {
        scan.token(parser)?;
    }
    if !scan.ends {
        return expected(parser, "an expression");
    }
    let end = parser.get_current_token().span.end;
    let query = Query {
        limit: scan.limit,
        limit_position: scan.whole.then(|| scan.position.unwrap_or(end)),
    };
    Ok((query, scan.output))
}

/// Skips the statement from the position of the parser to its end, as
/// `parse_query` does.
///
/// # Errors
///
/// Returns the error of a bracket not balanced.
pub(crate) fn skip_statement(parser: &mut Parser) -> Result<(), ParserError> {
    let mut scan = Scan {
        ends: true,
        ..Scan::default()
    };
    while !at_end(parser, scan.ends) {
        scan.token(parser)?;
    }
    Ok(())
}

/// Does the statement end at the position of the parser: at a `;`, at the
/// end of the text, or at a `PARALLEL WITH`, which another statement
/// follows? `ends`: does an expression end right before?
pub(crate) fn at_end(parser: &Parser, ends: bool) -> bool {
    matches!(parser.peek_token_ref().token, Token::SemiColon | Token::EOF)
        || (ends && word_is(parser, 0, "PARALLEL") && word_is(parser, 1, "WITH"))
}

/// Reading of a query, token after token.
#[derive(Default)]
struct Scan {
    /// Can a `LIMIT` be added for the whole query?
    whole: bool,
    /// Does an expression, or a name, end at the last token read?
    ends: bool,
    /// Limit read, that of a `LIMIT ... BY` until its `BY`.
    limit: Option<WrittenLimit>,
    /// End of the last token before the clauses that follow the `LIMIT`.
    position: Option<Location>,
    /// Clause that sends the rows elsewhere.
    output: Option<OutputClause>,
    /// Last word of the structure of the query.
    clause: String,
}

impl Scan {
    /// Reads the token at the position of the parser, or the whole brackets
    /// it opens.
    fn token(&mut self, parser: &mut Parser) -> Result<(), ParserError> {
        match &parser.peek_token_ref().token {
            Token::LParen | Token::LBracket | Token::LBrace => {
                skip_brackets(parser)?;
                self.ends = true;
                return Ok(());
            }
            Token::RParen | Token::RBracket | Token::RBrace => {
                return expected(parser, "end of statement");
            }
            Token::Word(word) if word.quote_style.is_none() => {
                let word = word.value.to_ascii_uppercase();
                self.word(parser, word);
            }
            token => self.ends = ends_expression(token),
        }
        parser.advance_token();
        Ok(())
    }

    /// Takes the unquoted word at the position of the parser into account.
    fn word(&mut self, parser: &Parser, word: String) {
        let named = matches!(parser.get_current_token().token, Token::Period)
            || word_before(parser, "AS")
            || (!self.ends && CLAUSE_WORDS.contains(&word.as_str()));
        if named || !(self.opens_clause(parser, &word) || OPENING_WORDS.contains(&word.as_str())) {
            self.ends = true;
            return;
        }
        self.ends = false;
        self.clause = word;
    }

    /// Reads the clause that `word` opens at the position of the parser;
    /// `false` when it opens none.
    fn opens_clause(&mut self, parser: &Parser, word: &str) -> bool {
        match word {
            // The clauses read so far were those of a `SELECT` of the set.
            "UNION" => self.set_operation(),
            "INTERSECT" | "EXCEPT" if set_operand(parser) => self.set_operation(),
            "LIMIT" => {
                self.limit = Some(WrittenLimit {
                    rows: literal_rows(parser),
                });
            }
            // `LIMIT n BY`: rows per value, no limit of the query.
            "BY" if matches!(self.clause.as_str(), "LIMIT" | "OFFSET") => self.limit = None,
            "FETCH" if word_is(parser, 1, "FIRST") || word_is(parser, 1, "NEXT") => {
                self.limit = Some(WrittenLimit {
                    rows: number(&parser.peek_nth_token_ref(2).token),
                });
            }
            // `SAMPLE 1 / 10 OFFSET 1 / 2`: the offset of the sample.
            "OFFSET" if self.clause != "SAMPLE" => {
                if self.limit.is_none() {
                    self.follow_limit(parser);
                }
            }
            "OFFSET" | "SAMPLE" => {}
            "SETTINGS" if assigns(parser) => self.follow_limit(parser),
            "FORMAT" if matches!(parser.peek_nth_token_ref(1).token, Token::Word(_)) => {
                self.follow_limit(parser);
                self.output = Some(OutputClause::Format);
            }
            "INTO" if word_is(parser, 1, "OUTFILE") => {
                self.follow_limit(parser);
                self.output = Some(OutputClause::IntoOutfile);
            }
            _ => return false,
        }
        true
    }

    /// A set operation: what precedes is one of its `SELECT`s.
    fn set_operation(&mut self) {
        self.whole = false;
        self.limit = None;
        self.position = None;
    }

    /// A clause that follows the `LIMIT` starts at the position of the parser.
    fn follow_limit(&mut self, parser: &Parser) {
        self.position
            .get_or_insert(parser.get_current_token().span.end);
    }
}

/// Is the last token read the unquoted word `expected`?
fn word_before(parser: &Parser, expected: &str) -> bool {
    matches!(&parser.get_current_token().token,
        Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

/// Does a query follow the `EXCEPT` or `INTERSECT` at the position of the
/// parser, rather than the columns of a `* EXCEPT (a, b)`?
fn set_operand(parser: &Parser) -> bool {
    let mut next = 1;
    while parser.peek_nth_token_ref(next).token == Token::LParen {
        next += 1;
    }
    ["SELECT", "WITH", "FROM"]
        .iter()
        .any(|word| word_is(parser, next, word))
        || (next == 1 && (word_is(parser, 1, "ALL") || word_is(parser, 1, "DISTINCT")))
}

/// Does a setting and its value follow the word at the position of the parser
/// (`SETTINGS max_threads = 1`)?
fn assigns(parser: &Parser) -> bool {
    matches!(parser.peek_nth_token_ref(1).token, Token::Word(_))
        && parser.peek_nth_token_ref(2).token == Token::Eq
}

/// Rows allowed by the `LIMIT` at the position of the parser (`LIMIT n`,
/// `LIMIT m, n`), when they are written as a whole number.
fn literal_rows(parser: &Parser) -> Option<u64> {
    let rank = if parser.peek_nth_token_ref(2).token == Token::Comma {
        3
    } else {
        1
    };
    let alone = matches!(
        parser.peek_nth_token_ref(rank + 1).token,
        Token::Word(_) | Token::SemiColon | Token::EOF
    );
    number(&parser.peek_nth_token_ref(rank).token).filter(|_| alone)
}

/// Value of a token that is a whole number.
fn number(token: &Token) -> Option<u64> {
    match token {
        Token::Number(text, _) => text.parse().ok(),
        _ => None,
    }
}

/// Can an expression end with the token, words and brackets apart? `*` does,
/// alone in a `SELECT *`; an operator or a separator does not.
fn ends_expression(token: &Token) -> bool {
    matches!(
        token,
        Token::Mul
            | Token::Word(_)
            | Token::Number(..)
            | Token::SingleQuotedString(_)
            | Token::DollarQuotedString(_)
            | Token::HexStringLiteral(_)
            | Token::SingleQuotedByteStringLiteral(_)
    )
}

/// Skips the brackets of any kind that open at the position of the parser,
/// balanced; a single token where none does.
pub(crate) fn skip_brackets(parser: &mut Parser) -> Result<(), ParserError> {
    let mut closing = Vec::new();
    loop {
        match &parser.peek_token_ref().token {
            Token::LParen => closing.push(Token::RParen),
            Token::LBracket => closing.push(Token::RBracket),
            Token::LBrace => closing.push(Token::RBrace),
            token @ (Token::RParen | Token::RBracket | Token::RBrace) => {
                if closing.last() != Some(token) {
                    return expected(parser, "a balanced bracket");
                }
                closing.pop();
            }
            Token::SemiColon | Token::EOF => return expected(parser, "a closing bracket"),
            _ => {}
        }
        parser.advance_token();
        if closing.is_empty() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;
    use crate::clickhouse::statements::ClickhouseStatement;
    use crate::parse::{Parsed, parse_statements};

    /// Clauses of the query `sql`.
    fn query(sql: &str) -> Query {
        match parse_statements(sql, Dialect::Clickhouse)
            .unwrap()
            .remove(0)
        {
            Parsed::Clickhouse(ClickhouseStatement::Query(query)) => query,
            other => panic!("{sql}: {other:?}"),
        }
    }

    #[test]
    fn reads_the_limit_written() {
        for (sql, rows) in [
            ("SELECT a FROM t LIMIT 5", Some(5)),
            (
                "SELECT a FROM t LIMIT 2, 5 SETTINGS max_threads = 1",
                Some(5),
            ),
            ("SELECT a FROM t LIMIT 5 OFFSET 2", Some(5)),
            ("SELECT a FROM t ORDER BY a LIMIT 5 WITH TIES", Some(5)),
            ("SELECT a FROM t FETCH FIRST 5 ROWS ONLY", Some(5)),
            ("SELECT a FROM t LIMIT 2 + 3", None),
            ("SELECT a FROM t LIMIT {n:UInt8}", None),
            ("SELECT a FROM t LIMIT 1 BY a LIMIT 5", Some(5)),
            (
                "SELECT a FROM t LIMIT 1 OFFSET 2 BY a LIMIT 5 OFFSET 1",
                Some(5),
            ),
            ("SELECT * LIMIT 5", Some(5)),
            ("SELECT a, offset FROM t ORDER BY offset LIMIT 5", Some(5)),
            ("SELECT 1 AS format LIMIT 5", Some(5)),
            ("SELECT a FROM t GROUP BY ALL LIMIT 5", Some(5)),
            ("SELECT 1 UNION ALL SELECT 2 LIMIT 5", Some(5)),
        ] {
            assert_eq!(query(sql).limit, Some(WrittenLimit { rows }), "{sql}");
        }
        for sql in [
            "SELECT a FROM t LIMIT 1 BY a",
            "SELECT limit FROM t WHERE limit > 2 AND limit < 5",
            "SELECT t.limit FROM t",
            "SELECT * FROM (SELECT 1 LIMIT 5)",
            "SELECT 1 LIMIT 5 UNION ALL SELECT 2",
        ] {
            assert_eq!(query(sql).limit, None, "{sql}");
        }
    }

    #[test]
    fn finds_the_clauses_that_send_the_rows_elsewhere() {
        for (sql, output) in [
            ("SELECT 1 FORMAT JSON", OutputClause::Format),
            (
                "SELECT * FROM t SETTINGS a = 1 FORMAT Null",
                OutputClause::Format,
            ),
            ("SELECT 1 INTO OUTFILE 'a.csv'", OutputClause::IntoOutfile),
        ] {
            let statements = parse_statements(sql, Dialect::Clickhouse).unwrap();
            assert_eq!(
                statements,
                [Parsed::Clickhouse(ClickhouseStatement::Output(output))],
                "{sql}"
            );
        }
        for sql in [
            "SELECT format FROM t",
            "SELECT format x FROM t",
            "SELECT a.format, format('{}', 1) FROM t",
            "SELECT 1 AS format",
            "SELECT * FROM format",
        ] {
            query(sql);
        }
    }
}
