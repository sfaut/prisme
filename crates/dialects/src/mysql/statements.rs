//! MySQL and MariaDB statements that `sqlparser` (0.64) does not parse:
//! stored routines (`CREATE PROCEDURE`, `CREATE FUNCTION`), scheduled events
//! (`CREATE EVENT`, `ALTER EVENT`, `DROP EVENT`), triggers
//! (`CREATE TRIGGER`), the statements on accounts and privileges
//! (`CREATE USER`, `ALTER USER`, `RENAME USER`, `SET PASSWORD`, `GRANT`...)
//! and on servers (`CREATE SERVER`...), only recognised by their first
//! words, `LOAD DATA` and `LOAD XML`, the settings kept by the server
//! (`SET PERSIST`, `SET PERSIST_ONLY`, `RESET PERSIST`), a query whose
//! `INTO` names a file (`INTO OUTFILE`, `INTO DUMPFILE`) or follows its
//! `FROM` (`SELECT a FROM t INTO @v`), the options of a database
//! (`ALTER {DATABASE | SCHEMA}`), the operations of
//! `ALTER TABLE` on an existing index (`ALTER INDEX i VISIBLE`, MariaDB's
//! `IGNORED`, `RENAME KEY i TO j`, `DROP KEY i`) and its table options
//! (`COMMENT = '...'`, `ENGINE = InnoDB`: `mysql/table_options.rs`),
//! `START TRANSACTION WITH CONSISTENT SNAPSHOT`, the `RELEASE` of
//! `COMMIT` and `ROLLBACK`, and the statements of XA transactions, only
//! recognised, as Prisme refuses them. Also
//! `SET [GLOBAL | SESSION | LOCAL] TRANSACTION`, which `sqlparser` parses
//! without its scope: `SET GLOBAL TRANSACTION READ WRITE`, a setting of the
//! whole server, would read as `SET TRANSACTION READ WRITE`.
//!
//! Prisme refuses a query it cannot parse, as nothing proves what it does:
//! these statements need their own tree for the write switches (see
//! `docs/roadmaps/V1.md`, section 2.4) to tell them apart. They are parsed with the
//! primitives of `sqlparser` (names, data types, expressions), on its tokens.
//!
//! The header of a routine or an event is parsed to the end: definer, name,
//! parameters and their types, return type, characteristics, schedule. Its
//! body (a statement, or a `BEGIN ... END` block) only runs when the routine
//! is called or the event scheduled; the server checks it at creation. Prisme
//! keeps it as is, and only checks that a body that opens with `BEGIN` closes
//! with `END`: cut at its first `;`, a block says that the `DELIMITER`
//! command is missing before it. A block runs to the end of the text, which
//! `DELIMITER` cuts after it.
//!
//! A loadable function (`CREATE FUNCTION f RETURNS STRING SONAME 'lib.so'`)
//! installs a library on the server: it is a plugin, read by its header. A
//! package of MariaDB (`CREATE PACKAGE`, `CREATE PACKAGE BODY`) holds
//! routines: its body, up to its `END`, runs to the end of the text, as a
//! block.
//!
//! The operations of `ALTER TABLE` that `sqlparser` does not read and that
//! change the table without naming an object of its own (the partitions,
//! `FORCE`, `ORDER BY`, `DISCARD` / `IMPORT TABLESPACE`, the periods and the
//! system versioning of MariaDB, `ADD ... IF NOT EXISTS`) are skipped up to
//! the next operation: any of them needs the switch of `ALTER TABLE`.
//!
//! Workaround: `sqlparser` does not parse these statements (`docs/guides/DEVELOPER.md`, section
//! "Workarounds").

use sqlparser::ast::{ObjectName, Query, TransactionAccessMode, TransactionMode};
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::mysql::commands::{Action, Command};
use crate::mysql::compound::Wrap;
use crate::mysql::parser::MySqlParserDialect;
use crate::mysql::table_options::parse_table_options;
use crate::parse::Parsed;
use crate::words::{
    expect_end, expect_word, expect_words, expected, parse_word, parse_words, skip_to_end, word_is,
};
use crate::{Dialect, DialectOptions};

/// Time units of an event's `EVERY` (simple and compound, as in `INTERVAL`).
const TIME_UNITS: [&str; 20] = [
    "MICROSECOND",
    "SECOND",
    "MINUTE",
    "HOUR",
    "DAY",
    "WEEK",
    "MONTH",
    "QUARTER",
    "YEAR",
    "SECOND_MICROSECOND",
    "MINUTE_MICROSECOND",
    "MINUTE_SECOND",
    "HOUR_MICROSECOND",
    "HOUR_SECOND",
    "HOUR_MINUTE",
    "DAY_MICROSECOND",
    "DAY_SECOND",
    "DAY_MINUTE",
    "DAY_HOUR",
    "YEAR_MONTH",
];

/// Statement of MySQL or MariaDB that `sqlparser` does not parse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MySqlStatement {
    /// `CREATE [OR REPLACE] PROCEDURE`.
    CreateProcedure {
        /// Name of the procedure.
        name: ObjectName,
    },
    /// `CREATE [OR REPLACE] [AGGREGATE] FUNCTION`, a stored function.
    CreateFunction {
        /// Name of the function.
        name: ObjectName,
    },
    /// `CREATE [OR REPLACE] EVENT`.
    CreateEvent {
        /// Name of the event.
        name: ObjectName,
    },
    /// `ALTER EVENT`.
    AlterEvent {
        /// Name of the event.
        name: ObjectName,
    },
    /// `DROP EVENT`.
    DropEvent {
        /// Name of the event.
        name: ObjectName,
    },
    /// `CREATE [OR REPLACE] [DEFINER = ...] TRIGGER`.
    CreateTrigger {
        /// Name of the trigger.
        name: ObjectName,
    },
    /// `CREATE USER`, `CREATE ROLE`.
    CreateAccount,
    /// `ALTER USER`, `RENAME USER`, `SET PASSWORD`, `SET DEFAULT ROLE`.
    AlterAccount,
    /// `DROP USER`, `DROP ROLE`.
    DropAccount,
    /// `GRANT`, `REVOKE`.
    Privileges,
    /// `CREATE [OR REPLACE] SERVER`.
    CreateServer,
    /// `ALTER SERVER`.
    AlterServer,
    /// `DROP SERVER`.
    DropServer,
    /// `LOAD {DATA | XML} [LOCAL] INFILE 'file' [REPLACE | IGNORE] INTO
    /// TABLE name ...`: rows read from a file, of the server or, with
    /// `LOCAL`, of the client.
    LoadData {
        /// Table the rows go into.
        table: ObjectName,
        /// `REPLACE`: the rows of the same key are deleted first.
        replace: bool,
        /// `LOCAL`: the client sends the file.
        local: bool,
    },
    /// `SET PERSIST`, `SET PERSIST_ONLY`, `RESET PERSIST`: settings of the
    /// server kept in its file, for every session and after a restart.
    PersistSetting,
    /// A query with `INTO`, which returns no rows: `INTO OUTFILE 'file'`
    /// and `INTO DUMPFILE 'file'` write a file on the server, `INTO @v, ...`
    /// sets variables.
    SelectInto {
        /// The query, without its `INTO`.
        query: Box<Query>,
        /// A file is written (`OUTFILE`, `DUMPFILE`).
        file: bool,
    },
    /// `ALTER {DATABASE | SCHEMA} [name] option ...`: the character set, the
    /// collation, the encryption, the read-only state or the comment of a
    /// database, the current one when it names none.
    AlterDatabase {
        /// Name of the database, `None` for the current one.
        name: Option<ObjectName>,
    },
    /// `ALTER TABLE` with at least one operation that `sqlparser` does not
    /// know: on an existing index, or a table option.
    AlterTable {
        /// Name of the table.
        name: ObjectName,
    },
    /// `SET [GLOBAL | SESSION | LOCAL] TRANSACTION characteristic, ...`.
    SetTransaction {
        /// `GLOBAL`: the default of the sessions that open later, on the
        /// whole server.
        global: bool,
        /// Does it give the `READ WRITE` access mode?
        read_write: bool,
    },
    /// `START TRANSACTION characteristic, ...` with `WITH CONSISTENT SNAPSHOT`.
    StartTransaction {
        /// Does it give the `READ WRITE` access mode?
        read_write: bool,
    },
    /// `{COMMIT | ROLLBACK} [WORK] [AND [NO] CHAIN] [NO] RELEASE`.
    EndTransaction {
        /// `RELEASE`: the server closes the connection after the transaction.
        release: bool,
    },
    /// Statement of an XA (distributed) transaction: `XA START`, `XA END`,
    /// `XA PREPARE`, `XA COMMIT`, `XA ROLLBACK`, `XA RECOVER`. Only its verb is
    /// read: Prisme refuses it.
    Xa,
    /// `CREATE [OR REPLACE] [TEMPORARY] SEQUENCE`, `ALTER SEQUENCE`,
    /// `DROP [TEMPORARY] SEQUENCE` of MariaDB, with the clauses `sqlparser`
    /// does not read.
    Sequence {
        /// What the statement does to the sequence.
        action: Action,
        /// `TEMPORARY`: a sequence of the session.
        temporary: bool,
        /// `OR REPLACE`: the sequence of the same name is dropped first.
        or_replace: bool,
    },
    /// `CREATE [OR REPLACE] ... VIEW` or `ALTER ... VIEW` with the clauses
    /// `sqlparser` does not read (`ALGORITHM`, `SQL SECURITY`,
    /// `IF NOT EXISTS`).
    CreateView,
    /// `CREATE [OR REPLACE] {DATABASE | SCHEMA}` with the options `sqlparser`
    /// does not read.
    CreateDatabase {
        /// `OR REPLACE` (MariaDB): the database of the same name is dropped
        /// first, with its tables.
        or_replace: bool,
    },
    /// `ALTER {FUNCTION | PROCEDURE} name characteristic ...`.
    AlterRoutine {
        /// A procedure, else a function.
        procedure: bool,
    },
    /// `CREATE [OR REPLACE] PACKAGE [BODY]`, `DROP PACKAGE [BODY]` (MariaDB):
    /// routines declared or defined together.
    Package {
        /// What the statement does to the package.
        action: Action,
    },
    /// `DELETE HISTORY FROM t ...` (MariaDB): the past rows of a
    /// system-versioned table.
    DeleteHistory {
        /// The table.
        table: ObjectName,
    },
    /// A command recognised by its first words (`mysql/commands.rs`).
    Command(Command),
    /// A statement that runs another (`mysql/compound.rs`).
    Wrapped {
        /// The statement it runs.
        statement: Box<Parsed>,
        /// How it runs it.
        wrap: Wrap,
    },
    /// A compound statement of MariaDB outside a stored program
    /// (`mysql/compound.rs`).
    Compound {
        /// The statements it holds, at any depth.
        statements: Vec<Parsed>,
    },
}

