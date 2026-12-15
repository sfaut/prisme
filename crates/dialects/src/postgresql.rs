//! The dialect of PostgreSQL, read by the `PostgreSqlDialect` of
//! `sqlparser` (`docs/ROADMAP-POSTGRESQL.md`, decision 20).

use prisme_splitter::LexicalRules;
use sqlparser::parser::{Parser, ParserError};

use crate::parse::Parsed;
use crate::rules::DialectRules;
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
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: true,
    },
    rules: &PostgresqlRules,
    keywords: include_str!("../keywords/postgresql.yaml"),
    values_take_limit: true,
    temporary_schema: Some("pg_temp"),
    attaches: false,
    analyze_maintains: true,
    schemas: true,
    databases_are_schemas: false,
    fixed_options: true,
};

/// Rules of PostgreSQL.
struct PostgresqlRules;

impl DialectRules for PostgresqlRules {
    fn parser(&self, _options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect> {
        Box::new(sqlparser::dialect::PostgreSqlDialect {})
    }

    fn parse_statement(
        &self,
        parser: &mut Parser,
        _dialect: Dialect,
    ) -> Result<Parsed, ParserError> {
        let statement = parser.parse_statement()?;
        expect_end(parser)?;
        Ok(Parsed::Sql(statement))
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
}
