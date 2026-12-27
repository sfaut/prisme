//! DuckDB statements that `sqlparser` (0.64) does not parse, or misreads,
//! measured on DuckDB 2.0.1 (`docs/reference/SQL-COMPARISON.md`, section 7): variables
//! (`SET VARIABLE`), `RESET` with a scope, `PIVOT` and `UNPIVOT` as
//! statements, `SUMMARIZE`, `COMMENT ON`, `CREATE TRIGGER`, `DROP MACRO`,
//! `ALTER SEQUENCE`, `ATTACH` with its options, `CONNECT`, the installation
//! of extensions, `COPY FROM DATABASE`, `EXPORT DATABASE`, `IMPORT DATABASE`,
//! `CHECKPOINT`, `VACUUM`, and `PRAGMA` with several arguments.
//!
//! Prisme refuses a query it cannot parse, as nothing proves what it does:
//! these statements need their own tree for the write switches (see
//! `docs/roadmaps/V1.md`, section 2.4). They are parsed with the primitives of
//! `sqlparser` (names, queries, table factors), on its tokens, as the grammar
//! of DuckDB writes them (<https://duckdb.org/docs/2.0/sql/statements/overview>).
//! The options in parentheses (`ATTACH ... (READ_ONLY)`,
//! `EXPORT DATABASE ... (FORMAT parquet)`) and the clauses after the source
//! of a `PIVOT` hold values and expressions, never a statement: they are
//! skipped, parentheses balanced.
//!
//! Workaround: `sqlparser` does not parse these statements (`docs/guides/DEVELOPER.md`, section
//! "Workarounds").

use sqlparser::ast::{ObjectName, Query, Statement, TableFactor};
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use crate::words::{
    expect_end, expect_word, expected, parse_word, parse_words, skip_parentheses, skip_to_end,
    word_is,
};

/// Statement of DuckDB that `sqlparser` does not parse.
#[derive(Debug, Clone, PartialEq)]
pub enum DuckdbStatement {
    /// `SET VARIABLE name = value`, `RESET VARIABLE name`: a variable of the
    /// connection.
    Variable,
    /// `RESET {LOCAL | SESSION | GLOBAL} name`.
    Reset {
        /// `GLOBAL`: the setting of the whole instance.
        global: bool,
        /// Name of the setting, in lowercase.
        name: String,
    },
    /// `PIVOT`, `PIVOT_WIDER`, `UNPIVOT`, `PIVOT_LONGER` as a statement.
    Pivot {
        /// Its source when it is a query (`PIVOT (SELECT ...) ON ...`).
        source: Option<Box<Query>>,
        /// Does it end with a `LIMIT` of its own?
        limit: bool,
    },
    /// `SUMMARIZE table`, `SUMMARIZE query`.
    Summarize {
        /// The query summarized, `None` for a table.
        query: Option<Box<Query>>,
    },
    /// `COMMENT ON kind name IS text`.
    Comment {
        /// Kind of the object commented.
        object: CommentObject,
    },
    /// `CREATE [OR REPLACE] [TEMP] TRIGGER ...`.
    CreateTrigger,
    /// `DROP MACRO [TABLE] [IF EXISTS] name`.
    DropMacro,
    /// `ALTER SEQUENCE name ...`.
    AlterSequence,
    /// `ATTACH [OR REPLACE] [DATABASE] [IF NOT EXISTS] path [AS alias] [(options)]`.
    Attach {
        /// Does it ask to write the database, whatever the mode of the
        /// instance (`READ_WRITE`, `READ_ONLY false`)? Not for a database
        /// in memory, which holds no file.
        for_writing: bool,
    },
    /// `CONNECT path [AS alias] [(options)]`.
    Connect,
    /// `[FORCE] INSTALL name [FROM repository] [VERSION version]`,
    /// `UPDATE EXTENSIONS [(names)]`.
    Install,
    /// `COPY FROM DATABASE source TO target`.
    CopyFromDatabase,
    /// `EXPORT DATABASE [catalog TO] folder [(options)]`.
    ExportDatabase,
    /// `IMPORT DATABASE folder`.
    ImportDatabase,
    /// `[FORCE] CHECKPOINT [catalog]`.
    Checkpoint,
    /// `PRAGMA name(arguments)`: a call of a pragma function, its arguments
    /// values (`PRAGMA create_fts_index('t', 'id', 'body')`).
    PragmaCall {
        /// Name of the pragma, in lowercase.
        name: String,
    },
    /// `VACUUM [ANALYZE] [table [(columns)]]`.
    Vacuum,
}

