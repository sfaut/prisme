//! The dialects of MySQL and MariaDB, read by `sqlparser` with a parser of
//! their own (`parser`, for the compound time units and the lexical modes of
//! a session), the syntax it misses inside a statement, rewritten on its
//! tokens (`tokens`), and the statements and table options it misses
//! (`statements`, `commands`, `compound`, `table_options`), classified by
//! `classify`. Every command of both is parsed, in a form or more measured
//! on the servers (`tests/fixtures/mysql/commands.sql`,
//! `tests/fixtures/mariadb/commands.sql`).

pub(crate) mod classify;
pub(crate) mod commands;
pub(crate) mod compound;
pub(crate) mod parser;
pub(crate) mod statements;
pub(crate) mod table_options;
pub(crate) mod tokens;

use prisme_splitter::LexicalRules;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::TokenWithSpan;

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
    slash_comments: false,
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
    unicode_names: true,
};

/// MySQL.
pub(crate) static MYSQL: DialectSpec = DialectSpec {
    lexical: LEXICAL,
    rules: &MySqlRules,
    keywords: include_str!("../keywords/mysql.yaml"),
    values_take_limit: true,
    temporary_schema: None,
    attaches: false,
    schemas: true,
    databases_are_schemas: true,
    case_sensitive: false,
    never_aliases: &[],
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

    /// A routine, an event, a package, a `SET ... TRANSACTION` (whose scope
    /// `sqlparser` drops), a compound statement, a statement that runs
    /// another, a `RESET` or a `SET PASSWORD` (which `sqlparser` misreads),
    /// else a statement of `sqlparser`, else an `ALTER TABLE` with an
    /// operation on an existing index (`sqlparser` reads
    /// `DROP INDEX IF EXISTS i` as the index `IF`, then stops), an operation
    /// it does not read or table options of the dialect
    /// (`COMMENT = '...'`), a `START TRANSACTION WITH CONSISTENT SNAPSHOT`,
    /// a `COMMIT` or `ROLLBACK` with `RELEASE`, a statement of an XA
    /// transaction, of accounts or servers, a `LOAD DATA`, a `SET PERSIST`,
    /// a query with an `INTO`, a `DELETE` or an `UPDATE` with
    /// `FOR PORTION OF`, or a command recognised by its first words.
    ///
    /// Workaround: the bugs of `sqlparser` on `DROP INDEX IF EXISTS` and on
    /// the scope of `SET TRANSACTION`, and the statements and table options
    /// it does not parse (`docs/guides/DEVELOPER.md`, section "Workarounds").
    fn parse_statement(
        &self,
        parser: &mut Parser,
        dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        let inner = |parser: &mut Parser| self.parse_statement(parser, dialect);
        if let Some(statement) = statements::parse_routine_or_event(parser)
            .or_else(|| statements::parse_set_transaction(parser))
            .or_else(|| compound::parse_compound(parser, &inner))
            .or_else(|| compound::parse_wrapping(parser, dialect, &inner))
            .or_else(|| commands::parse_reset(parser))
            .or_else(|| statements::parse_set_password(parser))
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
                    .or_else(|| compound::parse_portion(parser))
                    .or_else(|| commands::parse_command(parser))
                    .map_or(Err(error), |statement| statement.map(Parsed::MySql))
            })
    }

    fn rewrite_tokens(&self, tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
        tokens::rewrite(tokens)
    }

    fn runs_other_statements(&self, statement: &Parsed) -> bool {
        compound::runs_other_statements(statement)
    }

    fn need(
        &self,
        statement: &Parsed,
        dialect: Dialect,
        temporary: &dyn Fn(&TableName) -> bool,
    ) -> Option<Need> {
        classify::need(statement, dialect, temporary)
    }
}

#[cfg(test)]
mod tests {
    use crate::Dialect;
    use crate::parse::parse_statements;

    #[test]
    fn parses_every_command_measured_on_the_servers() {
        for (dialect, commands) in [
            (
                Dialect::MySql,
                include_str!("../../../tests/fixtures/mysql/commands.sql"),
            ),
            (
                Dialect::MariaDb,
                include_str!("../../../tests/fixtures/mariadb/commands.sql"),
            ),
        ] {
            let refused: Vec<String> = commands
                .lines()
                .filter(|line| !line.starts_with("--"))
                .filter_map(|sql| match parse_statements(sql, dialect) {
                    Ok(statements) if statements.len() == 1 => None,
                    parsed => Some(format!("{sql}: {parsed:?}")),
                })
                .collect();
            assert!(refused.is_empty(), "{dialect:?}:\n{}", refused.join("\n"));
        }
    }
}
