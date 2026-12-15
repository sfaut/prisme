//! PostgreSQL statements that `sqlparser` (0.64) does not parse, or misreads,
//! measured on PostgreSQL 12 to 19 (`docs/SQL-COMPARISON.md`, section 8):
//! `DO`, `MOVE`, `CLUSTER`, `REINDEX`, `CHECKPOINT`, `VACUUM` (read by
//! `sqlparser` as the `VACUUM` of Redshift), `PREPARE TRANSACTION`,
//! `ALTER SYSTEM`, `ALTER TABLE ... SET SCHEMA`, `CREATE SCHEMA` with the
//! objects it creates, and `CREATE` of the kinds `sqlparser` does not know
//! (`EVENT TRIGGER`, `PUBLICATION`, `STATISTICS`, `OPERATOR`).
//!
//! Prisme refuses a query it cannot parse, as nothing proves what it does:
//! these statements need their own tree for the write switches (see
//! `docs/V1.md`, section 2.4). They are parsed with the primitives of
//! `sqlparser` (names, statements), on its tokens, as the reference of
//! PostgreSQL writes them (<https://www.postgresql.org/docs/current/sql-commands.html>).
//! What they hold beside the names they write is skipped, parentheses
//! balanced: the body of a `DO`, the options of a `VACUUM`, the definition
//! of an operator hold values or code that runs on the server, never a
//! statement that Prisme reads.
//!
//! A command of `psql` (`\d t`) is no statement of PostgreSQL: its error
//! names it.
//!
//! Workaround: `sqlparser` does not parse these statements (`docs/DEVELOPER.md`, section "Workarounds").

use sqlparser::ast::{ObjectName, Statement};
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use crate::words::{
    expect_end, expect_word, expected, parse_word, parse_words, skip_parentheses, skip_to_end,
    word_is,
};

/// Statement of PostgreSQL that `sqlparser` does not parse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PostgresqlStatement {
    /// `DO [LANGUAGE name] code`: an anonymous block, run on the server.
    Do,
    /// `MOVE [direction] [FROM | IN] cursor`.
    Move,
    /// `CLUSTER [(options)] [VERBOSE] [table [USING index]]`.
    Cluster,
    /// `REINDEX [(options)] {INDEX | TABLE | SCHEMA | DATABASE | SYSTEM}
    /// [CONCURRENTLY] name`.
    Reindex,
    /// `CHECKPOINT`.
    Checkpoint,
    /// `VACUUM [(options)] [FULL] [FREEZE] [VERBOSE] [ANALYZE] [tables]`.
    Vacuum,
    /// `PREPARE TRANSACTION 'id'`: the transaction kept for a later
    /// `COMMIT PREPARED`.
    PrepareTransaction,
    /// `ALTER SYSTEM {SET | RESET} ...`: the configuration of the server.
    AlterSystem,
    /// `ALTER TABLE [IF EXISTS] name SET SCHEMA schema`.
    AlterTableSetSchema {
        /// The table moved.
        name: ObjectName,
    },
    /// `CREATE SCHEMA ... ` followed by the objects it creates
    /// (`CREATE TABLE`, `CREATE VIEW`, `CREATE INDEX`, `CREATE SEQUENCE`,
    /// `CREATE TRIGGER`, `GRANT`).
    CreateSchema {
        /// The statements of the objects, in order.
        elements: Vec<Statement>,
    },
    /// `CREATE EVENT TRIGGER name ON event ... EXECUTE FUNCTION f()`.
    CreateEventTrigger,
    /// `CREATE PUBLICATION name ...`.
    CreatePublication,
    /// `CREATE STATISTICS [IF NOT EXISTS] [name] ... ON ... FROM table`.
    CreateStatistics,
    /// `CREATE OPERATOR name (definition)`.
    CreateOperator,
}

/// Statements whose words are all skipped, by their first words: what they
/// do is told by these words alone.
const SKIPPED: &[(&[&str], PostgresqlStatement)] = &[
    (&["MOVE"], PostgresqlStatement::Move),
    (&["CLUSTER"], PostgresqlStatement::Cluster),
    (&["REINDEX"], PostgresqlStatement::Reindex),
    (&["VACUUM"], PostgresqlStatement::Vacuum),
    (&["ALTER", "SYSTEM"], PostgresqlStatement::AlterSystem),
    (
        &["CREATE", "EVENT", "TRIGGER"],
        PostgresqlStatement::CreateEventTrigger,
    ),
    (
        &["CREATE", "PUBLICATION"],
        PostgresqlStatement::CreatePublication,
    ),
    (
        &["CREATE", "STATISTICS"],
        PostgresqlStatement::CreateStatistics,
    ),
];

/// Parses a PostgreSQL statement of this module at the position of the
/// parser: `None` (nothing consumed) if the statement starts with none of
/// their words.
pub(crate) fn parse_postgresql_statement(
    parser: &mut Parser,
) -> Option<Result<PostgresqlStatement, ParserError>> {
    let words = |words: &[&str]| words.iter().enumerate().all(|(n, w)| word_is(parser, n, w));
    if let Some((_, statement)) = SKIPPED.iter().find(|(first, _)| words(first)) {
        return Some(skip_to_end(parser).map(|_| statement.clone()));
    }
    let parse: fn(&mut Parser) -> Result<PostgresqlStatement, ParserError> = if words(&["DO"]) {
        do_block
    } else if words(&["CHECKPOINT"]) {
        checkpoint
    } else if words(&["PREPARE", "TRANSACTION"]) {
        prepare_transaction
    } else if is_alter_table_set_schema(parser) {
        alter_table_set_schema
    } else if words(&["CREATE", "SCHEMA"]) && creates_elements(parser) {
        create_schema
    } else if words(&["CREATE", "OPERATOR"]) && !is_operator_class(parser) {
        create_operator
    } else if parser.peek_token_ref().token == Token::Backslash {
        return Some(psql_command(parser));
    } else {
        return None;
    };
    Some(parse(parser).and_then(|statement| {
        expect_end(parser)?;
        Ok(statement)
    }))
}

