//! Prisme's SQL dialects: analysis and rewriting of queries per dialect.
//!
//! Relies on `sqlparser` (see `docs/reference/DEPENDENCIES.md`), with a MySQL
//! dialect of its own for the compound time units (`mysql::parser` module).
//! For now: the default row limit (`limit` module), the read / write
//! classification (`classify` module), whether a result tab can run its
//! query again (`refresh` module), the verb it gives a statement
//! (`verb` module), the beautifier (`beautify` module),
//! the keywords of each dialect (`keywords` module, `keywords/*.yaml` files)
//! and the position of syntax errors (`syntax` module). The function catalog and the emitters
//! per dialect will come with the translation.
//!
//! Each dialect is described once, in a module of its own (`mysql`,
//! `sqlite`, `duckdb`, `postgresql`, `clickhouse`): its data (`DialectSpec`), such as the lexical rules
//! of its texts, read by the splitter and by the editor, and its keyword
//! file, and what it does its own way (`DialectRules`, `rules` module), such
//! as its `sqlparser` dialect and the statements `sqlparser` misses.

mod alias;
pub mod analysis;
pub mod beautify;
pub mod classify;
pub mod clickhouse;
pub mod duckdb;
mod functions;
pub mod keywords;
mod layout;
pub mod limit;
mod mysql;
mod offsets;
mod parse;
mod postgresql;
pub mod qualified;
pub mod refresh;
pub mod relations;
mod rewriting;
pub mod rows;
mod rules;
pub mod sqlite;
pub mod syntax;
pub mod temporary;
pub mod verb;
mod whitespace;
mod words;
pub mod write_kinds;

use prisme_splitter::LexicalRules;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::rules::DialectRules;

/// SQL dialect of a query, named as the flavors of the connectors
/// (`mysql`, `mariadb`...) in the files of the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    /// MySQL.
    MySql,
    /// MariaDB. `sqlparser` has no MariaDB dialect: the MySQL one serves as a base.
    ///
    /// Workaround: the missing MariaDB dialect of `sqlparser` (`docs/guides/DEVELOPER.md`, section
    /// "Workarounds").
    MariaDb,
    /// SQLite.
    Sqlite,
    /// DuckDB.
    Duckdb,
    /// PostgreSQL.
    Postgresql,
    /// ClickHouse.
    Clickhouse,
}

/// What defines a dialect: how its texts are read, as data, and what it
/// does its own way (`DialectRules`). Each dialect describes itself in its
/// module (`mysql`, `sqlite`, `duckdb`, `postgresql`, `clickhouse`).
pub struct DialectSpec {
    /// Lexical rules of its texts, read by the splitter and by the editor.
    pub lexical: LexicalRules,
    /// What the dialect does its own way: its parser, the statements
    /// `sqlparser` misses, the needs of its statements.
    rules: &'static dyn DialectRules,
    /// Its keyword file (`keywords/<dialect>.yaml`).
    keywords: &'static str,
    /// Does a `LIMIT` follow a `VALUES` (MySQL, MariaDB)? SQLite refuses it:
    /// its `LIMIT` belongs to a `SELECT`.
    values_take_limit: bool,
    /// Schema of the temporary tables, whose name says they are temporary
    /// (`temp.t` in SQLite); `None` where a schema is a database like any
    /// other.
    temporary_schema: Option<&'static str>,
    /// Does an `ATTACH` written in SQL attach a database, under the switch
    /// `Attach` (SQLite)? Elsewhere `sqlparser` may read the word, but no
    /// switch allows it.
    attaches: bool,
    /// Has the dialect schemas, written by `CREATE SCHEMA`, `ALTER SCHEMA`,
    /// `DROP SCHEMA` under the switches of the schemas (MySQL, MariaDB,
    /// DuckDB)? SQLite has none.
    schemas: bool,
    /// Are the databases the schemas of the dialect, so that
    /// `CREATE DATABASE` and `DROP DATABASE` are under the switches of the
    /// schemas (MySQL, MariaDB, ClickHouse)?
    databases_are_schemas: bool,
    /// Do the names keep the case they are typed in, those of the functions
    /// and the types included (ClickHouse: `arrayMap`, `String`)? The
    /// beautifier then changes the case of the keywords alone.
    case_sensitive: bool,
    /// Words of a clause that `sqlparser` reads as an alias without `AS`, where
    /// the server never does (`FROM t FINAL` of ClickHouse): the beautifier
    /// writes no `AS` before them.
    never_aliases: &'static [&'static str],
    /// Are the lexical options of its sessions fixed by the engine, double
    /// quotes for the names and no backslash escapes (SQLite), rather than
    /// read on the source (the modes of MySQL)?
    fixed_options: bool,
}

