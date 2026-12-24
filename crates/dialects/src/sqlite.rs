//! The dialect of SQLite: the statements `sqlparser` misses (`statements`),
//! the role of its pragmas (`pragmas`), the files an `ATTACH` names
//! (`files`), and the comments of the `CREATE` statements its catalog keeps
//! (`comments`).

pub mod comments;
pub mod files;
pub mod pragmas;
pub(crate) mod statements;

use prisme_splitter::LexicalRules;
use sqlparser::parser::{Parser, ParserError};

use crate::classify::WriteKind;
use crate::parse::Parsed;
use crate::rules::DialectRules;
use crate::words::expect_end;
use crate::{Dialect, DialectOptions, DialectSpec};

/// SQLite, as measured on the library Prisme ships
/// (`docs/reference/SQL-COMPARISON.md`, section 6): `--` without a space, no
/// backslash escape, names in double quotes, backticks or square brackets,
/// bodies of the triggers.
pub(crate) static SQLITE: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: false,
        slash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: true,
        delimiter_command: false,
        trigger_bodies: true,
        routine_bodies: false,
        nested_comments: false,
        dollar_quoted_strings: false,
        escape_strings: false,
        unicode_names: true,
    },
    rules: &SqliteRules,
    keywords: include_str!("../keywords/sqlite.yaml"),
    values_take_limit: false,
    temporary_schema: Some("temp"),
    attaches: true,
    schemas: false,
    databases_are_schemas: false,
    case_sensitive: false,
    never_aliases: &[],
    fixed_options: true,
};

/// Rules of SQLite.
struct SqliteRules;

impl DialectRules for SqliteRules {
    fn parser(&self, _options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(sqlparser::dialect::SQLiteDialect {})
    }

    /// A `PRAGMA`, `DETACH`, `VACUUM` or `REINDEX` (`statements`), a
    /// `REPLACE` read as `INSERT OR REPLACE`, a `CREATE VIRTUAL TABLE` with
    /// any module arguments, else a statement of `sqlparser`.
    ///
    /// Workaround: the statements `sqlparser` does not parse
    /// (`docs/guides/DEVELOPER.md`, section "Workarounds").
    fn parse_statement(
        &self,
        parser: &mut Parser,
        _dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        if let Some(statement) = statements::parse_sqlite_statement(parser) {
            return statement.map(Parsed::Sqlite);
        }
        let statement = match statements::parse_replace(parser)
            .or_else(|| statements::parse_virtual_table(parser))
        {
            Some(statement) => statement?,
            None => parser.parse_statement()?,
        };
        expect_end(parser)?;
        Ok(Parsed::Sql(statement))
    }

    fn function_kinds(&self, statement: &Parsed) -> Option<Vec<WriteKind>> {
        pragmas::function_kinds(statement)
    }
}
