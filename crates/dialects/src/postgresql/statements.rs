//! PostgreSQL statements that Prisme parses itself, `sqlparser` (0.64)
//! parsing them in part or not at all, measured on PostgreSQL 12 to 19 on a
//! form or more of each command that psql lists (`\h`;
//! `tests/fixtures/postgresql/commands.sql`,
//! `docs/reference/SQL-COMPARISON.md`, section 8):
//!
//! - the statements on an object: every `CREATE`, `ALTER`, `COMMENT ON` and
//!   `SECURITY LABEL`, and the `DROP` of the kinds whose names nothing else
//!   reads (`DROP TABLE`, `VIEW`, `INDEX`, `FUNCTION`, `PROCEDURE`, `SCHEMA`
//!   and `DATABASE` stay with `sqlparser`, for the guard of the qualified
//!   names and the following of the current database): their action and the
//!   kind of their object (`PgObject`, from a table of their words), the
//!   names Prisme needs (temporary objects, a table renamed), and the query
//!   of a `CREATE TABLE ... AS`, whose writes count (a
//!   `WITH x AS (DELETE ... RETURNING *)` in it deletes);
//! - `GRANT`, `REVOKE`, `REASSIGN OWNED`, `DROP OWNED`;
//! - `DO`, `MOVE`, `FETCH`, `CLUSTER`, `REINDEX`, `REPACK`, `CHECKPOINT`,
//!   `VACUUM`, `ANALYZE`, `PREPARE TRANSACTION`, `COMMIT PREPARED`,
//!   `ROLLBACK PREPARED`, `IMPORT FOREIGN SCHEMA`, `SET CONSTRAINTS`,
//!   `WAIT FOR`, and the settings `SET SCHEMA`, `SET XML OPTION`,
//!   `RESET TIME ZONE`;
//! - `CREATE SCHEMA` with the objects it creates, each read in turn.
//!
//! Prisme refuses a query it cannot parse, as nothing proves what it does:
//! these statements need their own tree for the write switches (see
//! `docs/roadmaps/V1.md`, section 2.4). They are read with the primitives of
//! `sqlparser` (names, queries), on its tokens, as the reference of
//! PostgreSQL writes them (<https://www.postgresql.org/docs/current/sql-commands.html>).
//! What they hold beside the names they write is skipped, parentheses
//! balanced: definitions, options, bodies of routines hold values or code
//! that runs later on the server, never a statement that runs with them,
//! the query of a `CREATE TABLE ... AS` apart; a view or a materialized
//! view refuses a write in its query (measured on 12 and 19).
//!
//! A command of `psql` (`\d t`) is no statement of PostgreSQL: its error
//! names it.
//!
//! Workaround: `sqlparser` does not parse these statements
//! (`docs/guides/DEVELOPER.md`, section "Workarounds").

use sqlparser::ast::{ObjectName, Query};
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use crate::words::{expect_word, expected, parse_word, parse_words, skip_to_end, word_is};

/// Statement of PostgreSQL that `sqlparser` does not parse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PostgresqlStatement {
    /// `DO [LANGUAGE name] code`: an anonymous block, run on the server.
    Do,
    /// `MOVE [direction] [FROM | IN] cursor`.
    Move,
    /// `FETCH [direction] [FROM | IN] cursor`: the rows of a cursor.
    Fetch,
    /// `CLUSTER`, `REINDEX`, `REPACK`, `CHECKPOINT`, `VACUUM`, `ANALYZE`,
    /// with their options.
    Maintenance,
    /// `PREPARE TRANSACTION 'id'`: the transaction kept for a later
    /// `COMMIT PREPARED`.
    PrepareTransaction,
    /// `COMMIT PREPARED 'id'`, `ROLLBACK PREPARED 'id'`.
    FinishPrepared,
    /// A statement on an object.
    Object(ObjectStatement),
    /// `CREATE SCHEMA ...` followed by the objects it creates
    /// (`CREATE TABLE`, `CREATE VIEW`, `CREATE INDEX`, `CREATE SEQUENCE`,
    /// `CREATE TRIGGER`, `GRANT`).
    CreateSchema {
        /// The statements of the objects, in order.
        elements: Vec<PostgresqlStatement>,
    },
    /// `GRANT`, `REVOKE`: privileges, or roles to roles.
    Privileges,
    /// `REASSIGN OWNED BY ... TO`: the objects of roles given to another.
    ReassignOwned,
    /// `DROP OWNED BY`: the objects of roles dropped, their privileges
    /// revoked.
    DropOwned,
    /// `IMPORT FOREIGN SCHEMA ...`: foreign tables, created from a server.
    ImportForeignSchema,
    /// `SET CONSTRAINTS ... {DEFERRED | IMMEDIATE}`, in the transaction.
    SetConstraints,
    /// `SET SCHEMA 's'`, `SET XML OPTION ...`, `RESET TIME ZONE`: settings of
    /// the session.
    Setting,
    /// `WAIT FOR LSN 'lsn'`: waits for a standby to replay up to a point.
    Wait,
}

