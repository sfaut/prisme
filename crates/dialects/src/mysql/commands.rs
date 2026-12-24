//! Commands of MySQL and MariaDB that `sqlparser` (0.64) does not parse, or
//! misreads, measured on MySQL 8.0.11 and 26.10.0 and on MariaDB 10.6.3 and
//! 13.0.2 on a form or more of each command that `HELP` lists
//! (`tests/fixtures/mysql/commands.sql`, `tests/fixtures/mariadb/commands.sql`,
//! `docs/reference/SQL-COMPARISON.md`, section 3.23).
//!
//! Most are recognised by their first words, the rest skipped up to the end
//! of the statement, parentheses balanced: what follows the words holds
//! names, values and options, never a statement that runs with them, and the
//! server checks it. Their role (`Command`) gives their switch
//! (`mysql/classify.rs`): reads (`SHOW`, `HELP`, `CHECKSUM TABLE`,
//! `HANDLER ... READ`), settings of the session (`SET CHARACTER SET`,
//! `LOCK TABLES`, `DO`, `HANDLER ... OPEN`), maintenance (`OPTIMIZE`,
//! `REPAIR`, `CHECK TABLE`, `FLUSH`, `CACHE INDEX`), plugins and components,
//! replication, the sessions of the others (`KILL`), the control of the
//! server (`SHUTDOWN`, `CLONE`, `BACKUP STAGE`), resource groups,
//! tablespaces, spatial reference systems.
//!
//! The objects whose names matter are read further:
//!
//! - `CREATE [OR REPLACE] [TEMPORARY] SEQUENCE` and `ALTER SEQUENCE` of
//!   MariaDB, whose temporary sequences have the switches of the temporary
//!   tables;
//! - `CREATE INDEX` and `DROP INDEX` with the options `sqlparser` does not
//!   read (`USING BTREE` before `ON`, `ALGORITHM`, `LOCK`, `IGNORED`): the
//!   table they change;
//! - the views (`ALGORITHM`, `SQL SECURITY`, `IF NOT EXISTS`), the databases
//!   (`CREATE OR REPLACE DATABASE`, `ENCRYPTION`), the characteristics of a
//!   routine (`ALTER FUNCTION f COMMENT '...'`), `DROP PACKAGE` of MariaDB;
//! - `DELETE HISTORY` of a system-versioned table of MariaDB;
//! - `DESCRIBE t column` and `EXPLAIN FOR CONNECTION n`, which read; a
//!   `DESCRIBE` or an `EXPLAIN` of a statement stays with `sqlparser`, as
//!   `EXPLAIN ANALYZE` runs it.
//!
//! `RESET` is read before `sqlparser`, which takes `RESET PERSIST` and
//! `RESET MASTER` for settings of the session, and so is `SET PASSWORD`,
//! which it takes for a variable.
//!
//! Workaround: `sqlparser` does not parse these statements
//! (`docs/guides/DEVELOPER.md`, section "Workarounds").

use sqlparser::ast::ObjectName;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use crate::mysql::statements::MySqlStatement;
use crate::words::{
    expect_end, expect_word, parse_word, parse_words, skip_parentheses, skip_to_end, word_is,
};

