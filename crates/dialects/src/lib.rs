//! Prisme's SQL dialects: analysis and rewriting of queries per dialect.
//!
//! Relies on `sqlparser` (see `docs/V1.md`, section 3.2), with a MySQL
//! dialect of its own for the compound time units (`mysql_parser` module).
//! For now: the default row limit (`limit` module), the read / write
//! classification (`classify` module) and the verb it gives a statement
//! (`verb` module), the beautifier (`beautify` module),
//! the keywords of each dialect (`keywords` module, `keywords/*.yaml` files)
//! and the position of syntax errors (`syntax` module). The function catalog and the emitters
//! per dialect will come with the translation.
//!
//! Each dialect is described once (`DialectSpec`): the lexical rules of its
//! texts, read by the splitter and by the editor, the `sqlparser` dialect
//! that parses it, and its keyword file.

mod alias;
pub mod analysis;
pub mod beautify;
pub mod classify;
mod duckdb_classify;
pub mod duckdb_functions;
pub mod duckdb_pragmas;
pub mod duckdb_statements;
mod duckdb_tokens;
mod functions;
pub mod keywords;
mod layout;
pub mod limit;
mod mysql_parser;
mod mysql_statements;
mod mysql_table_options;
mod offsets;
mod parse;
pub mod qualified;
pub mod sqlite_comments;
pub mod sqlite_files;
pub mod sqlite_pragmas;
mod sqlite_statements;
pub mod syntax;
pub mod temporary;
pub mod verb;
mod whitespace;
mod words;

use prisme_splitter::LexicalRules;
use serde::{Deserialize, Serialize};
use sqlparser::tokenizer::TokenWithSpan;

use crate::classify::{Need, WriteKind};
use crate::parse::Parsed;
use crate::temporary::TableName;
use ts_rs::TS;

/// SQL dialect of a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// MySQL.
    MySql,
    /// MariaDB. `sqlparser` has no MariaDB dialect: the MySQL one serves as a base.
    ///
    /// Workaround: the missing MariaDB dialect of `sqlparser` (`docs/DEVELOPER.md`, section "Workarounds").
    MariaDb,
    /// SQLite.
    Sqlite,
    /// DuckDB.
    Duckdb,
}

/// What defines a dialect: how its texts are read and parsed.
pub struct DialectSpec {
    /// Lexical rules of its texts, read by the splitter and by the editor.
    pub lexical: LexicalRules,
    /// `sqlparser` dialect that parses its queries.
    parser: fn() -> Box<dyn sqlparser::dialect::Dialect>,
    /// Its keyword file (`keywords/<dialect>.yaml`).
    keywords: &'static str,
    /// Statements Prisme parses itself, which `sqlparser` misses.
    statements: Statements,
    /// Tokens of a text rewritten into a form `sqlparser` parses, before
    /// they are parsed (`duckdb_tokens.rs`); unchanged for most dialects.
    tokens: fn(Vec<TokenWithSpan>) -> Vec<TokenWithSpan>,
    /// Does a `LIMIT` follow a `VALUES` (MySQL, MariaDB)? SQLite refuses it:
    /// its `LIMIT` belongs to a `SELECT`.
    values_take_limit: bool,
    /// Does the statement, other than a query, return rows that no `LIMIT`
    /// can follow (`DESCRIBE`, `SHOW`, `CALL` of DuckDB)? Its reading then
    /// stops by itself after the extra row (`LimitOutcome::Capped`).
    rows_without_limit: fn(&Parsed) -> bool,
    /// Schema of the temporary tables, whose name says they are temporary
    /// (`temp.t` in SQLite); `None` where a schema is a database like any
    /// other.
    temporary_schema: Option<&'static str>,
    /// Does an `ATTACH` written in SQL attach a database, under the switch
    /// `Attach` (SQLite)? Elsewhere `sqlparser` may read the word, but no
    /// switch allows it.
    attaches: bool,
    /// Is `ANALYZE` a maintenance of the files, under the switch
    /// `Maintenance` (SQLite)?
    analyze_maintains: bool,
    /// Has the dialect schemas, written by `CREATE SCHEMA`, `ALTER SCHEMA`,
    /// `DROP SCHEMA` under the switches of the schemas (MySQL, MariaDB,
    /// DuckDB)? SQLite has none.
    schemas: bool,
    /// Are the databases the schemas of the dialect, so that
    /// `CREATE DATABASE` and `DROP DATABASE` are under the switches of the
    /// schemas (MySQL, MariaDB)?
    databases_are_schemas: bool,
    /// Kinds of the functions a statement calls, by their role
    /// (`pragma_optimize` of SQLite, `checkpoint` of DuckDB); `None` if one
    /// of them is refused.
    function_kinds: fn(&Parsed) -> Option<Vec<WriteKind>>,
    /// What a statement needs in the dialect, `None` when the rules shared
    /// by the dialects apply (`duckdb_classify.rs`); the function tells the
    /// temporary tables of the connection.
    own_need: OwnNeed,
    /// Are the lexical options of its sessions fixed by the engine, double
    /// quotes for the names and no backslash escapes (SQLite), rather than
    /// read on the source (the modes of MySQL)?
    fixed_options: bool,
}