/// Does the statement, other than a query, return rows that no `LIMIT` can
/// follow? `DESCRIBE`, `EXPLAIN`, `SHOW`, `SUMMARIZE`, `CALL`, `PRAGMA`,
/// `EXECUTE` (measured, `docs/reference/SQL-COMPARISON.md`, section 7): their reading
/// stops by itself after the extra row. `PIVOT` takes a `LIMIT`, as a query.
pub(crate) fn returns_rows_without_limit(statement: &crate::parse::Parsed) -> bool {
    use crate::parse::Parsed;
    match statement {
        Parsed::Duckdb(DuckdbStatement::Summarize { .. } | DuckdbStatement::PragmaCall { .. }) => {
            true
        }
        Parsed::Sql(statement) => matches!(
            statement,
            Statement::ExplainTable { .. }
                | Statement::Explain { .. }
                | Statement::ShowFunctions { .. }
                | Statement::ShowVariable { .. }
                | Statement::ShowVariables { .. }
                | Statement::ShowColumns { .. }
                | Statement::ShowCatalogs { .. }
                | Statement::ShowDatabases { .. }
                | Statement::ShowSchemas { .. }
                | Statement::ShowObjects(_)
                | Statement::ShowTables { .. }
                | Statement::ShowViews { .. }
                | Statement::Call(_)
                | Statement::Pragma { .. }
                | Statement::Execute { .. }
        ),
        _ => false,
    }
}

/// Kind of the object of a `COMMENT ON`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentObject {
    /// `TABLE`.
    Table,
    /// `COLUMN`.
    Column,
    /// `VIEW`.
    View,
    /// `MACRO`, `MACRO TABLE`.
    Macro,
    /// `SEQUENCE`.
    Sequence,
    /// `INDEX`.
    Index,
    /// `TYPE`.
    Type,
    /// `SCHEMA`.
    Schema,
}

/// Parses a DuckDB statement of this module at the position of the parser:
/// `None` (nothing consumed) if the statement starts with none of their
/// words.
pub(crate) fn parse_duckdb_statement(
    parser: &mut Parser,
) -> Option<Result<DuckdbStatement, ParserError>> {
    let words = |words: &[&str]| words.iter().enumerate().all(|(n, w)| word_is(parser, n, w));
    let parse: fn(&mut Parser) -> Result<DuckdbStatement, ParserError> =
        if words(&["SET", "VARIABLE"]) || words(&["RESET", "VARIABLE"]) {
            variable
        } else if words(&["RESET"])
            && ["LOCAL", "SESSION", "GLOBAL"]
                .iter()
                .any(|scope| word_is(parser, 1, scope))
        {
            reset
        } else if ["PIVOT", "PIVOT_WIDER", "UNPIVOT", "PIVOT_LONGER"]
            .iter()
            .any(|word| word_is(parser, 0, word))
        {
            pivot
        } else if words(&["SUMMARIZE"]) {
            summarize
        } else if words(&["COMMENT", "ON"]) {
            comment
        } else if is_create_trigger(parser) {
            create_trigger
        } else if words(&["DROP", "MACRO"]) {
            drop_macro
        } else if words(&["ALTER", "SEQUENCE"]) {
            alter_sequence
        } else if words(&["ATTACH"]) {
            attach
        } else if words(&["CONNECT"]) {
            connect
        } else if words(&["INSTALL"])
            || words(&["FORCE", "INSTALL"])
            || is_update_extensions(parser)
        {
            install
        } else if words(&["COPY", "FROM", "DATABASE"]) {
            copy_from_database
        } else if words(&["EXPORT", "DATABASE"]) {
            export_database
        } else if words(&["IMPORT", "DATABASE"]) {
            import_database
        } else if words(&["CHECKPOINT"]) || words(&["FORCE", "CHECKPOINT"]) {
            checkpoint
        } else if words(&["VACUUM"]) {
            vacuum
        } else if words(&["PRAGMA"])
            && matches!(parser.peek_nth_token_ref(1).token, Token::Word(_))
            && parser.peek_nth_token_ref(2).token == Token::LParen
        {
            pragma_call
        } else {
            return None;
        };
    Some(parse(parser).and_then(|statement| {
        expect_end(parser)?;
        Ok(statement)
    }))
}