/// Role of a command recognised by its first words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// A read: `SHOW`, `HELP`, `CHECKSUM TABLE`, `CHECK VIEW`,
    /// `HANDLER ... READ`, `DESCRIBE t column`, `EXPLAIN FOR CONNECTION`.
    Read,
    /// A setting of the session: `SET CHARACTER SET`, `SET ROLE`,
    /// `SET RESOURCE GROUP g` of its own thread, `DO`, `LOCK TABLES`,
    /// `HANDLER ... OPEN` and `CLOSE`, `DEALLOCATE PREPARE`.
    Setting,
    /// A maintenance of the tables or the caches: `ANALYZE`, `OPTIMIZE`,
    /// `REPAIR`, `CHECK TABLE`, `FLUSH`, `CACHE INDEX`, `LOAD INDEX`,
    /// `RESET QUERY CACHE`.
    Maintenance,
    /// A plugin, a component or a loadable function installed or removed:
    /// `INSTALL`, `UNINSTALL`, `CREATE FUNCTION ... SONAME`.
    Plugins,
    /// The replication changed, started or stopped: `CHANGE REPLICATION`,
    /// `CHANGE MASTER`, `START` / `STOP REPLICA`, `RESET REPLICA`.
    Replication,
    /// What the replication keeps, deleted: the binary logs
    /// (`PURGE BINARY LOGS`, `RESET MASTER`, `RESET BINARY LOGS AND GTIDS`)
    /// and the settings of a replica (`RESET REPLICA ALL`).
    ReplicationReset,
    /// The sessions of the server: `KILL`.
    Sessions,
    /// The server stopped, restarted, cloned or locked for a backup:
    /// `SHUTDOWN`, `RESTART`, `ALTER INSTANCE`, `CLONE INSTANCE`,
    /// `LOCK INSTANCE FOR BACKUP`, `UNLOCK INSTANCE`, `BACKUP STAGE`,
    /// `BACKUP LOCK`.
    ServerControl,
    /// The resource groups of the server, or the threads of others in them:
    /// `CREATE`, `ALTER`, `DROP RESOURCE GROUP`, `SET RESOURCE GROUP g FOR`.
    ResourceGroups,
    /// A copy of the data folder written on the server: `CLONE LOCAL DATA
    /// DIRECTORY`.
    CloneLocal,
    /// A tablespace, an undo tablespace or a log file group of NDB.
    Tablespace(Action),
    /// A spatial reference system (MySQL).
    SpatialReferenceSystem(Action),
    /// Tables created from the files of another server: `IMPORT TABLE`.
    ImportTable,
    /// Events of a binary log replayed: `BINLOG 'base64'`, any write.
    Binlog,
    /// A statement whose text is computed: `PREPARE s FROM @v`,
    /// `EXECUTE IMMEDIATE CONCAT(...)`. Nothing tells what it does.
    Dynamic,
}

/// Action of a statement on an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// `CREATE`.
    Create,
    /// `ALTER`.
    Alter,
    /// `DROP`.
    Drop,
}