impl Dialect {
    /// Every dialect.
    pub const ALL: [Self; 6] = [
        Self::MySql,
        Self::MariaDb,
        Self::Sqlite,
        Self::Duckdb,
        Self::Postgresql,
        Self::Clickhouse,
    ];

    /// Description of the dialect.
    pub fn spec(self) -> &'static DialectSpec {
        match self {
            Self::MySql => &mysql::MYSQL,
            Self::MariaDb => &mysql::MARIADB,
            Self::Sqlite => &sqlite::SQLITE,
            Self::Duckdb => &duckdb::DUCKDB,
            Self::Postgresql => &postgresql::POSTGRESQL,
            Self::Clickhouse => &clickhouse::CLICKHOUSE,
        }
    }

    /// Lexical rules of the texts of the dialect.
    pub fn lexical_rules(self) -> &'static LexicalRules {
        &self.spec().lexical
    }

    /// `sqlparser` dialect used to parse a query of this dialect, in its
    /// default lexical settings.
    fn parser_dialect(self) -> Box<dyn sqlparser::dialect::Dialect> {
        SessionDialect::from(self).parser_dialect()
    }

    /// Position of the dialect in `ALL`, for the tables kept per dialect.
    fn index(self) -> usize {
        self as usize
    }

    /// Lexical settings of a session that changed none of them: those of
    /// MySQL and MariaDB without their modes, those of SQLite and DuckDB,
    /// which have no others, those of PostgreSQL with its standard strings.
    pub fn default_options(self) -> DialectOptions {
        let fixed = self.spec().fixed_options;
        DialectOptions {
            ansi_quotes: fixed,
            no_backslash_escapes: fixed,
        }
    }
}

/// Lexical settings of a session that change how its text reads, read on the
/// source when the session opens (MySQL's modes, `standard_conforming_strings`
/// of PostgreSQL), or fixed by its engine (SQLite, DuckDB: double quotes for
/// the names, no backslash escapes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DialectOptions {
    /// Do double quotes delimit identifiers, no longer strings (MySQL's
    /// `ANSI_QUOTES` mode, directly or through `ANSI`; always for SQLite)?
    pub ansi_quotes: bool,
    /// Is the backslash an ordinary character in strings, no longer an
    /// escape (MySQL's `NO_BACKSLASH_ESCAPES` mode; PostgreSQL's
    /// `standard_conforming_strings = on`, its default; always for SQLite)?
    pub no_backslash_escapes: bool,
}

/// Dialect of a session: its dialect, read with the lexical settings of the
/// session. A `Dialect` alone gives its default settings
/// (`Dialect::default_options`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionDialect {
    /// Dialect of the session.
    pub dialect: Dialect,
    /// Lexical settings of the session.
    pub options: DialectOptions,
}

impl SessionDialect {
    /// Lexical rules of the texts of the session: those of its dialect, with
    /// double quotes for the names under `ANSI_QUOTES`, and backslash escapes
    /// as the session reads them: none under `NO_BACKSLASH_ESCAPES`, in
    /// every string without it, even in a dialect whose default has none
    /// (PostgreSQL's `standard_conforming_strings = off`).
    pub fn lexical_rules(self) -> LexicalRules {
        let mut rules = *self.dialect.lexical_rules();
        if self.options.ansi_quotes && rules.double_quoted_strings {
            rules.double_quoted_strings = false;
            rules.identifier_quotes = ANSI_IDENTIFIER_QUOTES;
        }
        rules.backslash_escapes = !self.options.no_backslash_escapes;
        rules
    }

    /// `sqlparser` dialect used to parse a query of the session.
    fn parser_dialect(self) -> Box<dyn sqlparser::dialect::Dialect> {
        self.dialect.spec().rules.parser(self.options)
    }
}

impl From<Dialect> for SessionDialect {
    fn from(dialect: Dialect) -> Self {
        Self {
            dialect,
            options: dialect.default_options(),
        }
    }
}

/// Characters that quote a name in MySQL and MariaDB under `ANSI_QUOTES`.
const ANSI_IDENTIFIER_QUOTES: &str = "\"`";