/// No statement other than a query has its reading capped.
fn no_rows_without_limit(_statement: &Parsed) -> bool {
    false
}

/// Tokens kept as they are.
fn same_tokens(tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    tokens
}

/// What a statement needs in a dialect, `None` for the shared rules; the
/// function given tells the temporary tables of the connection.
type OwnNeed = fn(&Parsed, &dyn Fn(&TableName) -> bool) -> Option<Need>;

/// No function writes.
fn no_function_kinds(_statement: &Parsed) -> Option<Vec<WriteKind>> {
    Some(Vec::new())
}

/// The rules shared by the dialects apply to every statement.
fn shared_need(_statement: &Parsed, _temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    None
}

/// Statements of a dialect that Prisme parses itself (`parse.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Statements {
    /// Routines, events, index operations, transactions of MySQL and MariaDB
    /// (`mysql_statements.rs`).
    MySql,
    /// `PRAGMA`, `DETACH`, `VACUUM`, `REINDEX` of SQLite (`sqlite_statements.rs`).
    Sqlite,
    /// Variables, pivots, extensions, databases, checkpoints of DuckDB
    /// (`duckdb_statements.rs`).
    Duckdb,
}

/// Lexical rules of MySQL and MariaDB: `#` comments, `--` followed by a
/// space, backslash escapes, double quotes for strings (without the
/// `ANSI_QUOTES` mode), backticks for names, `DELIMITER` command of the
/// `mysql` client.
const MYSQL_LEXICAL: LexicalRules = LexicalRules {
    hash_comments: true,
    space_after_dashes: true,
    backslash_escapes: true,
    double_quoted_strings: true,
    identifier_quotes: "`",
    bracket_identifiers: false,
    delimiter_command: true,
    trigger_bodies: false,
    nested_comments: false,
    dollar_quoted_strings: false,
    escape_strings: false,
};

/// MySQL.
static MYSQL: DialectSpec = DialectSpec {
    lexical: MYSQL_LEXICAL,
    parser: || Box::new(mysql_parser::MySqlParserDialect::default()),
    keywords: include_str!("../keywords/mysql.yaml"),
    statements: Statements::MySql,
    tokens: same_tokens,
    values_take_limit: true,
    rows_without_limit: no_rows_without_limit,
    temporary_schema: None,
    attaches: false,
    analyze_maintains: false,
    schemas: true,
    databases_are_schemas: true,
    function_kinds: no_function_kinds,
    own_need: shared_need,
    fixed_options: false,
};

/// MariaDB, read as MySQL with keywords of its own.
static MARIADB: DialectSpec = DialectSpec {
    lexical: MYSQL_LEXICAL,
    parser: || Box::new(mysql_parser::MySqlParserDialect::default()),
    keywords: include_str!("../keywords/mariadb.yaml"),
    statements: Statements::MySql,
    tokens: same_tokens,
    values_take_limit: true,
    rows_without_limit: no_rows_without_limit,
    temporary_schema: None,
    attaches: false,
    analyze_maintains: false,
    schemas: true,
    databases_are_schemas: true,
    function_kinds: no_function_kinds,
    own_need: shared_need,
    fixed_options: false,
};

/// SQLite, as measured on the library Prisme ships (`docs/SQL-COMPARISON.md`,
/// section 6): `--` without a space, no backslash escape, names in double
/// quotes, backticks or square brackets, bodies of the triggers.
static SQLITE: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: true,
        delimiter_command: false,
        trigger_bodies: true,
        nested_comments: false,
        dollar_quoted_strings: false,
        escape_strings: false,
    },
    parser: || Box::new(sqlparser::dialect::SQLiteDialect {}),
    keywords: include_str!("../keywords/sqlite.yaml"),
    statements: Statements::Sqlite,
    tokens: same_tokens,
    values_take_limit: false,
    rows_without_limit: no_rows_without_limit,
    temporary_schema: Some("temp"),
    attaches: true,
    analyze_maintains: true,
    schemas: false,
    databases_are_schemas: false,
    function_kinds: sqlite_pragmas::function_kinds,
    own_need: shared_need,
    fixed_options: true,
};