/// First words of the commands, with their role; the longest first where
/// they share words.
const COMMANDS: &[(&[&str], Command)] = &[
    (&["SHOW"], Command::Read),
    (&["HELP"], Command::Read),
    (&["CHECKSUM"], Command::Read),
    (&["CHECK", "VIEW"], Command::Read),
    (&["SET", "CHARACTER", "SET"], Command::Setting),
    (&["SET", "CHARSET"], Command::Setting),
    (&["SET", "ROLE"], Command::Setting),
    (&["DO"], Command::Setting),
    (&["LOCK", "INSTANCE"], Command::ServerControl),
    (&["LOCK", "TABLE"], Command::Setting),
    (&["LOCK", "TABLES"], Command::Setting),
    (&["UNLOCK", "INSTANCE"], Command::ServerControl),
    (&["DEALLOCATE"], Command::Setting),
    (&["DROP", "PREPARE"], Command::Setting),
    (&["ANALYZE"], Command::Maintenance),
    (&["OPTIMIZE"], Command::Maintenance),
    (&["REPAIR"], Command::Maintenance),
    (&["CHECK"], Command::Maintenance),
    (&["FLUSH"], Command::Maintenance),
    (&["CACHE", "INDEX"], Command::Maintenance),
    (&["LOAD", "INDEX"], Command::Maintenance),
    (&["INSTALL"], Command::Plugins),
    (&["UNINSTALL"], Command::Plugins),
    (&["CHANGE", "REPLICATION"], Command::Replication),
    (&["CHANGE", "MASTER"], Command::Replication),
    (&["START", "REPLICA"], Command::Replication),
    (&["START", "SLAVE"], Command::Replication),
    (&["START", "ALL"], Command::Replication),
    (&["START", "GROUP_REPLICATION"], Command::Replication),
    (&["STOP", "REPLICA"], Command::Replication),
    (&["STOP", "SLAVE"], Command::Replication),
    (&["STOP", "ALL"], Command::Replication),
    (&["STOP", "GROUP_REPLICATION"], Command::Replication),
    (&["PURGE"], Command::ReplicationReset),
    (&["KILL"], Command::Sessions),
    (&["SHUTDOWN"], Command::ServerControl),
    (&["RESTART"], Command::ServerControl),
    (&["ALTER", "INSTANCE"], Command::ServerControl),
    (&["CLONE", "LOCAL"], Command::CloneLocal),
    (&["CLONE", "INSTANCE"], Command::ServerControl),
    (&["BACKUP"], Command::ServerControl),
    (&["CREATE", "RESOURCE", "GROUP"], Command::ResourceGroups),
    (&["ALTER", "RESOURCE", "GROUP"], Command::ResourceGroups),
    (&["DROP", "RESOURCE", "GROUP"], Command::ResourceGroups),
    (
        &["CREATE", "UNDO", "TABLESPACE"],
        Command::Tablespace(Action::Create),
    ),
    (
        &["CREATE", "TABLESPACE"],
        Command::Tablespace(Action::Create),
    ),
    (
        &["CREATE", "LOGFILE", "GROUP"],
        Command::Tablespace(Action::Create),
    ),
    (
        &["ALTER", "UNDO", "TABLESPACE"],
        Command::Tablespace(Action::Alter),
    ),
    (&["ALTER", "TABLESPACE"], Command::Tablespace(Action::Alter)),
    (
        &["ALTER", "LOGFILE", "GROUP"],
        Command::Tablespace(Action::Alter),
    ),
    (
        &["DROP", "UNDO", "TABLESPACE"],
        Command::Tablespace(Action::Drop),
    ),
    (&["DROP", "TABLESPACE"], Command::Tablespace(Action::Drop)),
    (
        &["DROP", "LOGFILE", "GROUP"],
        Command::Tablespace(Action::Drop),
    ),
    (
        &["CREATE", "SPATIAL", "REFERENCE", "SYSTEM"],
        Command::SpatialReferenceSystem(Action::Create),
    ),
    (
        &["CREATE", "OR", "REPLACE", "SPATIAL", "REFERENCE", "SYSTEM"],
        Command::SpatialReferenceSystem(Action::Create),
    ),
    (
        &["DROP", "SPATIAL", "REFERENCE", "SYSTEM"],
        Command::SpatialReferenceSystem(Action::Drop),
    ),
    (&["IMPORT", "TABLE"], Command::ImportTable),
    (&["BINLOG"], Command::Binlog),
];

/// Recognises a command at the position of the parser, up to its end, or
/// an object whose names Prisme reads. Called after `sqlparser` failed:
/// `None` (nothing consumed) if the statement is none of them.
pub(crate) fn parse_command(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if let Some(statement) = parse_object(parser) {
        return Some(statement);
    }
    if let Some(statement) = described(parser) {
        return Some(statement);
    }
    let words = |words: &[&str]| words.iter().enumerate().all(|(n, w)| word_is(parser, n, w));
    let command = if words(&["HANDLER"]) {
        handler(parser)?
    } else if words(&["SET", "RESOURCE", "GROUP"]) {
        resource_group(parser)
    } else {
        COMMANDS.iter().find(|(first, _)| words(first))?.1
    };
    Some(skip_to_end(parser).map(|_| MySqlStatement::Command(command)))
}

/// Role of a `HANDLER name {OPEN | READ | CLOSE}`, `None` for another word.
fn handler(parser: &Parser) -> Option<Command> {
    // `HANDLER t`, `HANDLER db.t`: the word after the name.
    let after = if parser.peek_nth_token_ref(2).token == Token::Period {
        4
    } else {
        2
    };
    if word_is(parser, after, "READ") {
        Some(Command::Read)
    } else if word_is(parser, after, "OPEN") || word_is(parser, after, "CLOSE") {
        Some(Command::Setting)
    } else {
        None
    }
}