/// Parses a routine, an event or a change of the options of a database at
/// the position of the parser: `None` (nothing consumed) if the statement is
/// none of them.
pub(crate) fn parse_routine_or_event(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    // The header up to the object, given back if it does not lead to one.
    let header = parser.try_parse(header).ok()?;
    Some(match header {
        Header::Create { kind, aggregate } => created(parser, kind, aggregate),
        Header::AlterEvent => altered_event(parser),
        Header::DropEvent => drop_event(parser),
        Header::AlterDatabase => altered_database(parser),
    })
}

/// Parses an `ALTER TABLE` of the dialect at the position of the parser,
/// its operations left to `sqlparser` except those on an existing index and
/// the table options. Called after `sqlparser` failed: `None` (nothing
/// consumed) if the statement is not an `ALTER TABLE`.
pub(crate) fn parse_alter_table(
    parser: &mut Parser,
    dialect: Dialect,
) -> Option<Result<MySqlStatement, ParserError>> {
    parser
        .try_parse(|parser| {
            expect_word(parser, "ALTER")?;
            // `ALTER ONLINE TABLE` (MariaDB), `ALTER IGNORE TABLE` (MariaDB, MySQL 5).
            parse_word(parser, "ONLINE");
            parse_word(parser, "IGNORE");
            expect_word(parser, "TABLE")
        })
        .ok()?;
    Some(alter_table(parser, dialect))
}

/// Parses a `SET [GLOBAL | SESSION | LOCAL] TRANSACTION` at the position of
/// the parser, before `sqlparser`, which reads it without its scope: `None`
/// (nothing consumed) if the statement is not one.
///
/// Workaround: `sqlparser` drops the scope of `SET TRANSACTION`
/// (`docs/guides/DEVELOPER.md`, section "Workarounds").
pub(crate) fn parse_set_transaction(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    let global = parser
        .try_parse(|parser| {
            expect_word(parser, "SET")?;
            let global = parse_word(parser, "GLOBAL");
            if !global {
                let _ = parse_word(parser, "SESSION") || parse_word(parser, "LOCAL");
            }
            expect_word(parser, "TRANSACTION")?;
            Ok(global)
        })
        .ok()?;
    Some(set_transaction(parser, global))
}

/// `SET ... TRANSACTION` after its keywords: `ISOLATION LEVEL level`,
/// `READ WRITE` or `READ ONLY`, separated by commas.
fn set_transaction(parser: &mut Parser, global: bool) -> Result<MySqlStatement, ParserError> {
    let modes = parser.parse_transaction_modes()?;
    expect_end(parser)?;
    let read_write = modes.contains(&TransactionMode::AccessMode(
        TransactionAccessMode::ReadWrite,
    ));
    Ok(MySqlStatement::SetTransaction { global, read_write })
}

/// Parses a `START TRANSACTION` at the position of the parser, with the
/// characteristics `sqlparser` does not know (`WITH CONSISTENT SNAPSHOT`).
/// Called after `sqlparser` failed: `None` (nothing consumed) if the
/// statement is not a `START TRANSACTION`.
///
/// Workaround: `sqlparser` does not parse `WITH CONSISTENT SNAPSHOT`
/// (`docs/guides/DEVELOPER.md`, section "Workarounds").
pub(crate) fn parse_start_transaction(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    parser
        .try_parse(|parser| expect_words(parser, &["START", "TRANSACTION"]))
        .ok()?;
    Some(start_transaction(parser))
}