/// DuckDB, as measured on the library Prisme ships (`docs/SQL-COMPARISON.md`,
/// section 7): `--` without a space, no backslash escape but in an `E`
/// string, names in double quotes or backticks, block comments that nest,
/// strings in dollars. A trigger has a single statement for body. Tables
/// are temporary in the catalog `temp`, and a `LIMIT` follows a `VALUES`.
static DUCKDB: DialectSpec = DialectSpec {
    lexical: LexicalRules {
        hash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: true,
    },
    parser: || Box::new(sqlparser::dialect::DuckDbDialect {}),
    keywords: include_str!("../keywords/duckdb.yaml"),
    statements: Statements::Duckdb,
    tokens: duckdb_tokens::rewrite,
    values_take_limit: true,
    rows_without_limit: duckdb_statements::returns_rows_without_limit,
    temporary_schema: Some("temp"),
    attaches: false,
    analyze_maintains: true,
    schemas: true,
    databases_are_schemas: false,
    function_kinds: duckdb_classify::function_kinds,
    own_need: duckdb_classify::need,
    fixed_options: true,
};

impl Dialect {
    /// Every dialect.
    pub const ALL: [Self; 4] = [Self::MySql, Self::MariaDb, Self::Sqlite, Self::Duckdb];

    /// Description of the dialect.
    pub fn spec(self) -> &'static DialectSpec {
        match self {
            Self::MySql => &MYSQL,
            Self::MariaDb => &MARIADB,
            Self::Sqlite => &SQLITE,
            Self::Duckdb => &DUCKDB,
        }
    }

    /// Lexical rules of the texts of the dialect.
    pub fn lexical_rules(self) -> &'static LexicalRules {
        &self.spec().lexical
    }

    /// `sqlparser` dialect used to parse a query of this dialect.
    fn parser_dialect(self) -> Box<dyn sqlparser::dialect::Dialect> {
        (self.spec().parser)()
    }

    /// Position of the dialect in `ALL`, for the tables kept per dialect.
    fn index(self) -> usize {
        self as usize
    }

    /// Lexical settings of a session that changed none of them: those of
    /// MySQL and MariaDB without their modes, those of SQLite and DuckDB,
    /// which have no others.
    pub fn default_options(self) -> DialectOptions {
        let fixed = self.spec().fixed_options;
        DialectOptions {
            ansi_quotes: fixed,
            no_backslash_escapes: fixed,
        }
    }
}

/// Lexical settings of a session that change how its text reads, read on the
/// source when the session opens (MySQL's modes), or fixed by its engine
/// (SQLite, DuckDB: double quotes for the names, no backslash escapes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DialectOptions {
    /// Do double quotes delimit identifiers, no longer strings (MySQL's
    /// `ANSI_QUOTES` mode, directly or through `ANSI`; always for SQLite)?
    pub ansi_quotes: bool,
    /// Is the backslash an ordinary character in strings, no longer an
    /// escape (MySQL's `NO_BACKSLASH_ESCAPES` mode; always for SQLite)?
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
    /// double quotes for the names under `ANSI_QUOTES`, and no backslash
    /// escape under `NO_BACKSLASH_ESCAPES`.
    pub fn lexical_rules(self) -> LexicalRules {
        let mut rules = *self.dialect.lexical_rules();
        if self.options.ansi_quotes && rules.double_quoted_strings {
            rules.double_quoted_strings = false;
            rules.identifier_quotes = ANSI_IDENTIFIER_QUOTES;
        }
        if self.options.no_backslash_escapes {
            rules.backslash_escapes = false;
        }
        rules
    }

    /// `sqlparser` dialect used to parse a query of the session.
    fn parser_dialect(self) -> Box<dyn sqlparser::dialect::Dialect> {
        match self.dialect {
            Dialect::MySql | Dialect::MariaDb => {
                Box::new(mysql_parser::MySqlParserDialect::new(self.options))
            }
            Dialect::Sqlite | Dialect::Duckdb => self.dialect.parser_dialect(),
        }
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