/// Role of a `SET RESOURCE GROUP g [FOR thread, ...]`: the thread of the
/// session, or those of others.
fn resource_group(parser: &Parser) -> Command {
    let mut n = 3;
    loop {
        match &parser.peek_nth_token_ref(n).token {
            Token::EOF | Token::SemiColon => return Command::Setting,
            _ if word_is(parser, n, "FOR") => return Command::ResourceGroups,
            _ => n += 1,
        }
    }
}

/// Parses `{DESCRIBE | DESC | EXPLAIN} table [column | 'pattern']` and
/// `EXPLAIN [FORMAT = name] FOR CONNECTION n`, which read: `None` (nothing
/// consumed) for another statement.
fn described(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if !["DESCRIBE", "DESC", "EXPLAIN"]
        .iter()
        .any(|word| word_is(parser, 0, word))
    {
        return None;
    }
    parser
        .try_parse(|parser| {
            parser.advance_token();
            if parse_word(parser, "FORMAT") {
                parser.expect_token(&Token::Eq)?;
                parser.parse_identifier()?;
            }
            if parse_words(parser, &["FOR", "CONNECTION"]) {
                parser.parse_expr()?;
            } else {
                parser.parse_object_name(false)?;
                match parser.peek_token_ref().token {
                    Token::Word(_) | Token::SingleQuotedString(_) => {
                        parser.advance_token();
                    }
                    _ => {}
                }
            }
            expect_end(parser)
        })
        .ok()?;
    Some(Ok(MySqlStatement::Command(Command::Read)))
}

/// Parses the beginning of an object whose names Prisme reads, the rest
/// skipped: `None` (nothing consumed) for another statement.
fn parse_object(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    let statement = parser
        .try_parse(|parser| {
            if parse_word(parser, "CREATE") {
                created(parser)
            } else if parse_word(parser, "ALTER") {
                altered(parser)
            } else if parse_word(parser, "DROP") {
                dropped(parser)
            } else if parse_words(parser, &["DELETE", "HISTORY", "FROM"]) {
                let table = parser.parse_object_name(false)?;
                Ok(MySqlStatement::DeleteHistory { table })
            } else {
                Err(ParserError::ParserError("no object".to_string()))
            }
        })
        .ok()?;
    Some(skip_to_end(parser).map(|_| statement))
}

/// Object created, after `CREATE`.
fn created(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    let or_replace = parse_words(parser, &["OR", "REPLACE"]);
    let temporary = parse_word(parser, "TEMPORARY");
    if parse_word(parser, "SEQUENCE") {
        return Ok(MySqlStatement::Sequence {
            action: Action::Create,
            temporary,
            or_replace,
        });
    }
    if temporary {
        return no_object();
    }
    if parse_word(parser, "DATABASE") || parse_word(parser, "SCHEMA") {
        return Ok(MySqlStatement::CreateDatabase { or_replace });
    }
    if view_header(parser)? {
        return Ok(MySqlStatement::CreateView);
    }
    let _ = parse_word(parser, "ONLINE") || parse_word(parser, "OFFLINE");
    let _ = parse_word(parser, "UNIQUE")
        || parse_word(parser, "FULLTEXT")
        || parse_word(parser, "SPATIAL");
    if parse_word(parser, "INDEX") {
        parse_words(parser, &["IF", "NOT", "EXISTS"]);
        parser.parse_identifier()?;
        if parse_word(parser, "USING") || parse_word(parser, "TYPE") {
            parser.parse_identifier()?;
        }
        expect_word(parser, "ON")?;
        let name = parser.parse_object_name(false)?;
        return Ok(MySqlStatement::AlterTable { name });
    }
    no_object()
}