/// `START TRANSACTION` after its keywords: `WITH CONSISTENT SNAPSHOT`,
/// `READ WRITE` or `READ ONLY`, separated by commas.
fn start_transaction(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    let mut read_write = false;
    loop {
        if parse_words(parser, &["READ", "WRITE"]) {
            read_write = true;
        } else if !(parse_words(parser, &["READ", "ONLY"])
            || parse_words(parser, &["WITH", "CONSISTENT", "SNAPSHOT"]))
        {
            return expected(parser, "WITH CONSISTENT SNAPSHOT, READ WRITE or READ ONLY");
        }
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    expect_end(parser)?;
    Ok(MySqlStatement::StartTransaction { read_write })
}

/// Parses a `COMMIT` or a `ROLLBACK` with `[NO] RELEASE` at the position of
/// the parser. Called after `sqlparser` failed: `None` (nothing consumed)
/// if the statement is neither.
///
/// Workaround: `sqlparser` does not parse `RELEASE`
/// (`docs/guides/DEVELOPER.md`, section "Workarounds").
pub(crate) fn parse_end_transaction(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    parser
        .try_parse(|parser| {
            if parse_word(parser, "COMMIT") || parse_word(parser, "ROLLBACK") {
                Ok(())
            } else {
                expected(parser, "COMMIT or ROLLBACK")
            }
        })
        .ok()?;
    Some(end_transaction(parser))
}

/// `COMMIT` or `ROLLBACK` after its keyword:
/// `[WORK] [AND [NO] CHAIN] [NO] RELEASE`. `AND CHAIN` and `RELEASE`
/// exclude each other, as on the servers (error 1064).
fn end_transaction(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    parse_word(parser, "WORK");
    let chain = parse_words(parser, &["AND", "CHAIN"]);
    if !chain {
        parse_words(parser, &["AND", "NO", "CHAIN"]);
    }
    let release = if parse_words(parser, &["NO", "RELEASE"]) {
        false
    } else if !chain && parse_word(parser, "RELEASE") {
        true
    } else {
        return expected(parser, "NO RELEASE or RELEASE");
    };
    expect_end(parser)?;
    Ok(MySqlStatement::EndTransaction { release })
}

/// First words of the statements on accounts, privileges and servers that
/// `sqlparser` does not parse whole (`CREATE USER u IDENTIFIED BY ...`,
/// `GRANT ... TO 'u'@'%'`), with their statement: the rest is skipped, the
/// server checking it.
const ADMINISTRATION: [(&[&str], MySqlStatement); 14] = [
    (&["CREATE", "USER"], MySqlStatement::CreateAccount),
    (&["CREATE", "ROLE"], MySqlStatement::CreateAccount),
    (
        &["CREATE", "OR", "REPLACE", "USER"],
        MySqlStatement::CreateAccount,
    ),
    (
        &["CREATE", "OR", "REPLACE", "ROLE"],
        MySqlStatement::CreateAccount,
    ),
    (&["ALTER", "USER"], MySqlStatement::AlterAccount),
    (&["RENAME", "USER"], MySqlStatement::AlterAccount),
    (&["SET", "PASSWORD"], MySqlStatement::AlterAccount),
    (&["SET", "DEFAULT", "ROLE"], MySqlStatement::AlterAccount),
    (&["DROP", "USER"], MySqlStatement::DropAccount),
    (&["DROP", "ROLE"], MySqlStatement::DropAccount),
    (&["GRANT"], MySqlStatement::Privileges),
    (&["REVOKE"], MySqlStatement::Privileges),
    (&["ALTER", "SERVER"], MySqlStatement::AlterServer),
    (&["DROP", "SERVER"], MySqlStatement::DropServer),
];

/// Recognises a statement on accounts, privileges or servers at the position
/// of the parser, up to its end. Called after `sqlparser` failed: `None`
/// (nothing consumed) if the statement is none of them.
pub(crate) fn parse_administration(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    let words = |words: &[&str]| words.iter().enumerate().all(|(n, w)| word_is(parser, n, w));
    let statement = if words(&["CREATE", "SERVER"]) || words(&["CREATE", "OR", "REPLACE", "SERVER"])
    {
        MySqlStatement::CreateServer
    } else {
        ADMINISTRATION
            .iter()
            .find(|(first, _)| words(first))?
            .1
            .clone()
    };
    Some(skip_to_end(parser).map(|_| statement))
}

/// Recognises `SET PASSWORD` at the position of the parser, up to its end,
/// before `sqlparser`, which reads `SET PASSWORD = 'x'` as a variable of
/// the session: the password of the account changes on the server. `None`
/// (nothing consumed) for another statement.
pub(crate) fn parse_set_password(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    if !(word_is(parser, 0, "SET") && word_is(parser, 1, "PASSWORD")) {
        return None;
    }
    Some(skip_to_end(parser).map(|_| MySqlStatement::AlterAccount))
}

/// Recognises `SET PERSIST`, `SET PERSIST_ONLY` or `RESET PERSIST` at the
/// position of the parser, up to its end. Called after `sqlparser` failed:
/// `None` (nothing consumed) if the statement is none of them.
pub(crate) fn parse_persist(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    let persist = word_is(parser, 1, "PERSIST") || word_is(parser, 1, "PERSIST_ONLY");
    if !(persist && (word_is(parser, 0, "SET") || word_is(parser, 0, "RESET"))) {
        return None;
    }
    Some(skip_to_end(parser).map(|_| MySqlStatement::PersistSetting))
}

/// Parses a `LOAD DATA` or a `LOAD XML` at the position of the parser: its
/// header up to the table, the rest (options, columns, `SET`) skipped, the
/// server checking it. `None` (nothing consumed) for another statement.
pub(crate) fn parse_load_data(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if !(word_is(parser, 0, "LOAD") && (word_is(parser, 1, "DATA") || word_is(parser, 1, "XML"))) {
        return None;
    }
    Some(load_data(parser))
}

/// `LOAD {DATA | XML} [LOW_PRIORITY | CONCURRENT] [LOCAL] INFILE 'file'
/// [REPLACE | IGNORE] INTO TABLE name ...`.
fn load_data(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    let _ = parse_word(parser, "LOW_PRIORITY") || parse_word(parser, "CONCURRENT");
    let local = parse_word(parser, "LOCAL");
    expect_word(parser, "INFILE")?;
    parser.parse_literal_string()?;
    let replace = parse_word(parser, "REPLACE");
    if !replace {
        parse_word(parser, "IGNORE");
    }
    expect_words(parser, &["INTO", "TABLE"])?;
    let table = parser.parse_object_name(false)?;
    skip_to_end(parser)?;
    Ok(MySqlStatement::LoadData {
        table,
        replace,
        local,
    })
}

/// Words of the options of `INTO OUTFILE`: `CHARACTER SET`, `FIELDS` (or
/// `COLUMNS`) `TERMINATED BY`, `[OPTIONALLY] ENCLOSED BY`, `ESCAPED BY`,
/// `LINES STARTING BY`, `TERMINATED BY`.
const OUTFILE_WORDS: [&str; 12] = [
    "CHARACTER",
    "CHARSET",
    "SET",
    "FIELDS",
    "COLUMNS",
    "TERMINATED",
    "OPTIONALLY",
    "ENCLOSED",
    "ESCAPED",
    "BY",
    "LINES",
    "STARTING",
];

/// Parses a query with an `INTO` that `sqlparser` does not read: one that
/// names a file, or that follows the `FROM`. The `INTO` is taken out of its
/// tokens, and the rest parsed as a query. Called after `sqlparser` failed:
/// `None` (nothing consumed) if the statement is no query with an `INTO`
/// outside parentheses.
pub(crate) fn parse_select_into(
    parser: &mut Parser,
) -> Option<Result<MySqlStatement, ParserError>> {
    let starts_query = ["SELECT", "WITH", "VALUES", "TABLE"]
        .iter()
        .any(|word| word_is(parser, 0, word))
        || parser.peek_token_ref().token == Token::LParen;
    if !starts_query {
        return None;
    }
    let (tokens, file) = parser
        .try_parse(|parser| {
            let tokens = statement_tokens(parser);
            without_into(tokens).ok_or_else(|| ParserError::ParserError("no INTO".to_string()))
        })
        .ok()?;
    let dialect = MySqlParserDialect::new(DialectOptions::default());
    let mut query = Parser::new(&dialect).with_tokens_with_locations(tokens);
    Some(query.parse_query().and_then(|query_tree| {
        expect_end(&query)?;
        Ok(MySqlStatement::SelectInto {
            query: query_tree,
            file,
        })
    }))
}

/// Takes the tokens of the statement, up to its `;` outside parentheses.
pub(crate) fn statement_tokens(parser: &mut Parser) -> Vec<TokenWithSpan> {
    let mut depth = 0usize;
    let mut tokens = Vec::new();
    loop {
        match &parser.peek_token_ref().token {
            Token::EOF => break,
            Token::SemiColon if depth == 0 => break,
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
        tokens.push(parser.next_token());
    }
    tokens
}

/// The tokens without their `INTO` outside parentheses, and whether it
/// names a file; `None` without such an `INTO`, or with an `INTO` of no
/// known form.
fn without_into(tokens: Vec<TokenWithSpan>) -> Option<(Vec<TokenWithSpan>, bool)> {
    let is = |n: usize, word: &str| {
        matches!(tokens.get(n).map(|token| &token.token),
            Some(Token::Word(w)) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(word))
    };
    let mut depth = 0usize;
    let start = tokens.iter().enumerate().position(|(n, token)| {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && is(n, "INTO")
    })?;
    let is_string = |n: usize| {
        matches!(
            tokens.get(n).map(|token| &token.token),
            Some(Token::SingleQuotedString(_) | Token::DoubleQuotedString(_))
        )
    };
    let (end, file) = if is(start + 1, "OUTFILE") && is_string(start + 2) {
        let mut end = start + 3;
        while let Some(token) = tokens.get(end) {
            let value = matches!(&token.token, Token::Word(_)) || is_string(end);
            let after_by =
                end > 0 && (is(end - 1, "BY") || is(end - 1, "SET") || is(end - 1, "CHARSET"));
            if OUTFILE_WORDS.iter().any(|word| is(end, word)) || (after_by && value) {
                end += 1;
            } else {
                break;
            }
        }
        (end, true)
    } else if is(start + 1, "DUMPFILE") && is_string(start + 2) {
        (start + 3, true)
    } else {
        // Variables: `@v`, or a local variable of a routine.
        let mut end = start + 1;
        loop {
            let variable = matches!(
                tokens.get(end).map(|token| &token.token),
                Some(Token::Word(_))
            );
            if !variable || is(end, "OUTFILE") || is(end, "DUMPFILE") {
                return None;
            }
            end += 1;
            if tokens.get(end).map(|token| &token.token) != Some(&Token::Comma) {
                break;
            }
            end += 1;
        }
        (end, false)
    };
    let mut tokens = tokens;
    tokens.drain(start..end);
    Some((tokens, file))
}

/// Verbs of the XA statements, after `XA`.
const XA_VERBS: [&str; 7] = [
    "START", "BEGIN", "END", "PREPARE", "COMMIT", "ROLLBACK", "RECOVER",
];

/// Recognises a statement of an XA transaction at the position of the
/// parser, up to its end. Called after `sqlparser` failed: `None` (nothing
/// consumed) if the statement does not start with `XA` and its verb.
pub(crate) fn parse_xa(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if !(word_is(parser, 0, "XA") && XA_VERBS.iter().any(|verb| word_is(parser, 1, verb))) {
        return None;
    }
    while !matches!(parser.peek_token_ref().token, Token::SemiColon | Token::EOF) {
        parser.advance_token();
    }
    Some(Ok(MySqlStatement::Xa))
}

/// `ALTER TABLE` after its keywords: `[IF EXISTS] name operation, ...`.
fn alter_table(parser: &mut Parser, dialect: Dialect) -> Result<MySqlStatement, ParserError> {
    parse_words(parser, &["IF", "EXISTS"]);
    let name = parser.parse_object_name(false)?;
    loop {
        operation(parser, dialect)?;
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    expect_end(parser)?;
    Ok(MySqlStatement::AlterTable { name })
}

/// One operation of `ALTER TABLE`: on an existing index, table options of
/// the dialect, or any other, left to `sqlparser`; in MariaDB, options of
/// its storage engines last, as they take any name.
fn operation(parser: &mut Parser, dialect: Dialect) -> Result<(), ParserError> {
    if index_operation(parser)? || parse_table_options(parser, dialect, false)? {
        return Ok(());
    }
    if skipped_operation(parser, SKIPPED_OPERATIONS)
        || (dialect == Dialect::MariaDb && skipped_operation(parser, MARIADB_OPERATIONS))
    {
        return skip_operation(parser);
    }
    match parser.try_parse(|parser| parser.parse_alter_table_operation()) {
        Ok(_) => Ok(()),
        Err(error) => {
            if dialect == Dialect::MariaDb && parse_table_options(parser, dialect, true)? {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

/// First words of the operations of `ALTER TABLE` that `sqlparser` does not
/// read, skipped: they change the table, and name no object of their own.
const SKIPPED_OPERATIONS: &[&[&str]] = &[
    &["FORCE"],
    &["ORDER", "BY"],
    &["DISCARD", "TABLESPACE"],
    &["IMPORT", "TABLESPACE"],
    &["DISCARD", "PARTITION"],
    &["IMPORT", "PARTITION"],
    &["ADD", "PARTITION"],
    &["DROP", "PARTITION"],
    &["TRUNCATE", "PARTITION"],
    &["COALESCE", "PARTITION"],
    &["REORGANIZE", "PARTITION"],
    &["EXCHANGE", "PARTITION"],
    &["ANALYZE", "PARTITION"],
    &["CHECK", "PARTITION"],
    &["OPTIMIZE", "PARTITION"],
    &["REBUILD", "PARTITION"],
    &["REPAIR", "PARTITION"],
    &["REMOVE", "PARTITIONING"],
    &["PARTITION", "BY"],
];

/// The operations of `SKIPPED_OPERATIONS` that only MariaDB knows: its
/// periods, its system versioning, the conversions between a table and a
/// partition (MariaDB 10.7) and `ADD ... IF NOT EXISTS`.
const MARIADB_OPERATIONS: &[&[&str]] = &[
    &["CONVERT", "PARTITION"],
    &["CONVERT", "TABLE"],
    &["ADD", "PERIOD"],
    &["DROP", "PERIOD"],
    &["ADD", "SYSTEM", "VERSIONING"],
    &["DROP", "SYSTEM", "VERSIONING"],
    &["ADD", "COLUMN", "IF"],
    &["ADD", "IF"],
    &["ADD", "INDEX", "IF"],
    &["ADD", "KEY", "IF"],
];

/// Does one of the `operations` start at the position of the parser?
fn skipped_operation(parser: &Parser, operations: &[&[&str]]) -> bool {
    operations.iter().any(|words| {
        words
            .iter()
            .enumerate()
            .all(|(n, word)| word_is(parser, n, word))
    })
}

/// Skips an operation of `ALTER TABLE` up to the next one (a `,` outside
/// parentheses) or the end of the statement.
fn skip_operation(parser: &mut Parser) -> Result<(), ParserError> {
    let mut depth = 0usize;
    loop {
        match parser.peek_token_ref().token {
            Token::EOF => return Ok(()),
            Token::SemiColon | Token::Comma if depth == 0 => return Ok(()),
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => return expected(parser, "end of statement"),
            Token::RParen => depth -= 1,
            _ => {}
        }
        parser.advance_token();
    }
}

/// One operation of `ALTER TABLE` on an existing index: `Ok(false)` (nothing
/// consumed) if none starts there.
fn index_operation(parser: &mut Parser) -> Result<bool, ParserError> {
    let on_index = |parser: &Parser| word_is(parser, 1, "INDEX") || word_is(parser, 1, "KEY");
    if word_is(parser, 0, "ALTER") && on_index(parser) {
        // ALTER {INDEX | KEY} [IF EXISTS] name {VISIBLE | INVISIBLE | IGNORED | NOT IGNORED}
        parser.advance_token();
        parser.advance_token();
        parse_words(parser, &["IF", "EXISTS"]);
        parser.parse_identifier()?;
        if !(parse_word(parser, "VISIBLE")
            || parse_word(parser, "INVISIBLE")
            || parse_word(parser, "IGNORED")
            || parse_words(parser, &["NOT", "IGNORED"]))
        {
            return expected(parser, "VISIBLE, INVISIBLE, IGNORED or NOT IGNORED");
        }
    } else if word_is(parser, 0, "RENAME") && on_index(parser) {
        // RENAME {INDEX | KEY} old TO new
        parser.advance_token();
        parser.advance_token();
        parser.parse_identifier()?;
        expect_word(parser, "TO")?;
        parser.parse_identifier()?;
    } else if word_is(parser, 0, "DROP") && on_index(parser) {
        // DROP {INDEX | KEY} [IF EXISTS] name
        parser.advance_token();
        parser.advance_token();
        parse_words(parser, &["IF", "EXISTS"]);
        parser.parse_identifier()?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// Beginning of a routine or an event, up to its object.
enum Header {
    /// `CREATE [OR REPLACE] [DEFINER = ...] [AGGREGATE] {PROCEDURE | FUNCTION | EVENT | TRIGGER | PACKAGE [BODY]}`.
    Create {
        /// `PROCEDURE`, `FUNCTION`, `EVENT`, `TRIGGER` or `PACKAGE`.
        kind: &'static str,
        /// `AGGREGATE` written (MariaDB, functions only).
        aggregate: bool,
    },
    /// `ALTER [DEFINER = ...] EVENT`.
    AlterEvent,
    /// `DROP EVENT`.
    DropEvent,
    /// `ALTER {DATABASE | SCHEMA}`.
    AlterDatabase,
}

/// Header of a routine, an event, a trigger or a package; fails on another
/// statement (`DEFINER` also precedes `VIEW`), left to `sqlparser`.
fn header(parser: &mut Parser) -> Result<Header, ParserError> {
    if parse_word(parser, "CREATE") {
        parse_words(parser, &["OR", "REPLACE"]);
        optional_definer(parser)?;
        let aggregate = parse_word(parser, "AGGREGATE");
        let Some(kind) = ["PROCEDURE", "FUNCTION", "EVENT", "TRIGGER", "PACKAGE"]
            .into_iter()
            .find(|kind| parse_word(parser, kind))
        else {
            return expected(parser, "PROCEDURE, FUNCTION, EVENT, TRIGGER or PACKAGE");
        };
        if kind == "PACKAGE" {
            parse_word(parser, "BODY");
        }
        Ok(Header::Create { kind, aggregate })
    } else if parse_word(parser, "ALTER") {
        if parse_word(parser, "DATABASE") || parse_word(parser, "SCHEMA") {
            return Ok(Header::AlterDatabase);
        }
        optional_definer(parser)?;
        expect_word(parser, "EVENT")?;
        Ok(Header::AlterEvent)
    } else {
        expect_words(parser, &["DROP", "EVENT"])?;
        Ok(Header::DropEvent)
    }
}

/// `DEFINER = account`, if written.
fn optional_definer(parser: &mut Parser) -> Result<(), ParserError> {
    if parse_word(parser, "DEFINER") {
        parser.expect_token(&Token::Eq)?;
        definer(parser)?;
    }
    Ok(())
}

/// Routine or event created, after its keyword (`PROCEDURE`, `FUNCTION`,
/// `EVENT`).
fn created(
    parser: &mut Parser,
    kind: &str,
    aggregate: bool,
) -> Result<MySqlStatement, ParserError> {
    if aggregate && kind != "FUNCTION" {
        return expected(parser, "FUNCTION after AGGREGATE");
    }
    parse_words(parser, &["IF", "NOT", "EXISTS"]);
    let name = parser.parse_object_name(false)?;
    match kind {
        // `RETURNS {STRING | INTEGER | REAL | DECIMAL} SONAME 'library'`.
        "FUNCTION" if word_is(parser, 0, "RETURNS") && word_is(parser, 2, "SONAME") => {
            skip_to_end(parser)?;
            Ok(MySqlStatement::Command(Command::Plugins))
        }
        "PACKAGE" => {
            package_body(parser)?;
            Ok(MySqlStatement::Package {
                action: Action::Create,
            })
        }
        "PROCEDURE" => {
            parameters(parser)?;
            characteristics(parser)?;
            body(parser)?;
            Ok(MySqlStatement::CreateProcedure { name })
        }
        "FUNCTION" => {
            parameters(parser)?;
            expect_word(parser, "RETURNS")?;
            data_type(parser)?;
            characteristics(parser)?;
            body(parser)?;
            Ok(MySqlStatement::CreateFunction { name })
        }
        "TRIGGER" => {
            trigger_event(parser)?;
            body(parser)?;
            Ok(MySqlStatement::CreateTrigger { name })
        }
        _ => {
            expect_words(parser, &["ON", "SCHEDULE"])?;
            schedule(parser)?;
            event_options(parser);
            expect_word(parser, "DO")?;
            body(parser)?;
            Ok(MySqlStatement::CreateEvent { name })
        }
    }
}

/// Event of a trigger, after its name: `{BEFORE | AFTER}
/// {INSERT | UPDATE | DELETE} [OR ...] ON table FOR EACH ROW
/// [{FOLLOWS | PRECEDES} trigger]`; several events joined by `OR` in
/// MariaDB 12.
fn trigger_event(parser: &mut Parser) -> Result<(), ParserError> {
    if !(parse_word(parser, "BEFORE") || parse_word(parser, "AFTER")) {
        return expected(parser, "BEFORE or AFTER");
    }
    loop {
        if !["INSERT", "UPDATE", "DELETE"]
            .into_iter()
            .any(|event| parse_word(parser, event))
        {
            return expected(parser, "INSERT, UPDATE or DELETE");
        }
        if !parse_word(parser, "OR") {
            break;
        }
    }
    expect_word(parser, "ON")?;
    parser.parse_object_name(false)?;
    expect_words(parser, &["FOR", "EACH", "ROW"])?;
    if parse_word(parser, "FOLLOWS") || parse_word(parser, "PRECEDES") {
        parser.parse_identifier()?;
    }
    Ok(())
}

/// Changes of an event, after `ALTER [DEFINER = ...] EVENT`: at least one.
fn altered_event(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    let name = parser.parse_object_name(false)?;
    let mut changes = 0;
    if parse_words(parser, &["ON", "SCHEDULE"]) {
        schedule(parser)?;
        changes += 1;
    }
    changes += event_options(parser);
    if parse_words(parser, &["RENAME", "TO"]) {
        parser.parse_object_name(false)?;
        changes += 1;
    }
    changes += event_options(parser);
    if parse_word(parser, "DO") {
        body(parser)?;
    } else if changes == 0 {
        return expected(
            parser,
            "ON SCHEDULE, ON COMPLETION, RENAME TO, ENABLE, DISABLE, COMMENT or DO",
        );
    } else {
        expect_end(parser)?;
    }
    Ok(MySqlStatement::AlterEvent { name })
}

/// `DROP EVENT`, after its keywords: `[IF EXISTS] name`.
fn drop_event(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    parse_words(parser, &["IF", "EXISTS"]);
    let name = parser.parse_object_name(false)?;
    expect_end(parser)?;
    Ok(MySqlStatement::DropEvent { name })
}

/// Words that open an option of a database, after `ALTER DATABASE`: a
/// database named so is written between backticks.
const DATABASE_OPTIONS: [&str; 8] = [
    "DEFAULT",
    "CHARACTER",
    "CHARSET",
    "COLLATE",
    "ENCRYPTION",
    "READ",
    "COMMENT",
    "UPGRADE",
];

/// Options of a database, after `ALTER {DATABASE | SCHEMA}`: its name, if
/// written, then at least one option, as MySQL
/// (<https://dev.mysql.com/doc/refman/8.4/en/alter-database.html>) and
/// MariaDB (<https://mariadb.com/docs/server/reference/sql-statements/data-definition/alter/alter-database>)
/// write them: `[DEFAULT] CHARACTER SET | CHARSET | COLLATE | ENCRYPTION
/// [=] value`, `READ ONLY [=] {DEFAULT | 0 | 1}`, `COMMENT [=] 'text'`
/// (MariaDB), or `UPGRADE DATA DIRECTORY NAME` (MariaDB).
fn altered_database(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    let named = !DATABASE_OPTIONS
        .iter()
        .any(|option| word_is(parser, 0, option));
    let name = if named {
        Some(parser.parse_object_name(false)?)
    } else {
        None
    };
    if parse_words(parser, &["UPGRADE", "DATA", "DIRECTORY", "NAME"]) {
        expect_end(parser)?;
        return Ok(MySqlStatement::AlterDatabase { name });
    }
    let mut options = 0;
    loop {
        parse_word(parser, "DEFAULT");
        let option = parse_words(parser, &["CHARACTER", "SET"])
            || parse_word(parser, "CHARSET")
            || parse_word(parser, "COLLATE")
            || parse_word(parser, "ENCRYPTION")
            || parse_words(parser, &["READ", "ONLY"])
            || parse_word(parser, "COMMENT");
        if !option {
            break;
        }
        // The `=` between an option and its value is optional.
        let _ = parser.consume_token(&Token::Eq);
        match parser.next_token().token {
            Token::Word(_) | Token::SingleQuotedString(_) | Token::Number(..) => {}
            _ => return expected(parser, "a value of the option"),
        }
        options += 1;
    }
    if options == 0 {
        return expected(
            parser,
            "CHARACTER SET, COLLATE, ENCRYPTION, READ ONLY, COMMENT or UPGRADE DATA DIRECTORY NAME",
        );
    }
    expect_end(parser)?;
    Ok(MySqlStatement::AlterDatabase { name })
}

/// Definer of a routine or an event, after `DEFINER =`: `user`, `'user'@'host'`,
/// `CURRENT_USER`, `CURRENT_USER()`, or MariaDB's `CURRENT_ROLE` and role.
fn definer(parser: &mut Parser) -> Result<(), ParserError> {
    if parse_word(parser, "CURRENT_USER") || parse_word(parser, "CURRENT_ROLE") {
        if parser.consume_token(&Token::LParen) {
            parser.expect_token(&Token::RParen)?;
        }
        return Ok(());
    }
    account_part(parser)?;
    if parser.consume_token(&Token::AtSign) {
        account_part(parser)?;
    }
    Ok(())
}

/// User or host of an account: a name, quoted or not.
fn account_part(parser: &mut Parser) -> Result<(), ParserError> {
    match parser.next_token().token {
        Token::Word(_) | Token::SingleQuotedString(_) | Token::DoubleQuotedString(_) => Ok(()),
        _ => {
            parser.prev_token();
            expected(parser, "a user name")
        }
    }
}

/// Parameters of a routine, between parentheses:
/// `[IN | OUT | INOUT | IN OUT] name type, ...`.
fn parameters(parser: &mut Parser) -> Result<(), ParserError> {
    parser.expect_token(&Token::LParen)?;
    if parser.consume_token(&Token::RParen) {
        return Ok(());
    }
    loop {
        // At most one mode: `IN OUT` (MariaDB) before `IN`.
        if !parse_words(parser, &["IN", "OUT"])
            && !parse_word(parser, "IN")
            && !parse_word(parser, "OUT")
        {
            parse_word(parser, "INOUT");
        }
        parser.parse_identifier()?;
        data_type(parser)?;
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    parser.expect_token(&Token::RParen)?;
    Ok(())
}

/// Data type of a parameter or a result, with its character set and
/// collation (`VARCHAR(20) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin`).
fn data_type(parser: &mut Parser) -> Result<(), ParserError> {
    parser.parse_data_type()?;
    while parse_words(parser, &["CHARACTER", "SET"])
        || parse_word(parser, "CHARSET")
        || parse_word(parser, "COLLATE")
    {
        parser.parse_identifier()?;
    }
    Ok(())
}

/// Characteristics of a routine, in any order: `COMMENT 'text'`,
/// `LANGUAGE SQL`, `[NOT] DETERMINISTIC`, `CONTAINS SQL`, `NO SQL`,
/// `READS SQL DATA`, `MODIFIES SQL DATA`, `SQL SECURITY {DEFINER | INVOKER}`.
fn characteristics(parser: &mut Parser) -> Result<(), ParserError> {
    loop {
        if parse_word(parser, "COMMENT") {
            parser.parse_literal_string()?;
        } else if parse_word(parser, "LANGUAGE") {
            expect_word(parser, "SQL")?;
        } else if parse_words(parser, &["SQL", "SECURITY"]) {
            if !(parse_word(parser, "DEFINER") || parse_word(parser, "INVOKER")) {
                return expected(parser, "DEFINER or INVOKER");
            }
        } else if !(parse_word(parser, "DETERMINISTIC")
            || parse_words(parser, &["NOT", "DETERMINISTIC"])
            || parse_words(parser, &["CONTAINS", "SQL"])
            || parse_words(parser, &["NO", "SQL"])
            || parse_words(parser, &["READS", "SQL", "DATA"])
            || parse_words(parser, &["MODIFIES", "SQL", "DATA"]))
        {
            return Ok(());
        }
    }
}

/// Schedule of an event, after `ON SCHEDULE`: `AT instant`, or
/// `EVERY quantity unit [STARTS instant] [ENDS instant]`.
fn schedule(parser: &mut Parser) -> Result<(), ParserError> {
    if parse_word(parser, "AT") {
        parser.parse_expr()?;
        return Ok(());
    }
    expect_word(parser, "EVERY")?;
    parser.parse_expr()?;
    if !TIME_UNITS.iter().any(|unit| parse_word(parser, unit)) {
        return expected(parser, "a time unit (DAY, HOUR, ...)");
    }
    if parse_word(parser, "STARTS") {
        parser.parse_expr()?;
    }
    if parse_word(parser, "ENDS") {
        parser.parse_expr()?;
    }
    Ok(())
}

/// Options of an event, in any order: `ON COMPLETION [NOT] PRESERVE`,
/// `ENABLE`, `DISABLE [ON {SLAVE | REPLICA}]`, `COMMENT 'text'`. Returns the
/// number of options read.
fn event_options(parser: &mut Parser) -> usize {
    let mut read = 0;
    loop {
        let option = if parse_words(parser, &["ON", "COMPLETION"]) {
            parse_word(parser, "NOT");
            parse_word(parser, "PRESERVE")
        } else if parse_word(parser, "ENABLE") {
            true
        } else if parse_word(parser, "DISABLE") {
            if !parse_words(parser, &["ON", "SLAVE"]) {
                parse_words(parser, &["ON", "REPLICA"]);
            }
            true
        } else if parse_word(parser, "COMMENT") {
            parser.parse_literal_string().is_ok()
        } else {
            false
        };
        if !option {
            return read;
        }
        read += 1;
    }
}

/// Body of a package, after its name: declarations or definitions of
/// routines, each followed by its `;`, up to the `END [name]` that closes
/// the text.
fn package_body(parser: &mut Parser) -> Result<(), ParserError> {
    let mut last = Vec::new();
    while parser.peek_token_ref().token != Token::EOF {
        let token = parser.next_token();
        if token.token != Token::SemiColon {
            last.push(token);
            if last.len() > 2 {
                last.remove(0);
            }
        }
    }
    let is_end = |token: &TokenWithSpan| matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("END"));
    if last.last().is_some_and(is_end) || last.first().is_some_and(is_end) {
        Ok(())
    } else {
        expected(
            parser,
            "END at the end of the package (a DELIMITER command keeps the ; of the body)",
        )
    }
}

/// Body of a routine or an event: a statement, up to its `;`, or a block
/// `[label:] BEGIN ... END [label]`, up to the end of the text.
fn body(parser: &mut Parser) -> Result<(), ParserError> {
    let label = (parser.peek_nth_token_ref(1).token == Token::Colon)
        .then(|| parser.peek_token_ref().token.to_string());
    let block = word_is(parser, if label.is_some() { 2 } else { 0 }, "BEGIN");
    let mut tokens: Vec<TokenWithSpan> = Vec::new();
    loop {
        let token = &parser.peek_token_ref().token;
        if *token == Token::EOF || (!block && *token == Token::SemiColon) {
            break;
        }
        tokens.push(parser.next_token());
    }
    if !block {
        return if tokens.is_empty() {
            expected(parser, "a body (a statement, or BEGIN ... END)")
        } else {
            Ok(())
        };
    }
    // Separators at the end belong to the text, not to the block.
    while tokens
        .last()
        .is_some_and(|token| token.token == Token::SemiColon)
    {
        tokens.pop();
    }
    let is_end = |token: Option<&TokenWithSpan>| {
        token.is_some_and(|token| matches!(&token.token,
            Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("END")))
    };
    let last = tokens.len() - 1;
    let closed = match &label {
        // `END label`, or `END` alone (MySQL and MariaDB accept both).
        Some(label) => {
            is_end(tokens.get(last))
                || (tokens[last].token.to_string().eq_ignore_ascii_case(label)
                    && is_end(last.checked_sub(1).and_then(|n| tokens.get(n))))
        }
        None => is_end(tokens.get(last)),
    };
    if closed {
        Ok(())
    } else {
        parser.expected(
            "END at the end of the BEGIN block (a DELIMITER command keeps the ; of the body)",
            tokens[last].clone(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;
    use crate::parse::{Parsed, parse_statements};

    /// Statement of Prisme parsed from `sql`, with its name; panics otherwise.
    fn parsed(sql: &str) -> MySqlStatement {
        match parse_statements(sql, Dialect::MySql).as_deref() {
            Ok([Parsed::MySql(statement)]) => statement.clone(),
            other => panic!("{sql}: {other:?}"),
        }
    }

    /// Name of a statement of Prisme, as written.
    fn name_of(statement: &MySqlStatement) -> String {
        match statement {
            MySqlStatement::CreateProcedure { name }
            | MySqlStatement::CreateFunction { name }
            | MySqlStatement::CreateEvent { name }
            | MySqlStatement::AlterEvent { name }
            | MySqlStatement::DropEvent { name }
            | MySqlStatement::CreateTrigger { name }
            | MySqlStatement::LoadData { table: name, .. }
            | MySqlStatement::AlterTable { name }
            | MySqlStatement::AlterDatabase { name: Some(name) } => name.to_string(),
            MySqlStatement::AlterDatabase { name: None } => String::new(),
            MySqlStatement::SetTransaction { .. }
            | MySqlStatement::StartTransaction { .. }
            | MySqlStatement::EndTransaction { .. }
            | MySqlStatement::CreateAccount
            | MySqlStatement::AlterAccount
            | MySqlStatement::DropAccount
            | MySqlStatement::Privileges
            | MySqlStatement::CreateServer
            | MySqlStatement::AlterServer
            | MySqlStatement::DropServer
            | MySqlStatement::PersistSetting
            | MySqlStatement::SelectInto { .. }
            | MySqlStatement::Xa
            | MySqlStatement::DeleteHistory { .. }
            | MySqlStatement::Sequence { .. }
            | MySqlStatement::CreateView
            | MySqlStatement::CreateDatabase { .. }
            | MySqlStatement::AlterRoutine { .. }
            | MySqlStatement::Package { .. }
            | MySqlStatement::Command(_)
            | MySqlStatement::Wrapped { .. }
            | MySqlStatement::Compound { .. } => {
                panic!("a statement without a name: {statement:?}")
            }
        }
    }

    /// Error of `sqlparser` or of Prisme on `sql`, which must not parse.
    fn error_of(sql: &str) -> String {
        match parse_statements(sql, Dialect::MariaDb) {
            Err(error) => error.to_string(),
            Ok(statements) => panic!("{sql}: {statements:?}"),
        }
    }

    #[test]
    fn parses_procedures() {
        for sql in [
            "CREATE PROCEDURE p() BEGIN SELECT 1; END",
            "create procedure p() select 1",
            "CREATE PROCEDURE p() SELECT 1;",
            "CREATE DEFINER = 'root'@'localhost' PROCEDURE p(IN a INT, OUT b VARCHAR(20) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin, INOUT c DECIMAL(10, 2)) COMMENT 'x' LANGUAGE SQL NOT DETERMINISTIC SQL SECURITY INVOKER MODIFIES SQL DATA BEGIN UPDATE t SET a = a + 1; END",
            "CREATE DEFINER=CURRENT_USER() PROCEDURE p() SELECT 1",
            "CREATE DEFINER=CURRENT_USER PROCEDURE p() SELECT 1",
            "CREATE DEFINER=`root`@`%` PROCEDURE p() SELECT 1",
            "CREATE DEFINER=root@localhost PROCEDURE p() SELECT 1",
            "CREATE OR REPLACE PROCEDURE p(IN OUT a INT) SELECT 1",
            "CREATE PROCEDURE IF NOT EXISTS p() SELECT 1",
            "CREATE PROCEDURE p() l1: BEGIN LEAVE l1; END l1",
            "CREATE PROCEDURE p() BEGIN IF a THEN SELECT 1; END IF; WHILE b DO SET b = 0; END WHILE; END",
        ] {
            let statement = parsed(sql);
            assert!(
                matches!(statement, MySqlStatement::CreateProcedure { .. }),
                "{sql}"
            );
            assert_eq!(name_of(&statement), "p", "{sql}");
        }
        assert_eq!(
            name_of(&parsed("CREATE PROCEDURE shop.`my p`() SELECT 1")),
            "shop.`my p`"
        );
    }

    #[test]
    fn parses_stored_functions() {
        for sql in [
            "CREATE FUNCTION f(x INT) RETURNS INT DETERMINISTIC RETURN x + 1",
            "CREATE FUNCTION f(x INT) RETURNS VARCHAR(10) CHARSET utf8mb4 NO SQL BEGIN DECLARE y INT DEFAULT 0; RETURN 'a'; END",
            "CREATE OR REPLACE AGGREGATE FUNCTION f(x INT) RETURNS INT BEGIN DECLARE CONTINUE HANDLER FOR NOT FOUND RETURN 0; LOOP FETCH GROUP NEXT ROW; END LOOP; END",
            "CREATE DEFINER = 'a'@'%' FUNCTION IF NOT EXISTS f() RETURNS DATETIME READS SQL DATA RETURN NOW()",
        ] {
            assert!(
                matches!(parsed(sql), MySqlStatement::CreateFunction { .. }),
                "{sql}"
            );
        }
    }

    #[test]
    fn parses_events() {
        for sql in [
            "CREATE EVENT e ON SCHEDULE EVERY 1 DAY DO DELETE FROM t",
            "CREATE EVENT IF NOT EXISTS e ON SCHEDULE AT CURRENT_TIMESTAMP + INTERVAL 1 HOUR ON COMPLETION NOT PRESERVE DISABLE COMMENT 'x' DO BEGIN DELETE FROM t; END",
            "CREATE DEFINER = CURRENT_USER EVENT e ON SCHEDULE EVERY '1:30' HOUR_MINUTE STARTS '2026-01-01' ENDS '2027-01-01' DISABLE ON SLAVE DO SELECT 1",
        ] {
            assert!(
                matches!(parsed(sql), MySqlStatement::CreateEvent { .. }),
                "{sql}"
            );
        }
        for sql in [
            "ALTER EVENT e DISABLE",
            "ALTER EVENT e ON SCHEDULE EVERY 2 DAY",
            "ALTER EVENT e ON COMPLETION PRESERVE RENAME TO f ENABLE",
            "ALTER DEFINER = CURRENT_USER EVENT e COMMENT 'y'",
            "ALTER EVENT e DO DELETE FROM t",
        ] {
            assert!(
                matches!(parsed(sql), MySqlStatement::AlterEvent { .. }),
                "{sql}"
            );
        }
        assert_eq!(name_of(&parsed("DROP EVENT IF EXISTS shop.e")), "shop.e");
        assert!(matches!(
            parsed("DROP EVENT e"),
            MySqlStatement::DropEvent { .. }
        ));
    }

    #[test]
    fn parses_the_options_of_a_database() {
        for (sql, name) in [
            ("ALTER DATABASE shop CHARACTER SET utf8mb4", "shop"),
            (
                "ALTER SCHEMA `shop` DEFAULT CHARSET = utf8mb4 COLLATE utf8mb4_bin",
                "`shop`",
            ),
            ("ALTER DATABASE READ ONLY = 1", ""),
            ("ALTER DATABASE shop ENCRYPTION = 'Y'", "shop"),
            ("ALTER DATABASE shop COMMENT = 'Boutique'", "shop"),
            (
                "ALTER DATABASE `#mysql50#a-b` UPGRADE DATA DIRECTORY NAME",
                "`#mysql50#a-b`",
            ),
        ] {
            let statement = parsed(sql);
            assert!(
                matches!(statement, MySqlStatement::AlterDatabase { .. }),
                "{sql}"
            );
            assert_eq!(name_of(&statement), name, "{sql}");
        }
        for sql in ["ALTER DATABASE shop", "ALTER DATABASE shop RENAME TO x"] {
            assert!(parse_statements(sql, Dialect::MySql).is_err(), "{sql}");
        }
    }

    #[test]
    fn parses_the_operations_on_an_existing_index() {
        for sql in [
            "ALTER TABLE t ALTER INDEX i INVISIBLE",
            "ALTER TABLE t ALTER INDEX i VISIBLE",
            "ALTER TABLE t ALTER KEY `i` IGNORED",
            "ALTER TABLE t ALTER INDEX IF EXISTS i NOT IGNORED",
            "ALTER TABLE shop.t RENAME KEY i TO j, DROP KEY k",
            "ALTER TABLE t ADD KEY (a), DROP INDEX IF EXISTS i, ALGORITHM = INPLACE",
            "ALTER ONLINE TABLE t DROP KEY i",
        ] {
            assert!(
                matches!(parsed(sql), MySqlStatement::AlterTable { .. }),
                "{sql}"
            );
        }
        // What `sqlparser` parses stays its own.
        assert!(matches!(
            parse_statements("ALTER TABLE t ADD KEY (a)", Dialect::MySql).as_deref(),
            Ok([Parsed::Sql(_)])
        ));
    }

    #[test]
    fn leaves_the_other_statements_to_sqlparser() {
        for sql in [
            "CREATE TABLE event (a INT)",
            "ALTER TABLE event ADD COLUMN b INT",
            "DROP PROCEDURE p",
            "DROP FUNCTION f",
            "CREATE INDEX event ON t (a)",
        ] {
            assert!(
                matches!(
                    parse_statements(sql, Dialect::MySql).as_deref(),
                    Ok([Parsed::Sql(_)])
                ),
                "{sql}"
            );
        }
        // A definer before a view: not a routine.
        assert!(!matches!(
            parse_statements(
                "CREATE DEFINER = root@localhost VIEW v AS SELECT 1",
                Dialect::MySql
            )
            .as_deref(),
            Ok([Parsed::MySql(_)])
        ));
        // Statements around a statement of Prisme.
        assert!(matches!(
            parse_statements("DROP EVENT e; SELECT 1", Dialect::MySql).as_deref(),
            Ok([Parsed::MySql(_), Parsed::Sql(_)])
        ));
    }

    #[test]
    fn refuses_what_the_servers_refuse_or_prisme_cannot_check() {
        assert!(error_of("CREATE PROCEDURE p() BEGIN SELECT 1").contains("DELIMITER"));
        assert!(error_of("CREATE PROCEDURE p() l: BEGIN SELECT 1; END x").contains("DELIMITER"));
        error_of("CREATE PROCEDURE p()");
        error_of("CREATE AGGREGATE PROCEDURE p() SELECT 1");
        error_of("CREATE FUNCTION f(x INT) SELECT 1");
        error_of("CREATE PROCEDURE p() SQL SECURITY NOBODY SELECT 1");
        error_of("CREATE EVENT e ON SCHEDULE EVERY 1 FORTNIGHT DO SELECT 1");
        error_of("CREATE EVENT e ON SCHEDULE EVERY 1 DAY");
        error_of("ALTER EVENT e");
        error_of("DROP EVENT e f");
        error_of("ALTER TABLE t ALTER INDEX i HIDDEN");
        error_of("ALTER TABLE t RENAME KEY i");
        error_of("SET GLOBAL TRANSACTION READ SOMETHING");
        error_of("START TRANSACTION WITH CONSISTENT");
        error_of("START TRANSACTION WITH CONSISTENT SNAPSHOT,");
        // Refused by MySQL 8.4.11 and MariaDB 11.4.2 (error 1064).
        error_of("COMMIT AND CHAIN RELEASE");
        error_of("ROLLBACK TO SAVEPOINT s RELEASE");
    }

    #[test]
    fn recognises_the_xa_statements() {
        for sql in [
            "XA START 'x1'",
            "XA BEGIN 'x1', 'b', 1 JOIN",
            "XA END 'x1' SUSPEND FOR MIGRATE",
            "XA PREPARE 'x1'",
            "xa commit 'x1' ONE PHASE",
            "XA ROLLBACK 'x1'",
            "XA RECOVER CONVERT XID",
        ] {
            assert_eq!(parsed(sql), MySqlStatement::Xa, "{sql}");
        }
        assert!(matches!(
            parse_statements("XA START 'x1'; SELECT 1", Dialect::MySql).as_deref(),
            Ok([Parsed::MySql(MySqlStatement::Xa), Parsed::Sql(_)])
        ));
        error_of("XA SOMETHING");
    }

    #[test]
    fn parses_the_release_of_a_transaction() {
        for (sql, release) in [
            ("COMMIT RELEASE", true),
            ("ROLLBACK WORK RELEASE", true),
            ("ROLLBACK AND NO CHAIN RELEASE", true),
            ("COMMIT NO RELEASE", false),
            ("COMMIT AND CHAIN NO RELEASE", false),
        ] {
            assert_eq!(
                parsed(sql),
                MySqlStatement::EndTransaction { release },
                "{sql}"
            );
        }
        // Without `RELEASE`, `sqlparser` parses it.
        assert!(matches!(
            parse_statements("COMMIT AND CHAIN", Dialect::MySql).as_deref(),
            Ok([Parsed::Sql(_)])
        ));
    }

    #[test]
    fn parses_set_transaction_with_its_scope() {
        for (sql, global, read_write) in [
            ("SET TRANSACTION READ WRITE", false, true),
            ("SET SESSION TRANSACTION READ ONLY", false, false),
            ("set local transaction read write", false, true),
            ("SET GLOBAL TRANSACTION READ WRITE", true, true),
            (
                "SET GLOBAL TRANSACTION ISOLATION LEVEL SERIALIZABLE",
                true,
                false,
            ),
            (
                "SET TRANSACTION ISOLATION LEVEL READ COMMITTED, READ WRITE",
                false,
                true,
            ),
        ] {
            assert_eq!(
                parsed(sql),
                MySqlStatement::SetTransaction { global, read_write },
                "{sql}"
            );
        }
        // Another `SET` stays with `sqlparser`.
        assert!(matches!(
            parse_statements("SET SESSION sql_mode = ''", Dialect::MySql).as_deref(),
            Ok([Parsed::Sql(_)])
        ));
    }

    #[test]
    fn parses_start_transaction_with_a_consistent_snapshot() {
        for (sql, read_write) in [
            ("START TRANSACTION WITH CONSISTENT SNAPSHOT", false),
            (
                "START TRANSACTION WITH CONSISTENT SNAPSHOT, READ WRITE",
                true,
            ),
            (
                "START TRANSACTION READ ONLY, WITH CONSISTENT SNAPSHOT",
                false,
            ),
        ] {
            assert_eq!(
                parsed(sql),
                MySqlStatement::StartTransaction { read_write },
                "{sql}"
            );
        }
        // Without `WITH CONSISTENT SNAPSHOT`, `sqlparser` parses it.
        assert!(matches!(
            parse_statements("START TRANSACTION READ WRITE", Dialect::MySql).as_deref(),
            Ok([Parsed::Sql(_)])
        ));
    }
}