/// `DO [LANGUAGE name] code [LANGUAGE name]`: the code is a string.
fn do_block(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "DO")?;
    let language = |parser: &mut Parser| -> Result<(), ParserError> {
        if parse_word(parser, "LANGUAGE") {
            parser.parse_identifier()?;
        }
        Ok(())
    };
    language(parser)?;
    match parser.next_token().token {
        Token::SingleQuotedString(_)
        | Token::DollarQuotedString(_)
        | Token::EscapedStringLiteral(_) => {}
        _ => {
            parser.prev_token();
            return expected(parser, "the code of the block, as a string");
        }
    }
    language(parser)?;
    Ok(PostgresqlStatement::Do)
}

/// `CHECKPOINT`.
fn checkpoint(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "CHECKPOINT")?;
    Ok(PostgresqlStatement::Checkpoint)
}

/// `PREPARE TRANSACTION 'id'`.
fn prepare_transaction(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "PREPARE")?;
    expect_word(parser, "TRANSACTION")?;
    parser.parse_literal_string()?;
    Ok(PostgresqlStatement::PrepareTransaction)
}

/// Does the statement start with `ALTER TABLE [IF EXISTS] [ONLY] name SET
/// SCHEMA`?
fn is_alter_table_set_schema(parser: &Parser) -> bool {
    if !(word_is(parser, 0, "ALTER") && word_is(parser, 1, "TABLE")) {
        return false;
    }
    let mut n = 2;
    if word_is(parser, n, "IF") && word_is(parser, n + 1, "EXISTS") {
        n += 2;
    }
    if word_is(parser, n, "ONLY") {
        n += 1;
    }
    // The name, its parts separated by periods.
    n += 1;
    while parser.peek_nth_token_ref(n).token == Token::Period {
        n += 2;
    }
    word_is(parser, n, "SET") && word_is(parser, n + 1, "SCHEMA")
}

/// `ALTER TABLE [IF EXISTS] [ONLY] name SET SCHEMA schema`.
fn alter_table_set_schema(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "ALTER")?;
    expect_word(parser, "TABLE")?;
    parse_words(parser, &["IF", "EXISTS"]);
    parse_word(parser, "ONLY");
    let name = parser.parse_object_name(false)?;
    expect_word(parser, "SET")?;
    expect_word(parser, "SCHEMA")?;
    parser.parse_identifier()?;
    Ok(PostgresqlStatement::AlterTableSetSchema { name })
}

/// Does the `CREATE SCHEMA` create objects, a `CREATE` or a `GRANT`
/// following its name or its `AUTHORIZATION`?
fn creates_elements(parser: &Parser) -> bool {
    (2..)
        .map(|n| &parser.peek_nth_token_ref(n).token)
        .take_while(|token| !matches!(token, Token::SemiColon | Token::EOF))
        .any(|token| {
            matches!(token, Token::Word(word) if word.quote_style.is_none()
                && (word.value.eq_ignore_ascii_case("CREATE") || word.value.eq_ignore_ascii_case("GRANT")))
        })
}

/// `CREATE SCHEMA [IF NOT EXISTS] {name [AUTHORIZATION role] | AUTHORIZATION
/// role} element...`: each element is a statement.
fn create_schema(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "CREATE")?;
    expect_word(parser, "SCHEMA")?;
    parse_words(parser, &["IF", "NOT", "EXISTS"]);
    if !word_is(parser, 0, "AUTHORIZATION") {
        parser.parse_identifier()?;
    }
    if parse_word(parser, "AUTHORIZATION") {
        parser.parse_identifier()?;
    }
    let mut elements = Vec::new();
    while word_is(parser, 0, "CREATE") || word_is(parser, 0, "GRANT") {
        elements.push(parser.parse_statement()?);
    }
    if elements.is_empty() {
        return expected(parser, "CREATE or GRANT");
    }
    Ok(PostgresqlStatement::CreateSchema { elements })
}

/// Does the statement start with `CREATE OPERATOR CLASS` or
/// `CREATE OPERATOR FAMILY`, which `sqlparser` parses?
fn is_operator_class(parser: &Parser) -> bool {
    word_is(parser, 2, "CLASS") || word_is(parser, 2, "FAMILY")
}

/// `CREATE OPERATOR name (definition)`: the name is made of the characters
/// of an operator, which the tokenizer of `sqlparser` may cut into several
/// tokens (`===` into `==` and `=`).
fn create_operator(parser: &mut Parser) -> Result<PostgresqlStatement, ParserError> {
    expect_word(parser, "CREATE")?;
    expect_word(parser, "OPERATOR")?;
    while !matches!(
        parser.peek_token_ref().token,
        Token::LParen | Token::SemiColon | Token::EOF
    ) {
        parser.advance_token();
    }
    if parser.peek_token_ref().token != Token::LParen {
        return expected(parser, "(");
    }
    skip_parentheses(parser)?;
    Ok(PostgresqlStatement::CreateOperator)
}

/// Error of a command of `psql` (`\d t`), which the server does not know.
fn psql_command<T>(parser: &mut Parser) -> Result<T, ParserError> {
    parser.advance_token();
    let name = match &parser.peek_token_ref().token {
        Token::Word(word) => word.value.clone(),
        _ => String::new(),
    };
    Err(ParserError::ParserError(format!(
        "\\{name} is a command of psql, not a statement of PostgreSQL"
    )))
}