/// Does the statement start with `CREATE [OR REPLACE] [TEMP | TEMPORARY] TRIGGER`?
fn is_create_trigger(parser: &Parser) -> bool {
    if !word_is(parser, 0, "CREATE") {
        return false;
    }
    let mut n = 1;
    if word_is(parser, n, "OR") && word_is(parser, n + 1, "REPLACE") {
        n += 2;
    }
    if word_is(parser, n, "TEMP") || word_is(parser, n, "TEMPORARY") {
        n += 1;
    }
    word_is(parser, n, "TRIGGER")
}

/// Does the statement start with `UPDATE EXTENSIONS`, followed by its end
/// or by the list of the extensions? `UPDATE extensions SET ...` updates a
/// table.
fn is_update_extensions(parser: &Parser) -> bool {
    word_is(parser, 0, "UPDATE")
        && word_is(parser, 1, "EXTENSIONS")
        && matches!(
            parser.peek_nth_token_ref(2).token,
            Token::SemiColon | Token::EOF | Token::LParen
        )
}

/// `SET VARIABLE name = value`, `RESET VARIABLE name`.
fn variable(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    let set = parse_word(parser, "SET");
    if !set {
        expect_word(parser, "RESET")?;
    }
    expect_word(parser, "VARIABLE")?;
    parser.parse_identifier()?;
    if set {
        if !parser.consume_token(&Token::Eq) {
            expect_word(parser, "TO")?;
        }
        parser.parse_expr()?;
    }
    Ok(DuckdbStatement::Variable)
}

/// `RESET {LOCAL | SESSION | GLOBAL} name`.
fn reset(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    expect_word(parser, "RESET")?;
    let global = parse_word(parser, "GLOBAL");
    if !global && !parse_word(parser, "SESSION") {
        expect_word(parser, "LOCAL")?;
    }
    let name = parser.parse_identifier()?.value.to_ascii_lowercase();
    Ok(DuckdbStatement::Reset { global, name })
}

/// `PIVOT source ON ... [USING ...] [GROUP BY ...] [ORDER BY ...] [LIMIT ...]`,
/// `UNPIVOT source ON ... INTO NAME ... VALUE ...`: the source, a table, a
/// table function or a query, then clauses of expressions.
fn pivot(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    let source = match parser.parse_table_factor()? {
        TableFactor::Derived { subquery, .. } => Some(subquery),
        _ => None,
    };
    if !word_is(parser, 0, "ON") {
        return expected(parser, "ON");
    }
    let limit = skip_to_end(parser)?;
    Ok(DuckdbStatement::Pivot { source, limit })
}

/// `SUMMARIZE table`, `SUMMARIZE query`.
fn summarize(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    expect_word(parser, "SUMMARIZE")?;
    let query = ["SELECT", "FROM", "WITH", "VALUES"]
        .iter()
        .any(|word| word_is(parser, 0, word))
        || parser.peek_token_ref().token == Token::LParen;
    if query {
        return Ok(DuckdbStatement::Summarize {
            query: Some(parser.parse_query()?),
        });
    }
    parser.parse_table_factor()?;
    Ok(DuckdbStatement::Summarize { query: None })
}

/// `COMMENT ON kind name IS {text | NULL}`.
fn comment(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    let object = if parse_word(parser, "TABLE") {
        CommentObject::Table
    } else if parse_word(parser, "COLUMN") {
        CommentObject::Column
    } else if parse_word(parser, "VIEW") {
        CommentObject::View
    } else if parse_word(parser, "MACRO") {
        parse_word(parser, "TABLE");
        CommentObject::Macro
    } else if parse_word(parser, "SEQUENCE") {
        CommentObject::Sequence
    } else if parse_word(parser, "INDEX") {
        CommentObject::Index
    } else if parse_word(parser, "TYPE") {
        CommentObject::Type
    } else if parse_word(parser, "SCHEMA") {
        CommentObject::Schema
    } else {
        return expected(parser, "the kind of the object commented");
    };
    parser.parse_object_name(false)?;
    expect_word(parser, "IS")?;
    if !parse_word(parser, "NULL") {
        parser.parse_literal_string()?;
    }
    Ok(DuckdbStatement::Comment { object })
}

