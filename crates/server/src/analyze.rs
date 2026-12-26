//! Analysis of the editor's text, requested by the interface shortly after
//! each keystroke: splitting into queries, to highlight the one Ctrl+Enter
//! would run, and syntax errors, to underline them. It also tells how a query
//! can be appended to the text, for the navigator's generated queries. In a
//! cell of a notebook, which has one result, it underlines each further query
//! that returns rows (`docs/roadmaps/NOTEBOOK.md`, decision 15).
//!
//! The splitting is that of the query sessions (`splitter` crate): the
//! interface shows exactly the query that will be sent. Each query is then
//! parsed on its own (`prisme_dialects::syntax`). Positions are in UTF-16
//! units, like the editor's.

use crate::error_detail::ErrorDetail;
use prisme_connectors::api::SourceInfo;
use prisme_connectors::flavor::Flavor;
use prisme_dialects::rows::returns_rows;
use prisme_dialects::syntax::syntax_error;
use prisme_dialects::{DialectOptions, SessionDialect};
use prisme_splitter::{Statement, split, text_end};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Text to analyse.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct AnalyzeRequest {
    /// Whole text of the editor.
    pub sql: String,
    /// Flavor of the session's server, which sets the dialect of the analysis.
    pub flavor: Flavor,
    /// Lexical settings of the session (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`), read on the source
    /// when it opened.
    #[serde(flatten)]
    pub dialect_options: DialectOptions,
    /// Is the text that of a cell of a notebook, which has one result?
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub single_result: bool,
}

/// Result of the analysis.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct Analysis {
    /// Queries of the text, in order.
    pub statements: Vec<StatementSpan>,
    /// Syntax errors, and the further results of a cell: at most one per query.
    pub errors: Vec<SyntaxIssue>,
    /// End of the text, for a query appended to it.
    pub text_end: TextEnd,
}

/// What a query appended at the end of the text needs.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct TextEnd {
    /// Separator in force at the end of the text: `;`, or that of the last
    /// `DELIMITER` command.
    pub delimiter: String,
    /// Where the separator of the last query is missing, in UTF-16 units:
    /// right after its last significant character. `null` if the text ends
    /// with no open query.
    pub open_end: Option<usize>,
}

/// Syntax error to underline in the editor.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct SyntaxIssue {
    /// Start of the underlined passage, in UTF-16 units.
    pub start: usize,
    /// End of the underlined passage, in UTF-16 units.
    pub end: usize,
    /// Message shown on hover, in English.
    pub message: String,
    /// What the SQL parser says, for the interface to introduce it.
    pub detail: ErrorDetail,
}

/// Location of a query in the text, in UTF-16 units.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct StatementSpan {
    /// First significant character of the query.
    pub start: usize,
    /// End of the query, separator included.
    pub end: usize,
}

/// Dialect of the texts of a session: that of its flavor, with the lexical
/// settings read on the source when it opened (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`).
pub(crate) fn session_dialect(info: &SourceInfo) -> SessionDialect {
    SessionDialect {
        dialect: info.flavor.dialect(),
        options: info.dialect_options,
    }
}

/// Analyses the editor's text.
pub(crate) fn analyze(request: &AnalyzeRequest) -> Analysis {
    let dialect = SessionDialect {
        dialect: request.flavor.dialect(),
        options: request.dialect_options,
    };
    let rules = &dialect.lexical_rules();
    let statements = split(&request.sql, rules);
    Analysis {
        errors: statements
            .iter()
            .filter_map(|statement| issue(statement, dialect))
            .chain(
                further_results(&statements, dialect)
                    .take_while(|_| request.single_result)
                    .map(further_result),
            )
            .collect(),
        statements: statements
            .iter()
            .map(|statement| StatementSpan {
                start: statement.start,
                end: statement.end,
            })
            .collect(),
        text_end: {
            let end = text_end(&request.sql, rules);
            TextEnd {
                delimiter: end.delimiter,
                open_end: end.open_end,
            }
        },
    }
}

/// Queries of `statements` that return rows beyond the first one: a cell of a
/// notebook, which has one result, refuses them before anything runs.
pub(crate) fn further_results(
    statements: &[Statement],
    dialect: SessionDialect,
) -> impl Iterator<Item = &Statement> {
    statements
        .iter()
        .filter(move |statement| returns_rows(&statement.sql, dialect))
        .skip(1)
}

/// Issue of a further result, on its whole query.
fn further_result(statement: &Statement) -> SyntaxIssue {
    SyntaxIssue {
        start: statement.start,
        end: statement.end,
        message: ErrorDetail::SecondResult.to_string(),
        detail: ErrorDetail::SecondResult,
    }
}

