//! The dialects of MySQL and MariaDB, read by `sqlparser` with a parser of
//! their own (`parser`, for the compound time units and the lexical modes of
//! a session), and the statements and table options `sqlparser` misses
//! (`statements`, `table_options`).

pub(crate) mod parser;
pub(crate) mod statements;
pub(crate) mod table_options;

use prisme_splitter::LexicalRules;
use sqlparser::ast::{SetExpr, Statement};
use sqlparser::parser::{Parser, ParserError};

use crate::classify::Need;
use crate::parse::Parsed;
use crate::rules::DialectRules;
use crate::temporary::TableName;
use crate::words::expect_end;
use crate::{Dialect, DialectOptions, DialectSpec};

/// Lexical rules of MySQL and MariaDB: `#` comments, `--` followed by a
/// space, backslash escapes, double quotes for strings (without the
/// `ANSI_QUOTES` mode), backticks for names, `DELIMITER` command of the
/// `mysql` client.
const LEXICAL: LexicalRules = LexicalRules {
    hash_comments: true,
    space_after_dashes: true,
    backslash_escapes: true,
    double_quoted_strings: true,
    identifier_quotes: "`",
    bracket_identifiers: false,
    delimiter_command: true,
    trigger_bodies: false,
    routine_bodies: false,
    nested_comments: false,
    dollar_quoted_strings: false,
    escape_strings: false,
};

/// MySQL.
pub(crate) static MYSQL: DialectSpec = DialectSpec {
    lexical: LEXICAL,
    rules: &MySqlRules,
    keywords: include_str!("../keywords/mysql.yaml"),
    values_take_limit: true,
    temporary_schema: None,
    attaches: false,
    analyze_maintains: false,
    schemas: true,
    databases_are_schemas: true,
    fixed_options: false,
};

/// MariaDB, read as MySQL with keywords of its own.
pub(crate) static MARIADB: DialectSpec = DialectSpec {
    keywords: include_str!("../keywords/mariadb.yaml"),
    ..MYSQL
};

/// Rules of MySQL and MariaDB.
struct MySqlRules;

impl DialectRules for MySqlRules {
    fn parser(&self, options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(parser::MySqlParserDialect::new(options))
    }

    /// A routine, an event or a `SET ... TRANSACTION` (whose scope
    /// `sqlparser` drops), else a statement of `sqlparser`, else an
    /// `ALTER TABLE` with an operation on an existing index (`sqlparser`
    /// reads `DROP INDEX IF EXISTS i` as the index `IF`, then stops) or
    /// table options of the dialect (`COMMENT = '...'`), a
    /// `START TRANSACTION WITH CONSISTENT SNAPSHOT`, a `COMMIT` or
    /// `ROLLBACK` with `RELEASE`, or a statement of an XA transaction.
    ///
    /// Workaround: the bugs of `sqlparser` on `DROP INDEX IF EXISTS` and on
    /// the scope of `SET TRANSACTION`, and the statements and table options
    /// it does not parse (`docs/DEVELOPER.md`, section "Workarounds").
    fn parse_statement(
        &self,
        parser: &mut Parser,
        dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        if let Some(statement) = statements::parse_routine_or_event(parser)
            .or_else(|| statements::parse_set_transaction(parser))
        {
            return statement.map(Parsed::MySql);
        }
        parser
            .try_parse(|parser| {
                let statement = parser.parse_statement()?;
                expect_end(parser)?;
                Ok(statement)
            })
            .map(Parsed::Sql)
            .or_else(|error| {
                statements::parse_alter_table(parser, dialect)
                    .or_else(|| statements::parse_start_transaction(parser))
                    .or_else(|| statements::parse_end_transaction(parser))
                    .or_else(|| statements::parse_xa(parser))
                    .or_else(|| statements::parse_administration(parser))
                    .or_else(|| statements::parse_load_data(parser))
                    .or_else(|| statements::parse_persist(parser))
                    .or_else(|| statements::parse_select_into(parser))
                    .map_or(Err(error), |statement| statement.map(Parsed::MySql))
            })
    }

    /// A `SELECT ... INTO @v` read by `sqlparser` sets variables: a
    /// setting of the session, as the `INTO @v` that follows the `FROM`
    /// (`classify.rs`). The rules shared by the dialects otherwise.
    fn need(&self, statement: &Parsed, _temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
        match statement {
            Parsed::Sql(Statement::Query(query)) if matches!(query.body.as_ref(), SetExpr::Select(select) if select.into.is_some()) => {
                Some(Need::Setting)
            }
            _ => None,
        }
    }
}