/// `CREATE [OR REPLACE] [TEMP] TRIGGER ...`: refused whatever it holds,
/// its words are skipped.
fn create_trigger(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    skip_to_end(parser)?;
    Ok(DuckdbStatement::CreateTrigger)
}

/// `DROP MACRO [TABLE] [IF EXISTS] name`.
fn drop_macro(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    parse_word(parser, "TABLE");
    parse_words(parser, &["IF", "EXISTS"]);
    parser.parse_object_name(false)?;
    parse_word(parser, "CASCADE");
    Ok(DuckdbStatement::DropMacro)
}

/// `ALTER SEQUENCE [IF EXISTS] name options`: the options are values.
fn alter_sequence(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    parse_words(parser, &["IF", "EXISTS"]);
    parser.parse_object_name(false)?;
    skip_to_end(parser)?;
    Ok(DuckdbStatement::AlterSequence)
}

/// `ATTACH [OR REPLACE] [DATABASE] [IF NOT EXISTS] path [AS alias] [(options)]`.
fn attach(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parse_words(parser, &["OR", "REPLACE"]);
    parse_word(parser, "DATABASE");
    parse_words(parser, &["IF", "NOT", "EXISTS"]);
    let in_memory = matches!(
        &parser.peek_token_ref().token,
        Token::SingleQuotedString(path) if path.starts_with(":memory:")
    );
    name_and_alias(parser)?;
    let options = parser.index();
    skip_parentheses(parser)?;
    let written: Vec<Token> = (options..parser.index())
        .map(|index| parser.token_at(index).token.clone())
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    Ok(DuckdbStatement::Attach {
        for_writing: !in_memory && asks_to_write(&written),
    })
}

/// Do the options of an `ATTACH`, `(READ_WRITE, TYPE duckdb)`, ask to write
/// the database? An option without a value is true; a value that is no
/// known "false" counts as true for `READ_WRITE`, and as false for
/// `READ_ONLY`, so that what is not understood is refused.
fn asks_to_write(options: &[Token]) -> bool {
    let inside = options.get(1..options.len().saturating_sub(1));
    inside
        .unwrap_or_default()
        .split(|token| *token == Token::Comma)
        .any(|option| {
            let Some((Token::Word(name), value)) = option.split_first() else {
                return false;
            };
            let value = value.iter().find(|token| **token != Token::Eq);
            let text = value.map(|token| match token {
                Token::SingleQuotedString(text) => text.to_ascii_lowercase(),
                token => token.to_string().to_ascii_lowercase(),
            });
            let is = |known: [&str; 4]| text.as_deref().is_some_and(|text| known.contains(&text));
            match name.value.to_ascii_lowercase().as_str() {
                "read_write" | "readwrite" => !is(["false", "0", "off", "no"]),
                "read_only" | "readonly" => text.is_some() && !is(["true", "1", "on", "yes"]),
                _ => false,
            }
        })
}

/// `CONNECT path [AS alias] [(options)]`.
fn connect(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    database_location(parser)?;
    Ok(DuckdbStatement::Connect)
}

/// `path [AS alias] [(options)]` of an `ATTACH` or a `CONNECT`.
fn database_location(parser: &mut Parser) -> Result<(), ParserError> {
    name_and_alias(parser)?;
    skip_parentheses(parser)
}

/// `path [AS alias]`.
fn name_and_alias(parser: &mut Parser) -> Result<(), ParserError> {
    name_or_string(parser)?;
    if parse_word(parser, "AS") {
        parser.parse_identifier()?;
    }
    Ok(())
}

/// `[FORCE] INSTALL name [FROM repository] [VERSION version]`,
/// `UPDATE EXTENSIONS [(names)]`.
fn install(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    if parse_words(parser, &["UPDATE", "EXTENSIONS"]) {
        skip_parentheses(parser)?;
        return Ok(DuckdbStatement::Install);
    }
    parse_word(parser, "FORCE");
    expect_word(parser, "INSTALL")?;
    name_or_string(parser)?;
    if parse_word(parser, "FROM") {
        name_or_string(parser)?;
    }
    if parse_word(parser, "VERSION") {
        name_or_string(parser)?;
    }
    Ok(DuckdbStatement::Install)
}