/// A statement on an object: `CREATE`, `ALTER`, `DROP`, `COMMENT ON`,
/// `SECURITY LABEL`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObjectStatement {
    /// What it does to the object.
    pub action: Action,
    /// Kind of the object.
    pub object: PgObject,
    /// Does it create a temporary object (`CREATE TEMP TABLE`)?
    pub temporary: bool,
    /// The tables or sequences it names, for the temporary ones: the table
    /// of a `CREATE INDEX`, the object of a `CREATE` or `ALTER` of a table,
    /// a view, a sequence or an index, the objects of a `DROP SEQUENCE`.
    pub names: Vec<ObjectName>,
    /// The new name of an `ALTER TABLE ... RENAME TO`.
    pub renamed: Option<ObjectName>,
    /// The query of a `CREATE TABLE ... AS`.
    pub query: Option<Box<Query>>,
}

/// What a statement does to an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// `CREATE`.
    Create,
    /// `ALTER`.
    Alter,
    /// `DROP`.
    Drop,
    /// `COMMENT ON`, `SECURITY LABEL`: what is said of the object.
    Comment,
}

/// Kind of an object of PostgreSQL, as its statements name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PgObject {
    AccessMethod,
    Aggregate,
    Cast,
    Collation,
    Column,
    Constraint,
    Conversion,
    Database,
    DefaultPrivileges,
    Domain,
    EventTrigger,
    Extension,
    ForeignDataWrapper,
    ForeignTable,
    Function,
    Group,
    Index,
    Language,
    LargeObject,
    MaterializedView,
    /// An operator, its class or its family.
    Operator,
    Policy,
    Procedure,
    Publication,
    Role,
    Routine,
    Rule,
    Schema,
    Sequence,
    Server,
    Statistics,
    Subscription,
    /// `ALTER SYSTEM`: the configuration of the server.
    System,
    Table,
    Tablespace,
    /// Configuration, dictionary, parser or template of the text search.
    TextSearch,
    Transform,
    Trigger,
    Type,
    User,
    UserMapping,
    View,
}

/// The words of each kind of object, a longer form before the forms it
/// starts with (`CONSTRAINT TRIGGER` before `CONSTRAINT`).
const OBJECTS: &[(&[&str], PgObject)] = &[
    (&["ACCESS", "METHOD"], PgObject::AccessMethod),
    (&["AGGREGATE"], PgObject::Aggregate),
    (&["CAST"], PgObject::Cast),
    (&["COLLATION"], PgObject::Collation),
    (&["COLUMN"], PgObject::Column),
    (&["CONSTRAINT", "TRIGGER"], PgObject::Trigger),
    (&["CONSTRAINT"], PgObject::Constraint),
    (&["CONVERSION"], PgObject::Conversion),
    (&["DATABASE"], PgObject::Database),
    (&["DEFAULT", "PRIVILEGES"], PgObject::DefaultPrivileges),
    (&["DOMAIN"], PgObject::Domain),
    (&["EVENT", "TRIGGER"], PgObject::EventTrigger),
    (&["EXTENSION"], PgObject::Extension),
    (
        &["FOREIGN", "DATA", "WRAPPER"],
        PgObject::ForeignDataWrapper,
    ),
    (&["FOREIGN", "TABLE"], PgObject::ForeignTable),
    (&["FUNCTION"], PgObject::Function),
    (&["GROUP"], PgObject::Group),
    (&["INDEX"], PgObject::Index),
    (&["LANGUAGE"], PgObject::Language),
    (&["PROCEDURAL", "LANGUAGE"], PgObject::Language),
    (&["LARGE", "OBJECT"], PgObject::LargeObject),
    (&["MATERIALIZED", "VIEW"], PgObject::MaterializedView),
    (&["OPERATOR"], PgObject::Operator),
    (&["POLICY"], PgObject::Policy),
    (&["PROCEDURE"], PgObject::Procedure),
    (&["PUBLICATION"], PgObject::Publication),
    (&["ROLE"], PgObject::Role),
    (&["ROUTINE"], PgObject::Routine),
    (&["RULE"], PgObject::Rule),
    (&["SCHEMA"], PgObject::Schema),
    (&["SEQUENCE"], PgObject::Sequence),
    (&["SERVER"], PgObject::Server),
    (&["STATISTICS"], PgObject::Statistics),
    (&["SUBSCRIPTION"], PgObject::Subscription),
    (&["SYSTEM"], PgObject::System),
    (&["TABLE"], PgObject::Table),
    (&["TABLESPACE"], PgObject::Tablespace),
    (&["TEXT", "SEARCH"], PgObject::TextSearch),
    (&["TRANSFORM"], PgObject::Transform),
    (&["TRIGGER"], PgObject::Trigger),
    (&["TYPE"], PgObject::Type),
    (&["USER", "MAPPING"], PgObject::UserMapping),
    (&["USER"], PgObject::User),
    (&["VIEW"], PgObject::View),
];

