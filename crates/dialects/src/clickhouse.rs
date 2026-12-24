//! The dialect of ClickHouse: its statements (`statements`), the clauses of
//! its queries (`query`), and what a statement needs (`classify`).
//!
//! Prisme reads every statement of ClickHouse itself, word by word on the
//! tokens of `sqlparser`, whose `ClickHouseDialect` (0.64) misses 64 of the
//! 155 statements measured, `SELECT` included (`a ? b : c`, `WITH 1 AS x`,
//! `* APPLY(f)`...): two readings of a same statement, one of them partial,
//! would give two answers on what it does. The beautifier alone relies on
//! the tree of `sqlparser`.

pub(crate) mod classify;
pub(crate) mod query;
pub(crate) mod statements;

use prisme_splitter::LexicalRules;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use crate::classify::Need;
use crate::parse::{Parsed, parse_statements, tokenize};
use crate::rules::DialectRules;
use crate::temporary::TableName;
use crate::{Dialect, DialectOptions, DialectSpec};

/// ClickHouse, as measured on 25.3 to 26.12
/// (`docs/reference/SQL-COMPARISON.md`, section 9): comments opened by `--`
/// without a space, `#`, `#!` and `//`, block comments that nest, backslash
/// escapes in the strings, names in double quotes or backticks, strings in
/// dollars. Its databases are its schemas, and its names are case-sensitive.
pub(crate) static CLICKHOUSE: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: true,
        slash_comments: true,
        space_after_dashes: false,
        backslash_escapes: true,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        routine_bodies: false,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: false,
        unicode_names: false,
    },
    rules: &ClickhouseRules,
    keywords: include_str!("../keywords/clickhouse.yaml"),
    values_take_limit: false,
    temporary_schema: None,
    attaches: false,
    schemas: false,
    databases_are_schemas: true,
    case_sensitive: true,
    never_aliases: NEVER_ALIASES,
    fixed_options: false,
};

/// Words that open or qualify a clause after a table or an expression: after
/// one of them without `AS`, ClickHouse never reads an alias.
const NEVER_ALIASES: &[&str] = &[
    "ANTI", "ANY", "ARRAY", "ASOF", "FINAL", "FORMAT", "GLOBAL", "INTO", "OFFSET", "ON", "PASTE",
    "PREWHERE", "QUALIFY", "SAMPLE", "SEMI", "SETTINGS",
];

/// Rules of ClickHouse.
struct ClickhouseRules;

impl DialectRules for ClickhouseRules {
    fn parser(&self, _options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(sqlparser::dialect::ClickHouseDialect {})
    }

    fn parse_statement(
        &self,
        parser: &mut Parser,
        _dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        statements::parse_clickhouse_statement(parser).map(Parsed::Clickhouse)
    }

    fn rows_without_limit(&self, statement: &Parsed) -> bool {
        matches!(
            statement,
            Parsed::Clickhouse(statements::ClickhouseStatement::Show)
        )
    }

    fn need(
        &self,
        statement: &Parsed,
        _dialect: Dialect,
        temporary: &dyn Fn(&TableName) -> bool,
    ) -> Option<Need> {
        classify::need(statement, temporary)
    }
}

/// A statement whose change can go on after its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mutation {
    /// Does the statement ask to wait for its end (`SETTINGS mutations_sync
    /// = 1`)? `None` when it leaves it to the setting of the session.
    pub waits: Option<bool>,
}

/// Reads the statement `sql`: a mutation (`ALTER TABLE ... UPDATE`,
/// `DELETE`, `MATERIALIZE`, `APPLY DELETED MASK`), or `None`.
#[must_use]
pub fn mutation(sql: &str) -> Option<Mutation> {
    let statements = parse_statements(sql, Dialect::Clickhouse).ok()?;
    let mutates = statements.iter().any(|statement| {
        let Parsed::Clickhouse(statement) = statement else {
            return false;
        };
        statement.each().into_iter().any(|statement| {
            matches!(
                statement,
                statements::ClickhouseStatement::AlterTable { mutation: true, .. }
            )
        })
    });
    mutates.then(|| Mutation {
        waits: setting(sql, "mutations_sync").map(|value| value != "0"),
    })
}

/// Number that the last clause `SETTINGS` of `sql` gives to the setting
/// `name`.
fn setting(sql: &str, name: &str) -> Option<String> {
    let tokens = tokenize(sql, Dialect::Clickhouse).ok()?;
    let is = |token: &Token, expected: &str| matches!(token, Token::Word(word) if word.value.eq_ignore_ascii_case(expected));
    let tokens: Vec<Token> = tokens
        .into_iter()
        .map(|token| token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let clause = tokens.iter().rposition(|token| is(token, "SETTINGS"))?;
    tokens[clause..].windows(3).find_map(|window| match window {
        [setting, Token::Eq, Token::Number(value, _)] if is(setting, name) => Some(value.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_statements;

    /// Statements measured on the servers, one per line.
    pub(crate) const COMMANDS: &str =
        include_str!("../../../tests/fixtures/clickhouse/commands.sql");

    #[test]
    fn parses_the_statements_measured_on_the_servers() {
        let refused: Vec<String> = COMMANDS
            .lines()
            .filter(|line| !line.starts_with("--"))
            .filter_map(|sql| match parse_statements(sql, Dialect::Clickhouse) {
                Ok(statements) if statements.len() == 1 => None,
                parsed => Some(format!("{sql}: {parsed:?}")),
            })
            .collect();
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    #[test]
    fn refuses_what_is_no_statement() {
        for sql in [
            "SELEC 1",
            "SELECT",
            "SELECT (1",
            "SELECT 1)",
            "SELECT [1)",
            "CREATE THING t",
            "DROP TABLE",
            "ALTER TABLE t",
            "PRAGMA x",
            "VALUES (1)",
        ] {
            assert!(parse_statements(sql, Dialect::Clickhouse).is_err(), "{sql}");
        }
    }

    #[test]
    fn tells_the_mutations_and_whether_they_wait() {
        let waits = |sql| mutation(sql).map(|mutation| mutation.waits);
        for sql in [
            "ALTER TABLE t UPDATE a = 1 WHERE b",
            "ALTER TABLE t ADD COLUMN c UInt8, DELETE WHERE b",
            "ALTER TABLE t MATERIALIZE INDEX i",
            "ALTER TABLE t APPLY DELETED MASK",
        ] {
            assert_eq!(waits(sql), Some(None), "{sql}");
        }
        assert_eq!(
            waits("ALTER TABLE t DELETE WHERE b SETTINGS mutations_sync = 2"),
            Some(Some(true))
        );
        assert_eq!(
            waits("ALTER TABLE t DELETE WHERE b SETTINGS max_threads = 1, mutations_sync = 0"),
            Some(Some(false))
        );
        for sql in [
            "ALTER TABLE t CLEAR COLUMN a",
            "ALTER TABLE t MODIFY COLUMN a UInt64",
            "DELETE FROM t WHERE a",
            "SELECT 1",
        ] {
            assert_eq!(waits(sql), None, "{sql}");
        }
    }
}