/// `COPY FROM DATABASE source TO target`.
fn copy_from_database(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    for _ in 0..3 {
        parser.advance_token();
    }
    parser.parse_identifier()?;
    expect_word(parser, "TO")?;
    parser.parse_identifier()?;
    Ok(DuckdbStatement::CopyFromDatabase)
}

/// `EXPORT DATABASE [catalog TO] folder [(options)]`.
fn export_database(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    if word_is(parser, 1, "TO") {
        parser.parse_identifier()?;
        parser.advance_token();
    }
    name_or_string(parser)?;
    skip_parentheses(parser)?;
    Ok(DuckdbStatement::ExportDatabase)
}

/// `IMPORT DATABASE folder`.
fn import_database(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    name_or_string(parser)?;
    Ok(DuckdbStatement::ImportDatabase)
}

/// `[FORCE] CHECKPOINT [catalog]`.
fn checkpoint(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parse_word(parser, "FORCE");
    expect_word(parser, "CHECKPOINT")?;
    if !matches!(parser.peek_token_ref().token, Token::SemiColon | Token::EOF) {
        parser.parse_identifier()?;
    }
    Ok(DuckdbStatement::Checkpoint)
}

/// `VACUUM [ANALYZE] [table [(columns)]]`.
fn vacuum(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    parse_word(parser, "ANALYZE");
    if !matches!(parser.peek_token_ref().token, Token::SemiColon | Token::EOF) {
        let _: ObjectName = parser.parse_object_name(false)?;
        skip_parentheses(parser)?;
    }
    Ok(DuckdbStatement::Vacuum)
}

/// A name or a string, keywords included (`INSTALL json`, `ATTACH 'a.db'`).
fn name_or_string(parser: &mut Parser) -> Result<(), ParserError> {
    match parser.peek_token_ref().token {
        Token::Word(_)
        | Token::SingleQuotedString(_)
        | Token::DoubleQuotedString(_)
        | Token::EscapedStringLiteral(_)
        | Token::DollarQuotedString(_) => {
            parser.advance_token();
            Ok(())
        }
        _ => expected(parser, "a name or a string"),
    }
}

/// `PRAGMA name(arguments)`.
fn pragma_call(parser: &mut Parser) -> Result<DuckdbStatement, ParserError> {
    parser.advance_token();
    let name = parser.parse_identifier()?.value.to_ascii_lowercase();
    skip_parentheses(parser)?;
    Ok(DuckdbStatement::PragmaCall { name })
}

#[cfg(test)]
mod tests {
    use sqlparser::dialect::DuckDbDialect;

    use super::*;

    /// Parses `sql` as a statement of this module.
    fn parse(sql: &str) -> Option<Result<DuckdbStatement, ParserError>> {
        let dialect = DuckDbDialect {};
        let mut parser = Parser::new(&dialect).try_with_sql(sql).unwrap();
        parse_duckdb_statement(&mut parser)
    }

    /// Parses `sql`, which must be understood.
    fn parsed(sql: &str) -> DuckdbStatement {
        parse(sql)
            .unwrap_or_else(|| panic!("not a statement of the module: {sql}"))
            .unwrap_or_else(|error| panic!("{sql}: {error}"))
    }