/// Words between `CREATE [OR REPLACE]` and the kind of the object:
/// `TEMPORARY` and `TEMP` say a temporary object.
const CREATE_MODIFIERS: &[&str] = &[
    "GLOBAL",
    "LOCAL",
    "TEMPORARY",
    "TEMP",
    "UNLOGGED",
    "TRUSTED",
    "DEFAULT",
    "UNIQUE",
    "RECURSIVE",
];

/// Kinds whose `DROP` `sqlparser` reads, for the guard of the qualified
/// names (`qualified.rs`), the temporary tables (`temporary.rs`) and the
/// current database (`classify::changes_database`).
const SQLPARSER_DROPS: &[PgObject] = &[
    PgObject::Table,
    PgObject::View,
    PgObject::Index,
    PgObject::Function,
    PgObject::Procedure,
    PgObject::Schema,
    PgObject::Database,
];

/// Statements whose words are all skipped, by their first words: what they
/// do is told by these words alone.
const SKIPPED: &[(&[&str], PostgresqlStatement)] = &[
    (&["MOVE"], PostgresqlStatement::Move),
    (&["FETCH"], PostgresqlStatement::Fetch),
    (&["CLUSTER"], PostgresqlStatement::Maintenance),
    (&["REINDEX"], PostgresqlStatement::Maintenance),
    (&["REPACK"], PostgresqlStatement::Maintenance),
    (&["CHECKPOINT"], PostgresqlStatement::Maintenance),
    (&["VACUUM"], PostgresqlStatement::Maintenance),
    (&["ANALYZE"], PostgresqlStatement::Maintenance),
    (&["ANALYSE"], PostgresqlStatement::Maintenance),
    (
        &["PREPARE", "TRANSACTION"],
        PostgresqlStatement::PrepareTransaction,
    ),
    (&["COMMIT", "PREPARED"], PostgresqlStatement::FinishPrepared),
    (
        &["ROLLBACK", "PREPARED"],
        PostgresqlStatement::FinishPrepared,
    ),
    (&["GRANT"], PostgresqlStatement::Privileges),
    (&["REVOKE"], PostgresqlStatement::Privileges),
    (&["REASSIGN", "OWNED"], PostgresqlStatement::ReassignOwned),
    (&["DROP", "OWNED"], PostgresqlStatement::DropOwned),
    (
        &["IMPORT", "FOREIGN", "SCHEMA"],
        PostgresqlStatement::ImportForeignSchema,
    ),
    (&["SET", "CONSTRAINTS"], PostgresqlStatement::SetConstraints),
    (&["SET", "SCHEMA"], PostgresqlStatement::Setting),
    (&["SET", "XML", "OPTION"], PostgresqlStatement::Setting),
    (&["RESET", "TIME", "ZONE"], PostgresqlStatement::Setting),
    (&["WAIT", "FOR"], PostgresqlStatement::Wait),
];

/// Parses a PostgreSQL statement of this module at the position of the
/// parser: `None` (nothing consumed) if the statement is none of them.
pub(crate) fn parse_postgresql_statement(
    parser: &mut Parser,
) -> Option<Result<PostgresqlStatement, ParserError>> {
    let words = |words: &[&str]| words.iter().enumerate().all(|(n, w)| word_is(parser, n, w));
    if let Some((_, statement)) = SKIPPED.iter().find(|(first, _)| words(first)) {
        return Some(skip_to_end(parser).map(|_| statement.clone()));
    }
    let statement = if words(&["DO"]) {
        do_block(parser)
    } else if words(&["CREATE", "SCHEMA"]) && creates_elements(parser) {
        create_schema(parser)
    } else if let Some(action) = object_action(parser) {
        object(parser, action, false).map(PostgresqlStatement::Object)
    } else if parser.peek_token_ref().token == Token::Backslash {
        psql_command(parser)
    } else {
        return None;
    };
    Some(statement)
}

