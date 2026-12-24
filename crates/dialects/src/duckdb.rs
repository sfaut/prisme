//! The dialect of DuckDB: the statements `sqlparser` misses (`statements`),
//! the tokens rewritten into a form it parses (`tokens`), what a statement
//! needs (`classify`), and the roles of the functions and pragmas of the
//! library (`functions`, `pragmas`).

pub(crate) mod classify;
pub mod functions;
pub mod pragmas;
pub mod statements;
pub(crate) mod tokens;

use prisme_splitter::LexicalRules;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::TokenWithSpan;

use crate::classify::{Need, WriteKind};
use crate::parse::Parsed;
use crate::rules::DialectRules;
use crate::temporary::TableName;
use crate::words::expect_end;
use crate::{Dialect, DialectOptions, DialectSpec};

/// DuckDB, as measured on the library Prisme ships
/// (`docs/reference/SQL-COMPARISON.md`, section 7): `--` without a space, no
/// backslash escape but in an `E` string, names in double quotes or backticks,
/// block comments that nest, strings in dollars. A trigger has a single
/// statement for body. Tables are temporary in the catalog `temp`, and a
/// `LIMIT` follows a `VALUES`.
pub(crate) static DUCKDB: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: false,
        slash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        routine_bodies: false,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: true,
        unicode_names: true,
    },
    rules: &DuckdbRules,
    keywords: include_str!("../keywords/duckdb.yaml"),
    values_take_limit: true,
    temporary_schema: Some("temp"),
    attaches: false,
    schemas: true,
    databases_are_schemas: false,
    case_sensitive: false,
    never_aliases: &[],
    fixed_options: true,
};

/// Rules of DuckDB.
struct DuckdbRules;

impl DialectRules for DuckdbRules {
    fn parser(&self, _options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(sqlparser::dialect::DuckDbDialect {})
    }

    /// A statement of `statements`, else a statement of `sqlparser`.
    ///
    /// Workaround: the statements `sqlparser` does not parse
    /// (`docs/guides/DEVELOPER.md`, section "Workarounds").
    fn parse_statement(
        &self,
        parser: &mut Parser,
        _dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        if let Some(statement) = statements::parse_duckdb_statement(parser) {
            return statement.map(Parsed::Duckdb);
        }
        let statement = parser.parse_statement()?;
        expect_end(parser)?;
        Ok(Parsed::Sql(statement))
    }

    fn rewrite_tokens(&self, tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
        tokens::rewrite(tokens)
    }

    fn rows_without_limit(&self, statement: &Parsed) -> bool {
        statements::returns_rows_without_limit(statement)
    }

    fn function_kinds(&self, statement: &Parsed) -> Option<Vec<WriteKind>> {
        classify::function_kinds(statement)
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