    #[test]
    fn reads_the_statements_sqlparser_misses() {
        use DuckdbStatement::*;
        for (sql, statement) in [
            ("SET VARIABLE x = 1", Variable),
            ("set variable x to [1, 2]", Variable),
            ("RESET VARIABLE x", Variable),
            (
                "RESET GLOBAL Threads",
                Reset {
                    global: true,
                    name: "threads".to_string(),
                },
            ),
            (
                "RESET SESSION TimeZone",
                Reset {
                    global: false,
                    name: "timezone".to_string(),
                },
            ),
            (
                "COMMENT ON COLUMN t.a IS 'x'",
                Comment {
                    object: CommentObject::Column,
                },
            ),
            (
                "COMMENT ON MACRO TABLE m IS NULL",
                Comment {
                    object: CommentObject::Macro,
                },
            ),
            (
                "CREATE OR REPLACE TEMP TRIGGER g AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (NEW.a)",
                CreateTrigger,
            ),
            ("DROP MACRO TABLE IF EXISTS m", DropMacro),
            ("DROP MACRO m", DropMacro),
            ("ALTER SEQUENCE s RESTART WITH 1", AlterSequence),
            (
                "ATTACH 'ducklake:x.ducklake' AS l (DATA_PATH 'd')",
                Attach { for_writing: false },
            ),
            (
                "ATTACH OR REPLACE 'a.duckdb' AS a",
                Attach { for_writing: false },
            ),
            (
                "ATTACH DATABASE IF NOT EXISTS 'a.db' AS a (TYPE sqlite, READ_ONLY)",
                Attach { for_writing: false },
            ),
            ("CONNECT 'quack:host' AS r", Connect),
            ("INSTALL h3 FROM community", Install),
            ("FORCE INSTALL httpfs", Install),
            ("INSTALL spatial VERSION 'v1'", Install),
            ("INSTALL json", Install),
            ("UPDATE EXTENSIONS", Install),
            ("UPDATE EXTENSIONS (httpfs, spatial)", Install),
            ("COPY FROM DATABASE a TO b", CopyFromDatabase),
            ("EXPORT DATABASE 'dir' (FORMAT parquet)", ExportDatabase),
            ("EXPORT DATABASE shop TO 'dir'", ExportDatabase),
            ("IMPORT DATABASE 'dir'", ImportDatabase),
            ("CHECKPOINT", Checkpoint),
            ("FORCE CHECKPOINT shop", Checkpoint),
            ("VACUUM", Vacuum),
            ("VACUUM ANALYZE t (a, b)", Vacuum),
            (
                "PRAGMA create_fts_index('t', 'id', 'body')",
                PragmaCall {
                    name: "create_fts_index".to_string(),
                },
            ),
        ] {
            assert_eq!(parsed(sql), statement, "{sql}");
        }
    }

    #[test]
    fn reads_pivot_and_summarize_with_their_source() {
        let DuckdbStatement::Pivot { source, limit } = parsed("PIVOT t ON a USING sum(b)") else {
            panic!("not a pivot");
        };
        assert!(source.is_none() && !limit);
        let DuckdbStatement::Pivot { source, limit } =
            parsed("PIVOT (SELECT * FROM t) ON a IN (1, 2) USING sum(b) GROUP BY c LIMIT 3")
        else {
            panic!("not a pivot");
        };
        assert!(source.is_some() && limit);
        assert!(matches!(
            parsed("UNPIVOT t ON a, b INTO NAME n VALUE v"),
            DuckdbStatement::Pivot { .. }
        ));
        assert_eq!(
            parsed("SUMMARIZE t"),
            DuckdbStatement::Summarize { query: None }
        );
        assert!(matches!(
            parsed("SUMMARIZE SELECT * FROM t LIMIT 1"),
            DuckdbStatement::Summarize { query: Some(_) }
        ));
        assert!(matches!(
            parsed("SUMMARIZE FROM 'a.csv'"),
            DuckdbStatement::Summarize { query: Some(_) }
        ));
    }

    #[test]
    fn refuses_a_malformed_statement() {
        for sql in [
            "SET VARIABLE x",
            "COMMENT ON FUNCTION f IS 'x'",
            "COMMENT ON TABLE t",
            "ATTACH",
            "ATTACH 'a' (READ_ONLY",
            "COPY FROM DATABASE a",
            "PIVOT t USING sum(b)",
            "CHECKPOINT a b",
        ] {
            assert!(parse(sql).unwrap().is_err(), "{sql}");
        }
    }

    #[test]
    fn leaves_the_other_statements_to_sqlparser() {
        for sql in [
            "SELECT 1",
            "SET threads = 4",
            "RESET threads",
            "DROP TABLE t",
            "COPY t TO 'a.csv'",
            "UPDATE extensions SET a = 1",
            "CREATE TABLE trigger_log (a INTEGER)",
            "DETACH a",
            "USE a",
        ] {
            assert!(parse(sql).is_none(), "{sql}");
        }
    }
}
