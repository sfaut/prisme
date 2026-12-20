//! What a dialect does its own way (`DialectRules`), beside what describes
//! it as data (`DialectSpec`): the parser of its texts, the statements
//! `sqlparser` misses, and the needs of its statements. Each dialect
//! implements it in its folder (`mysql`, `sqlite`, `duckdb`); a default
//! method is the rule the dialects share, which a dialect only writes again
//! where it differs.

use sqlparser::ast::Statement;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::TokenWithSpan;

use crate::classify::{Need, WriteKind};
use crate::parse::Parsed;
use crate::temporary::TableName;
use crate::{Dialect, DialectOptions};

/// Rules of a dialect.
pub(crate) trait DialectRules: Sync {
    /// `sqlparser` dialect that parses its texts, in the lexical settings
    /// `options` of a session (the modes of MySQL).
    fn parser(&self, options: DialectOptions) -> Box<dyn sqlparser::dialect::Dialect>;

    /// Parses the statement at the position of `parser`, up to its `;` or
    /// the end of the text, with the statements of `dialect` that
    /// `sqlparser` misses.
    ///
    /// # Errors
    ///
    /// Returns the error of a statement not understood.
    fn parse_statement(&self, parser: &mut Parser, dialect: Dialect)
    -> Result<Parsed, ParserError>;

    /// Tokens of a text rewritten into a form `sqlparser` parses, before
    /// they are parsed; unchanged by default.
    fn rewrite_tokens(&self, tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
        tokens
    }

    /// Does the statement, other than a query, return rows that no `LIMIT`
    /// can follow (`DESCRIBE`, `SHOW`, `CALL` of DuckDB)? Its reading then
    /// stops by itself after the extra row. None by default.
    fn rows_without_limit(&self, _statement: &Parsed) -> bool {
        false
    }

    /// Kinds of the functions the statement calls, by their role
    /// (`pragma_optimize` of SQLite, `checkpoint` of DuckDB); `None` if one
    /// of them is refused. No function writes by default.
    fn function_kinds(&self, _statement: &Parsed) -> Option<Vec<WriteKind>> {
        Some(Vec::new())
    }

    /// Does the statement run statements beside itself, whose results and
    /// writes its text does not tell: an `EXECUTE` of a statement prepared,
    /// by default, and the compound statements of a dialect that has them.
    fn runs_other_statements(&self, statement: &Parsed) -> bool {
        executes_prepared(statement)
    }

    /// What the statement needs in `dialect`, `None` when the rules shared
    /// by the dialects apply, as by default; `temporary` tells the
    /// temporary tables of the connection.
    fn need(
        &self,
        _statement: &Parsed,
        _dialect: Dialect,
        _temporary: &dyn Fn(&TableName) -> bool,
    ) -> Option<Need> {
        None
    }
}

/// Is the statement an `EXECUTE` of a statement prepared, which runs the text
/// of its `PREPARE`?
pub(crate) fn executes_prepared(statement: &Parsed) -> bool {
    matches!(statement, Parsed::Sql(Statement::Execute { .. }))
}
