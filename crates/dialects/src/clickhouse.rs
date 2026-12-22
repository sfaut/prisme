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

use crate::classify::Need;
use crate::parse::Parsed;
use crate::rules::DialectRules;
use crate::temporary::TableName;
use crate::{Dialect, DialectOptions, DialectSpec};

/// ClickHouse, as measured on 25.3 to 26.12 (`docs/SQL-COMPARISON.md`,
/// section 9): comments opened by `--` without a space, `#`, `#!` and `//`,
/// block comments that nest, backslash escapes in the strings, names in
/// double quotes or backticks, strings in dollars. Its databases are its
/// schemas, and its names are case-sensitive.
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
}