/// Syntax error of a query, placed in the editor's text.
///
/// The underlined passage is the word that starts at the error's position;
/// without a known position (unexpected end of query), the last character of
/// the query.
fn issue(statement: &Statement, dialect: SessionDialect) -> Option<SyntaxIssue> {
    let error = syntax_error(&statement.sql, dialect)?;
    let (start, end) = locate(&statement.sql, error.line, error.column)
        .unwrap_or_else(|| last_character(&statement.sql));
    Some(SyntaxIssue {
        start: statement.start + start,
        end: statement.start + end,
        message: format!("Query not understood by Prisme: {}", error.message),
        detail: ErrorDetail::QueryNotUnderstood {
            cause: error.message,
        },
    })
}

/// Passage of the word that starts at line `line`, column `column` (in
/// characters, from 1): start and end in UTF-16 units, from the start of
/// `sql`. `None` if the position is unknown or outside the text.
fn locate(sql: &str, line: usize, column: usize) -> Option<(usize, usize)> {
    let (mut current_line, mut current_column, mut offset) = (1, 1, 0);
    let mut chars = sql.chars().peekable();
    while let Some(&character) = chars.peek() {
        if (current_line, current_column) == (line, column) {
            let word: usize = chars
                .take_while(|character| !character.is_whitespace())
                .map(char::len_utf16)
                .sum();
            return Some((offset, offset + word.max(1)));
        }
        if character == '\n' {
            (current_line, current_column) = (current_line + 1, 1);
        } else {
            current_column += 1;
        }
        offset += character.len_utf16();
        chars.next();
    }
    None
}

/// Passage of the last character of `sql`, in UTF-16 units (empty if `sql` is empty).
fn last_character(sql: &str) -> (usize, usize) {
    let end: usize = sql.encode_utf16().count();
    let width = sql.chars().last().map_or(0, char::len_utf16);
    (end - width, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_place_of_each_statement() {
        let request = AnalyzeRequest {
            sql: "SELECT 1;\n-- é\nSELECT 2".to_string(),
            flavor: Flavor::MariaDb,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        assert_eq!(
            analyze(&request).statements,
            vec![
                StatementSpan { start: 0, end: 9 },
                StatementSpan { start: 15, end: 23 },
            ]
        );
    }

    #[test]
    fn tells_where_the_last_statement_lacks_its_separator() {
        let request = AnalyzeRequest {
            sql: "SELECT 1;\nSELECT 2 # note".to_string(),
            flavor: Flavor::MySql,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        assert_eq!(
            analyze(&request).text_end,
            TextEnd {
                delimiter: ";".to_string(),
                open_end: Some(18),
            }
        );
    }

    #[test]
    fn underlines_the_word_at_the_error() {
        // "é" counts for one UTF-16 unit, "😀" for two.
        let request = AnalyzeRequest {
            sql: "SELECT 'é';\nSELECT '😀'\nFROM t WHERE a = = 1;".to_string(),
            flavor: Flavor::MySql,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        let errors = analyze(&request).errors;
        assert_eq!(errors.len(), 1);
        let start = request.sql.find("= 1").unwrap();
        let start = request.sql[..start].encode_utf16().count();
        assert_eq!((errors[0].start, errors[0].end), (start, start + 1));
        assert!(
            errors[0]
                .message
                .starts_with("Query not understood by Prisme")
        );
    }

    #[test]
    fn reads_double_quotes_as_names_under_ansi_quotes() {
        let mut request = AnalyzeRequest {
            sql: r#"CREATE TEMPORARY TABLE t ("col" VARCHAR(10))"#.to_string(),
            flavor: Flavor::MySql,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        assert_eq!(analyze(&request).errors.len(), 1);
        request.dialect_options.ansi_quotes = true;
        assert_eq!(analyze(&request).errors, vec![]);
    }

    #[test]
    fn reads_the_backslash_as_a_character_under_no_backslash_escapes() {
        let mut request = AnalyzeRequest {
            sql: r"SELECT 'C:\'; SELECT 1".to_string(),
            flavor: Flavor::MariaDb,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        // Without the mode, the string runs to the end of the text.
        assert_eq!(analyze(&request).statements.len(), 1);
        request.dialect_options.no_backslash_escapes = true;
        let analysis = analyze(&request);
        assert_eq!(analysis.statements.len(), 2);
        assert_eq!(analysis.errors, vec![]);
    }

    #[test]
    fn underlines_the_second_result_of_a_cell_only() {
        let mut request = AnalyzeRequest {
            sql: "SET @a = 1; SELECT 1; DELETE FROM t; SELECT 2".to_string(),
            flavor: Flavor::MySql,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        assert_eq!(analyze(&request).errors, vec![]);
        request.single_result = true;
        let errors = analyze(&request).errors;
        assert_eq!(errors.len(), 1);
        assert_eq!((errors[0].start, errors[0].end), (37, 45));
        assert_eq!(errors[0].detail, ErrorDetail::SecondResult);
    }

    #[test]
    fn underlines_the_last_character_of_an_unfinished_statement() {
        let request = AnalyzeRequest {
            sql: "SELECT * FROM t WHERE".to_string(),
            flavor: Flavor::MySql,
            dialect_options: DialectOptions::default(),
            single_result: false,
        };
        let errors = analyze(&request).errors;
        assert_eq!((errors[0].start, errors[0].end), (20, 21));
    }
}
