//! The dialect of PostgreSQL, read by the `PostgreSqlDialect` of
//! `sqlparser` (`docs/roadmaps/POSTGRESQL.md`, decision 20): the statements
//! `sqlparser` misses (`statements`), and the syntax it misses inside a
//! statement, rewritten on the tokens into a form it parses (`tokens`).

mod classify;
pub(crate) mod statements;
mod tokens;

use prisme_splitter::LexicalRules;
use sqlparser::ast::Statement;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::TokenWithSpan;

use crate::classify::Need;
use crate::parse::Parsed;
use crate::postgresql::statements::PostgresqlStatement;
use crate::rules::DialectRules;
use crate::temporary::TableName;
use crate::words::expect_end;
use crate::{Dialect, DialectOptions, DialectSpec};

/// PostgreSQL, as its documentation describes its lexical structure
/// (<https://www.postgresql.org/docs/current/sql-syntax-lexical.html>):
/// `--` without a space, names in double quotes, block comments that nest,
/// strings in dollars, backslash escapes in an `E` string only (under
/// `standard_conforming_strings = on`, the default since 9.1; off, the
/// session reads them in every string, `DialectOptions::no_backslash_escapes`).
/// Temporary tables are in the schema `pg_temp`, and a `LIMIT` follows a
/// `VALUES` (<https://www.postgresql.org/docs/current/sql-values.html>).
pub(crate) static POSTGRESQL: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: false,
        slash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        routine_bodies: true,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: true,
        unicode_names: true,
    },
    rules: &PostgresqlRules,
    keywords: include_str!("../keywords/postgresql.yaml"),
    values_take_limit: true,
    temporary_schema: Some("pg_temp"),
    attaches: false,
    schemas: true,
    databases_are_schemas: false,
    case_sensitive: false,
    never_aliases: &[],
    fixed_options: true,
};

/// Rules of PostgreSQL.
struct PostgresqlRules;

impl DialectRules for PostgresqlRules {
    fn parser(&self, _options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(sqlparser::dialect::PostgreSqlDialect {})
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
        let statement = match statements::parse_postgresql_statement(parser) {
            Some(statement) => Parsed::Postgresql(statement?),
            None => Parsed::Sql(parser.parse_statement()?),
        };
        expect_end(parser)?;
        Ok(statement)
    }

    fn rewrite_tokens(&self, tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
        tokens::rewrite(tokens)
    }

    fn need(
        &self,
        statement: &Parsed,
        _dialect: Dialect,
        temporary: &dyn Fn(&TableName) -> bool,
    ) -> Option<Need> {
        classify::need(statement, temporary)
    }

    /// `SHOW`, `EXPLAIN` and `FETCH` return rows that no `LIMIT` can follow
    /// (`docs/roadmaps/POSTGRESQL.md`, decision 21): their reading stops by
    /// itself after the extra row.
    fn rows_without_limit(&self, statement: &Parsed) -> bool {
        matches!(
            statement,
            Parsed::Sql(Statement::ShowVariable { .. } | Statement::Explain { .. })
                | Parsed::Postgresql(PostgresqlStatement::Fetch)
        )
    }
}

#[cfg(test)]
mod tests {
    use prisme_splitter::split;

    use crate::parse::parse_statements;
    use crate::{Dialect, DialectOptions, SessionDialect};

    /// Texts of the statements of `sql`, as the splitter cuts them for
    /// PostgreSQL in the lexical settings `options`.
    fn statements(sql: &str, options: DialectOptions) -> Vec<String> {
        let session = SessionDialect {
            dialect: Dialect::Postgresql,
            options,
        };
        split(sql, &session.lexical_rules())
            .into_iter()
            .map(|statement| statement.sql.trim().to_string())
            .collect()
    }

    #[test]
    fn cuts_the_texts_as_postgresql_reads_them() {
        let options = Dialect::Postgresql.default_options();
        for (sql, count) in [
            ("SELECT $$a; b$$; SELECT 2", 2),
            ("SELECT $f$ $$ ; $f$; SELECT 2", 2),
            ("/* a /* b; */ c; */ SELECT 1; SELECT 2", 2),
            ("SELECT E'a\\'; b'; SELECT 2", 2),
            ("SELECT 'a\\'; SELECT 2", 2),
            ("SELECT \"a;b\" FROM t; SELECT 2", 2),
            ("SELECT 1 --; comment\n; SELECT 2", 2),
            ("SELECT 1 # 2; SELECT 3", 2),
        ] {
            assert_eq!(statements(sql, options).len(), count, "{sql}");
        }
    }

    #[test]
    fn reads_backslash_escapes_when_strings_are_not_standard() {
        let options = DialectOptions {
            ansi_quotes: true,
            no_backslash_escapes: false,
        };
        assert_eq!(
            statements("SELECT 'a\\'; b'; SELECT 2", options),
            ["SELECT 'a\\'; b'", "SELECT 2"]
        );
    }

    #[test]
    fn parses_the_statements_of_postgresql() {
        for sql in [
            "SELECT a::int, b ->> 'k' FROM s.t WHERE c ILIKE 'x%'",
            "SELECT $$text$$, E'a\\nb', U&'d\\0061t'",
            "CREATE TABLE t (id int GENERATED ALWAYS AS IDENTITY, tags text[])",
            "INSERT INTO t (a) VALUES (1) RETURNING id",
            "SELECT 1 /* a /* nested */ comment */",
            // `#` is the exclusive or of PostgreSQL, no comment.
            "SELECT 1 # 2",
        ] {
            assert!(parse_statements(sql, Dialect::Postgresql).is_ok(), "{sql}");
        }
    }

    #[test]
    fn parses_the_statements_measured_on_the_servers() {
        let corpus = include_str!("../../../tests/fixtures/postgresql/corpus.sql");
        let commands = include_str!("../../../tests/fixtures/postgresql/commands.sql");
        let refused: Vec<String> = corpus
            .lines()
            .chain(commands.lines())
            .filter(|line| !line.starts_with("--"))
            .filter_map(|sql| match parse_statements(sql, Dialect::Postgresql) {
                Ok(statements) if statements.len() == 1 => None,
                parsed => Some(format!("{sql}: {parsed:?}")),
            })
            .collect();
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    #[test]
    fn names_a_command_of_psql() {
        let error = parse_statements("\\d t", Dialect::Postgresql).unwrap_err();
        assert_eq!(
            error.to_string(),
            "sql parser error: \\d is a command of psql, not a statement of PostgreSQL"
        );
    }
}