/// The action of a statement on an object that this module parses, `None`
/// for another statement.
fn object_action(parser: &Parser) -> Option<Action> {
    let (action, at) = if word_is(parser, 0, "CREATE") {
        let mut at = 1;
        if word_is(parser, 1, "OR") && word_is(parser, 2, "REPLACE") {
            at = 3;
        }
        while CREATE_MODIFIERS
            .iter()
            .any(|word| word_is(parser, at, word))
        {
            at += 1;
        }
        (Action::Create, at)
    } else if word_is(parser, 0, "ALTER") {
        (Action::Alter, 1)
    } else if word_is(parser, 0, "DROP") {
        (Action::Drop, 1)
    } else if word_is(parser, 0, "COMMENT") && word_is(parser, 1, "ON") {
        (Action::Comment, 2)
    } else if word_is(parser, 0, "SECURITY") && word_is(parser, 1, "LABEL") {
        // SECURITY LABEL [FOR provider] ON kind
        (
            Action::Comment,
            if word_is(parser, 2, "FOR") { 5 } else { 3 },
        )
    } else {
        return None;
    };
    let (object, _) = object_at(parser, at)?;
    (action != Action::Drop || !SQLPARSER_DROPS.contains(&object)).then_some(action)
}

/// The kind of object whose words start at the `at`th token, with the count
/// of its words.
fn object_at(parser: &Parser, at: usize) -> Option<(PgObject, usize)> {
    OBJECTS.iter().find_map(|(words, object)| {
        words
            .iter()
            .enumerate()
            .all(|(n, word)| word_is(parser, at + n, word))
            .then_some((*object, words.len()))
    })
}

/// A statement on an object; among the elements of a `CREATE SCHEMA`
/// (`element`), it ends at the next `CREATE` or `GRANT`.
fn object(
    parser: &mut Parser,
    action: Action,
    element: bool,
) -> Result<ObjectStatement, ParserError> {
    let mut temporary = false;
    match action {
        Action::Create => {
            expect_word(parser, "CREATE")?;
            parse_words(parser, &["OR", "REPLACE"]);
            while let Some(word) = CREATE_MODIFIERS
                .iter()
                .find(|word| word_is(parser, 0, word))
            {
                temporary |= matches!(*word, "TEMPORARY" | "TEMP");
                parser.advance_token();
            }
        }
        Action::Alter => expect_word(parser, "ALTER")?,
        Action::Drop => expect_word(parser, "DROP")?,
        Action::Comment => {
            if parse_words(parser, &["SECURITY", "LABEL"]) {
                if parse_word(parser, "FOR") {
                    parser.parse_identifier()?;
                }
            } else {
                expect_word(parser, "COMMENT")?;
            }
            expect_word(parser, "ON")?;
        }
    }
    let Some((object, words)) = object_at(parser, 0) else {
        return expected(parser, "a kind of object");
    };
    for _ in 0..words {
        parser.advance_token();
    }
    let (names, renamed) = names(parser, action, object)?;
    let rest = Rest {
        element,
        as_query: action == Action::Create && object == PgObject::Table,
        blocks: action == Action::Create
            && matches!(object, PgObject::Function | PgObject::Procedure),
    };
    let query = skip_rest(parser, rest)?;
    Ok(ObjectStatement {
        action,
        object,
        temporary,
        names,
        renamed,
        query,
    })
}