/// Object changed, after `ALTER`.
fn altered(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    if parse_word(parser, "SEQUENCE") {
        return Ok(MySqlStatement::Sequence {
            action: Action::Alter,
            temporary: false,
            or_replace: false,
        });
    }
    if parse_word(parser, "FUNCTION") {
        return Ok(MySqlStatement::AlterRoutine { procedure: false });
    }
    if parse_word(parser, "PROCEDURE") {
        return Ok(MySqlStatement::AlterRoutine { procedure: true });
    }
    if view_header(parser)? {
        return Ok(MySqlStatement::CreateView);
    }
    no_object()
}

/// Object dropped, after `DROP`.
fn dropped(parser: &mut Parser) -> Result<MySqlStatement, ParserError> {
    let temporary = parse_word(parser, "TEMPORARY");
    if parse_word(parser, "SEQUENCE") {
        return Ok(MySqlStatement::Sequence {
            action: Action::Drop,
            temporary,
            or_replace: false,
        });
    }
    if temporary {
        return no_object();
    }
    if parse_word(parser, "PACKAGE") {
        return Ok(MySqlStatement::Package {
            action: Action::Drop,
        });
    }
    if parse_word(parser, "INDEX") {
        parse_words(parser, &["IF", "EXISTS"]);
        parser.parse_identifier()?;
        expect_word(parser, "ON")?;
        let name: ObjectName = parser.parse_object_name(false)?;
        return Ok(MySqlStatement::AlterTable { name });
    }
    no_object()
}

/// Consumes the header of a view after `CREATE [OR REPLACE]` or `ALTER`, up
/// to its `VIEW`: `[ALGORITHM = name] [DEFINER = account]
/// [SQL SECURITY {DEFINER | INVOKER}] VIEW`. `Ok(false)` if no `VIEW` comes.
fn view_header(parser: &mut Parser) -> Result<bool, ParserError> {
    if parse_word(parser, "ALGORITHM") {
        parser.expect_token(&Token::Eq)?;
        parser.parse_identifier()?;
    }
    if parse_word(parser, "DEFINER") {
        parser.expect_token(&Token::Eq)?;
        // `CURRENT_USER`, `CURRENT_USER()`, `user`, `'user'@'host'`.
        parser.advance_token();
        skip_parentheses(parser)?;
        if parser.consume_token(&Token::AtSign) {
            parser.advance_token();
        }
    }
    if parse_words(parser, &["SQL", "SECURITY"]) {
        parser.parse_identifier()?;
    }
    Ok(parse_word(parser, "VIEW"))
}

/// Error of a statement that is none of the objects read here.
fn no_object<T>() -> Result<T, ParserError> {
    Err(ParserError::ParserError("no object".to_string()))
}

/// Parses a `RESET` at the position of the parser, before `sqlparser`,
/// which reads it as the reset of a setting of the session: `None`
/// (nothing consumed) for another statement.
pub(crate) fn parse_reset(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if !word_is(parser, 0, "RESET") {
        return None;
    }
    let words = |words: &[&str]| {
        words
            .iter()
            .enumerate()
            .all(|(n, w)| word_is(parser, n + 1, w))
    };
    let statement = if words(&["PERSIST"]) {
        MySqlStatement::PersistSetting
    } else if words(&["QUERY", "CACHE"]) {
        MySqlStatement::Command(Command::Maintenance)
    } else if words(&["MASTER"]) || words(&["BINARY", "LOGS"]) {
        MySqlStatement::Command(Command::ReplicationReset)
    } else if words(&["REPLICA"]) || words(&["SLAVE"]) {
        let mut n = 2;
        let mut all = false;
        while !matches!(
            parser.peek_nth_token_ref(n).token,
            Token::EOF | Token::SemiColon
        ) {
            all |= word_is(parser, n, "ALL");
            n += 1;
        }
        MySqlStatement::Command(if all {
            Command::ReplicationReset
        } else {
            Command::Replication
        })
    } else {
        return None;
    };
    Some(skip_to_end(parser).map(|_| statement))
}