/// The names of a statement on an object that Prisme needs, right after its
/// kind, and the new name of an `ALTER TABLE ... RENAME TO`.
fn names(
    parser: &mut Parser,
    action: Action,
    object: PgObject,
) -> Result<(Vec<ObjectName>, Option<ObjectName>), ParserError> {
    use PgObject::*;
    match (action, object) {
        // CREATE INDEX [CONCURRENTLY] [[IF NOT EXISTS] name] ON [ONLY] table
        (Action::Create, Index) => {
            parse_word(parser, "CONCURRENTLY");
            parse_words(parser, &["IF", "NOT", "EXISTS"]);
            if !word_is(parser, 0, "ON") {
                parser.parse_object_name(false)?;
            }
            expect_word(parser, "ON")?;
            parse_word(parser, "ONLY");
            Ok((vec![parser.parse_object_name(false)?], None))
        }
        (
            Action::Create | Action::Alter,
            Table | ForeignTable | View | MaterializedView | Sequence | Index,
        ) => {
            parse_words(parser, &["IF", "NOT", "EXISTS"]);
            parse_words(parser, &["IF", "EXISTS"]);
            // ALTER TABLE ALL IN TABLESPACE ...: no name.
            if word_is(parser, 0, "ALL") {
                return Ok((Vec::new(), None));
            }
            parse_word(parser, "ONLY");
            let name = parser.parse_object_name(false)?;
            if parser.peek_token_ref().token == Token::Mul {
                parser.advance_token();
            }
            let renamed = if action == Action::Alter && parse_words(parser, &["RENAME", "TO"]) {
                Some(parser.parse_object_name(false)?)
            } else {
                None
            };
            Ok((vec![name], renamed))
        }
        (Action::Drop, Sequence | MaterializedView | ForeignTable) => {
            parse_words(parser, &["IF", "EXISTS"]);
            let names = parser.parse_comma_separated(|parser| parser.parse_object_name(false))?;
            Ok((names, None))
        }
        _ => Ok((Vec::new(), None)),
    }
}

/// How the rest of a statement on an object is read (`skip_rest`).
#[derive(Debug, Clone, Copy, Default)]
struct Rest {
    /// Among the elements of a `CREATE SCHEMA`: it ends at the next `CREATE`
    /// or `GRANT`, reserved words that name nothing.
    element: bool,
    /// The query after an `AS` outside parentheses is parsed and returned:
    /// that of a `CREATE TABLE ... AS`.
    as_query: bool,
    /// The blocks of a routine (`BEGIN ATOMIC ... END`) hold its `;`, as
    /// psql reads them (`prisme_splitter`): a `BEGIN` outside parentheses
    /// opens one, a `CASE` inside a block too, an `END` closes one.
    blocks: bool,
}

/// Skips the rest of a statement on an object, parentheses balanced, up to
/// its end, read as `rest` says; returns the query of a
/// `CREATE TABLE ... AS`.
fn skip_rest(parser: &mut Parser, rest: Rest) -> Result<Option<Box<Query>>, ParserError> {
    let mut depth = 0usize;
    let mut blocks = 0usize;
    let mut query = None;
    loop {
        match &parser.peek_token_ref().token {
            Token::EOF => break,
            Token::SemiColon if depth == 0 && blocks == 0 => break,
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => return expected(parser, "end of statement"),
            Token::RParen => depth -= 1,
            _ if depth == 0
                && rest.element
                && (word_is(parser, 0, "CREATE") || word_is(parser, 0, "GRANT")) =>
            {
                break;
            }
            _ if depth == 0 && rest.blocks => {
                if word_is(parser, 0, "BEGIN") || word_is(parser, 0, "CASE") && blocks > 0 {
                    blocks += 1;
                } else if word_is(parser, 0, "END") {
                    blocks = blocks.saturating_sub(1);
                }
            }
            _ if depth == 0
                && rest.as_query
                && query.is_none()
                && word_is(parser, 0, "AS")
                && starts_query(parser) =>
            {
                parser.advance_token();
                query = Some(parser.parse_query()?);
                continue;
            }
            _ => {}
        }
        parser.advance_token();
    }
    Ok(query)
}

/// Does a query follow the `AS` at the position of the parser?
fn starts_query(parser: &Parser) -> bool {
    ["SELECT", "WITH", "VALUES", "TABLE"]
        .iter()
        .any(|word| word_is(parser, 1, word))
        || parser.peek_nth_token_ref(1).token == Token::LParen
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
/// role} element...`: each element is a statement, up to the next one.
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
    loop {
        if word_is(parser, 0, "GRANT") {
            parser.advance_token();
            skip_rest(
                parser,
                Rest {
                    element: true,
                    ..Rest::default()
                },
            )?;
            elements.push(PostgresqlStatement::Privileges);
        } else if word_is(parser, 0, "CREATE") {
            let element = object(parser, Action::Create, true)?;
            elements.push(PostgresqlStatement::Object(element));
        } else {
            break;
        }
    }
    if elements.is_empty() {
        return expected(parser, "CREATE or GRANT");
    }
    Ok(PostgresqlStatement::CreateSchema { elements })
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
