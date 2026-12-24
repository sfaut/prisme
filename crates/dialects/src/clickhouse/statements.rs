//! Statements of ClickHouse, read by Prisme: the action of each one, its
//! object, and the names Prisme needs (`docs/reference/SQL-COMPARISON.md`,
//! section 9; `tests/fixtures/clickhouse/commands.sql`).
//!
//! The first words of a statement tell what it does; what follows them
//! (definitions, options, expressions) is skipped, brackets balanced. No
//! statement of ClickHouse hides another one inside brackets: a query cannot
//! write. Three forms hold several statements, each read in turn: `PARALLEL
//! WITH` between two of them, `WITH ... INSERT`, and `EXECUTE AS user`.
//!
//! A statement that none of these words opens is refused, as nothing proves
//! what it does.

use sqlparser::ast::ObjectName;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use super::query::{Query, at_end, parse_query, skip_brackets, skip_statement};
use crate::classify::OutputClause;
use crate::words::{expect_word, expected, parse_word, parse_words, skip_parentheses, word_is};

/// Statement of ClickHouse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ClickhouseStatement {
    /// `SELECT`, `WITH`, `FROM`, or a query in parentheses.
    Query(Query),
    /// Any other statement that only reads, whose rows take no `LIMIT`:
    /// `SHOW`, `DESCRIBE`, `EXISTS`, `EXPLAIN`, `CHECK`, `WATCH`.
    Show,
    /// A statement whose rows, or whose data, a clause exchanges with a file
    /// of the client.
    Output(OutputClause),
    /// `USE db`.
    Use,
    /// `SET a = 1, b = 2`, `SET ROLE r`: the names of the settings.
    Setting(Vec<String>),
    /// `BEGIN`, `START TRANSACTION`, `SET TRANSACTION SNAPSHOT`; `end` for
    /// `COMMIT` and `ROLLBACK`.
    Transaction {
        /// Does it end the transaction?
        end: bool,
    },
    /// `INSERT INTO t`; `function` for `INSERT INTO FUNCTION f(...)`, which
    /// writes outside the tables: a file, a bucket, another server.
    Insert {
        /// Does it write through a table function?
        function: bool,
    },
    /// `UPDATE t SET ...`.
    Update,
    /// `DELETE FROM t`.
    Delete,
    /// An action on an object.
    Object(ObjectStatement),
    /// `ALTER TABLE t`, with what its commands do.
    AlterTable {
        /// The table.
        name: Option<ObjectName>,
        /// `ALTER TEMPORARY TABLE`.
        temporary: bool,
        /// Has it an `UPDATE` command?
        update: bool,
        /// Has it a `DELETE` command?
        delete: bool,
        /// Has it any other command?
        change: bool,
        /// Has it a command that writes the data again, a mutation?
        mutation: bool,
    },
    /// `RENAME TABLE a TO b, ...`, `RENAME DICTIONARY`: each name with its
    /// new one.
    RenameTables(Vec<(ObjectName, ObjectName)>),
    /// `EXCHANGE TABLES a AND b`, `EXCHANGE DICTIONARIES`.
    Exchange,
    /// `TRUNCATE TABLE t`, `TRUNCATE ALL TABLES FROM db`: the table, if one.
    TruncateTable(Option<ObjectName>),
    /// `TRUNCATE DATABASE db`, which drops what the database holds.
    TruncateDatabase,
    /// `OPTIMIZE TABLE`.
    Optimize,
    /// `GRANT`, `REVOKE`.
    Grant,
    /// `SET DEFAULT ROLE`, `MOVE USER u TO storage`.
    AlterAccess,
    /// `KILL QUERY`, `KILL MUTATION`.
    Kill,
    /// `SYSTEM ...`; `maintenance` for the commands that neither stop nor
    /// destroy anything.
    System {
        /// Is it a command of maintenance (`MAINTENANCE_COMMANDS`)?
        maintenance: bool,
    },
    /// `BACKUP`, `SNAPSHOT`.
    Backup,
    /// `RESTORE`; `databases` when it can create whole databases.
    Restore {
        /// `RESTORE DATABASE`, `RESTORE ALL`.
        databases: bool,
    },
    /// `EXECUTE AS user`, followed by a statement or not.
    ExecuteAs(Option<Box<ClickhouseStatement>>),
    /// Statements joined by `PARALLEL WITH`.
    Parallel(Vec<ClickhouseStatement>),
}

impl ClickhouseStatement {
    /// The statements it holds, itself when it holds none.
    pub(crate) fn each(&self) -> Vec<&Self> {
        match self {
            Self::Parallel(statements) => statements.iter().flat_map(Self::each).collect(),
            Self::ExecuteAs(Some(statement)) => statement.each(),
            statement => vec![statement],
        }
    }

    /// Can it change the current database of the session: name another, drop
    /// it or rename it?
    pub(crate) fn changes_database(&self) -> bool {
        self.each().into_iter().any(|statement| match statement {
            Self::Use => true,
            Self::Object(object) => {
                object.object == ChObject::Database && object.action != Action::Create
            }
            _ => false,
        })
    }
}

/// Action on an object, and what Prisme needs of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObjectStatement {
    /// What the statement does.
    pub action: Action,
    /// Kind of the object.
    pub object: ChObject,
    /// Is a `TEMPORARY` table named?
    pub temporary: bool,
    /// Does it replace the object, dropped first (`CREATE OR REPLACE`,
    /// `REPLACE TABLE`)?
    pub replace: bool,
    /// Names of the objects; for an index, that of its table. Empty when
    /// they are not plain names (`{db:Identifier}`).
    pub names: Vec<ObjectName>,
}

/// What a statement does to its object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// `CREATE`, `ATTACH`, `REPLACE`, `UNDROP`.
    Create,
    /// `ALTER`, `RENAME DATABASE`.
    Alter,
    /// `DROP`, `DETACH`, which takes the object away until an `ATTACH`.
    Drop,
}

/// Kinds of the objects of ClickHouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChObject {
    /// `DATABASE`.
    Database,
    /// `TABLE`.
    Table,
    /// `VIEW`, `MATERIALIZED VIEW`, `LIVE VIEW`, `WINDOW VIEW`.
    View,
    /// `DICTIONARY`.
    Dictionary,
    /// `FUNCTION`.
    Function,
    /// `INDEX`, `HYPOTHETICAL INDEX`.
    Index,
    /// `ROW POLICY`, `MASKING POLICY`.
    Policy,
    /// `USER`, `ROLE`, `QUOTA`, `SETTINGS PROFILE`, `TOKEN`: the accounts
    /// and what bounds them.
    Access,
    /// `NAMED COLLECTION`: how another server is reached.
    NamedCollection,
    /// `WORKLOAD`, `RESOURCE`, `HANDLER`: settings of the whole server.
    ServerObject,
}

/// Words of each kind of object, the longest first.
const OBJECTS: &[(&[&str], ChObject)] = &[
    (&["DATABASE"], ChObject::Database),
    (&["TABLE"], ChObject::Table),
    (&["MATERIALIZED", "VIEW"], ChObject::View),
    (&["LIVE", "VIEW"], ChObject::View),
    (&["WINDOW", "VIEW"], ChObject::View),
    (&["VIEW"], ChObject::View),
    (&["DICTIONARY"], ChObject::Dictionary),
    (&["FUNCTION"], ChObject::Function),
    (&["ALL", "HYPOTHETICAL", "INDEXES"], ChObject::Index),
    (&["HYPOTHETICAL", "INDEX"], ChObject::Index),
    (&["UNIQUE", "INDEX"], ChObject::Index),
    (&["INDEX"], ChObject::Index),
    (&["ROW", "POLICY"], ChObject::Policy),
    (&["MASKING", "POLICY"], ChObject::Policy),
    (&["POLICY"], ChObject::Policy),
    (&["USER"], ChObject::Access),
    (&["ROLE"], ChObject::Access),
    (&["QUOTA"], ChObject::Access),
    (&["SETTINGS", "PROFILE"], ChObject::Access),
    (&["PROFILE"], ChObject::Access),
    (&["TOKEN"], ChObject::Access),
    (&["NAMED", "COLLECTION"], ChObject::NamedCollection),
    (&["WORKLOAD"], ChObject::ServerObject),
    (&["RESOURCE"], ChObject::ServerObject),
    (&["HANDLER"], ChObject::ServerObject),
];

/// First words of the statements that only read, `SELECT` apart.
const READS: &[&str] = &[
    "SHOW", "DESCRIBE", "DESC", "EXISTS", "EXPLAIN", "CHECK", "WATCH",
];

/// First words of the commands of `SYSTEM` that neither stop the server nor
/// destroy anything, those that drop a cache apart. Any other command, of a
/// later version included, is one of control of the server.
const MAINTENANCE_COMMANDS: &[&[&str]] = &[
    &["FLUSH"],
    &["RELOAD"],
    &["LOAD"],
    &["UNLOAD"],
    &["PREWARM"],
    &["SYNC"],
    &["CLEAR"],
    &["REFRESH"],
    &["RESTART", "REPLICA"],
    &["RESTART", "REPLICAS"],
    &["SCHEDULE", "MERGE"],
    &["WAIT", "LOADING"],
    &["WAIT", "VIEW"],
    &["CANCEL", "VIEW"],
    &["PAUSE", "VIEW"],
    &["PAUSE", "VIEWS"],
];

/// Second words of the `SYSTEM START` and `SYSTEM STOP` of maintenance:
/// background work, which resumes; not `LISTEN`, which closes the server.
const BACKGROUND_WORK: &[&str] = &[
    "MERGES",
    "TTL",
    "FETCHES",
    "MOVES",
    "REPLICATED",
    "REPLICATION",
    "DISTRIBUTED",
    "PULLING",
    "CLEANUP",
    "VIEW",
    "VIEWS",
    "VIRTUAL",
    "REDUCE",
];

/// Reads the statement at the position of the parser, up to its `;` or the
/// end of the text.
///
/// # Errors
///
/// Returns the error of a statement not understood.
pub(crate) fn parse_clickhouse_statement(
    parser: &mut Parser,
) -> Result<ClickhouseStatement, ParserError> {
    let mut statements = vec![parse_one(parser)?];
    while parse_words(parser, &["PARALLEL", "WITH"]) {
        statements.push(parse_one(parser)?);
    }
    Ok(match statements.len() {
        1 => statements.remove(0),
        _ => ClickhouseStatement::Parallel(statements),
    })
}

/// Reads one statement, up to its end or a `PARALLEL WITH`.
fn parse_one(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    use ClickhouseStatement as S;
    if starts_query(parser) {
        return query(parser);
    }
    if READS.iter().any(|word| parse_word(parser, word)) {
        return Ok(match parse_query(parser)?.1 {
            Some(output) => S::Output(output),
            None => S::Show,
        });
    }
    if parse_word(parser, "INSERT") {
        return insert(parser);
    }
    if parse_words(parser, &["EXECUTE", "AS"]) {
        parser.parse_identifier()?;
        let statement = if at_end(parser, false) {
            None
        } else {
            Some(parse_one(parser)?)
        };
        return Ok(S::ExecuteAs(statement.map(Box::new)));
    }
    let statement = if parse_word(parser, "USE") {
        S::Use
    } else if parse_word(parser, "SET") {
        set(parser)
    } else if parse_word(parser, "BEGIN") || parse_words(parser, &["START", "TRANSACTION"]) {
        S::Transaction { end: false }
    } else if parse_word(parser, "COMMIT") || parse_word(parser, "ROLLBACK") {
        S::Transaction { end: true }
    } else if parse_word(parser, "UPDATE") {
        S::Update
    } else if parse_words(parser, &["DELETE", "FROM"]) {
        S::Delete
    } else if parse_word(parser, "CREATE") || parse_word(parser, "ATTACH") {
        create(parser)?
    } else if parse_word(parser, "REPLACE") {
        object(parser, Action::Create, true)?
    } else if parse_word(parser, "UNDROP") {
        object(parser, Action::Create, false)?
    } else if parse_word(parser, "DROP") || parse_word(parser, "DETACH") {
        object(parser, Action::Drop, false)?
    } else if parse_word(parser, "ALTER") {
        return alter(parser);
    } else if parse_word(parser, "RENAME") {
        rename(parser)?
    } else if parse_words(parser, &["EXCHANGE", "TABLES"])
        || parse_words(parser, &["EXCHANGE", "DICTIONARIES"])
    {
        S::Exchange
    } else if parse_word(parser, "TRUNCATE") {
        truncate(parser)
    } else if parse_words(parser, &["OPTIMIZE", "TABLE"]) {
        S::Optimize
    } else if parse_word(parser, "GRANT") || parse_word(parser, "REVOKE") {
        S::Grant
    } else if parse_word(parser, "MOVE") {
        S::AlterAccess
    } else if parse_word(parser, "KILL") {
        S::Kill
    } else if parse_word(parser, "SYSTEM") {
        system(parser)
    } else if parse_word(parser, "BACKUP") || parse_word(parser, "SNAPSHOT") {
        S::Backup
    } else if parse_word(parser, "RESTORE") {
        S::Restore {
            databases: word_is(parser, 0, "DATABASE") || word_is(parser, 0, "ALL"),
        }
    } else {
        return expected(parser, "a statement of ClickHouse");
    };
    skip_statement(parser)?;
    Ok(statement)
}

/// Does a query start at the position of the parser?
fn starts_query(parser: &Parser) -> bool {
    let mut first = 0;
    while parser.peek_nth_token_ref(first).token == Token::LParen {
        first += 1;
    }
    ["SELECT", "WITH", "FROM"]
        .iter()
        .any(|word| word_is(parser, first, word))
}

/// Reads a query, or the `INSERT` that follows the tables of a `WITH`.
fn query(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    if word_is(parser, 0, "WITH") {
        let start = parser.index();
        while !matches!(parser.peek_token_ref().token, Token::SemiColon | Token::EOF)
            && !word_is(parser, 0, "SELECT")
            && !word_is(parser, 0, "FROM")
        {
            if parse_words(parser, &["INSERT", "INTO"]) {
                parser.prev_token();
                return insert(parser);
            }
            if parser.peek_token_ref().token == Token::LParen {
                skip_parentheses(parser)?;
            } else {
                parser.advance_token();
            }
        }
        while parser.index() > start {
            parser.prev_token();
        }
    }
    let (query, output) = parse_query(parser)?;
    Ok(match output {
        Some(output) => ClickhouseStatement::Output(output),
        None => ClickhouseStatement::Query(query),
    })
}

/// Reads an `INSERT`, from the word that follows it.
fn insert(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    expect_word(parser, "INTO")?;
    let table = parse_word(parser, "TABLE");
    // `INSERT INTO function (a) ...` names a table.
    let function = word_is(parser, 0, "FUNCTION")
        && matches!(parser.peek_nth_token_ref(1).token, Token::Word(_))
        && (table
            || !["SELECT", "WITH", "VALUES", "SETTINGS", "FORMAT", "FROM"]
                .iter()
                .any(|word| word_is(parser, 1, word)));
    while !at_end(parser, true) {
        if parse_words(parser, &["FROM", "INFILE"]) {
            skip_statement(parser)?;
            return Ok(ClickhouseStatement::Output(OutputClause::FromInfile));
        }
        if starts_query(parser) {
            skip_statement(parser)?;
        } else if word_is(parser, 0, "FORMAT")
            && matches!(parser.peek_nth_token_ref(1).token, Token::Word(_))
        {
            // The rows themselves, in the format named: no SQL.
            while !at_end(parser, false) {
                parser.advance_token();
            }
        } else if parser.peek_token_ref().token == Token::LParen {
            skip_parentheses(parser)?;
        } else {
            parser.advance_token();
        }
    }
    Ok(ClickhouseStatement::Insert { function })
}

/// Reads a `SET`, from the word that follows it.
fn set(parser: &mut Parser) -> ClickhouseStatement {
    if parse_words(parser, &["DEFAULT", "ROLE"]) {
        return ClickhouseStatement::AlterAccess;
    }
    if parse_words(parser, &["TRANSACTION", "SNAPSHOT"]) {
        return ClickhouseStatement::Transaction { end: false };
    }
    // Each name of `a = 1, b = 2`: a word that an `=` follows.
    let mut names = Vec::new();
    let mut rank = 0;
    loop {
        match &parser.peek_nth_token_ref(rank).token {
            Token::SemiColon | Token::EOF => break,
            Token::Word(word) if parser.peek_nth_token_ref(rank + 1).token == Token::Eq => {
                names.push(word.value.clone());
            }
            _ => {}
        }
        rank += 1;
    }
    ClickhouseStatement::Setting(names)
}

/// Reads a `CREATE` or an `ATTACH`, from the word that follows it.
fn create(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    let replace = parse_words(parser, &["OR", "REPLACE"]);
    // `CREATE DEFINER = u SQL SECURITY DEFINER VIEW v`.
    if word_is(parser, 0, "DEFINER") || word_is(parser, 0, "SQL") {
        while !(word_is(parser, 0, "VIEW") || word_is(parser, 0, "MATERIALIZED")) {
            if parser.peek_token_ref().token == Token::EOF {
                return expected(parser, "VIEW");
            }
            parser.advance_token();
        }
    }
    object(parser, Action::Create, replace)
}

/// Reads the kind and the names of the object of a statement, from the word
/// that follows its action.
fn object(
    parser: &mut Parser,
    action: Action,
    replace: bool,
) -> Result<ClickhouseStatement, ParserError> {
    let temporary = parse_word(parser, "TEMPORARY");
    let object = object_kind(parser)?;
    let _ = parse_words(parser, &["IF", "NOT", "EXISTS"])
        || parse_words(parser, &["IF", "EXISTS"])
        || parse_words(parser, &["IF", "EMPTY"]);
    if at_end(parser, false) {
        return expected(parser, "a name");
    }
    let mut names = Vec::new();
    while let Some(name) = object_name(parser) {
        names.push(name);
        if action != Action::Drop || !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    // An index is named by its table: `DROP INDEX i ON t`.
    if object == ChObject::Index {
        names.clear();
        if parse_word(parser, "ON") {
            names.extend(object_name(parser));
        }
    }
    Ok(ClickhouseStatement::Object(ObjectStatement {
        action,
        object,
        temporary,
        replace,
        names,
    }))
}

/// Reads the words of a kind of object.
fn object_kind(parser: &mut Parser) -> Result<ChObject, ParserError> {
    match OBJECTS.iter().find(|(words, _)| parse_words(parser, words)) {
        Some((_, object)) => Ok(*object),
        None => expected(parser, "a kind of object of ClickHouse"),
    }
}

/// Reads a name (`t`, `db.t`); `None`, consuming nothing, where there is no
/// plain one (`{db:Identifier}`, `'u'`).
fn object_name(parser: &mut Parser) -> Option<ObjectName> {
    match parser.peek_token_ref().token {
        Token::Word(_) => parser
            .maybe_parse(|parser| parser.parse_object_name(false))
            .ok()?,
        _ => None,
    }
}

/// Words that open the mutations among the commands of an `ALTER TABLE`,
/// which go on after its answer by default (`mutations_sync`); the others
/// (`CLEAR COLUMN`, `MODIFY COLUMN`...) wait for their end (`alter_sync`).
const MUTATIONS: [&str; 4] = ["UPDATE", "DELETE", "MATERIALIZE", "APPLY"];

/// Reads an `ALTER`, from the word that follows it, up to its end.
fn alter(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    let temporary = parse_words(parser, &["TEMPORARY", "TABLE"]);
    if !temporary && !parse_word(parser, "TABLE") {
        let statement = object(parser, Action::Alter, false)?;
        skip_statement(parser)?;
        return Ok(statement);
    }
    let _ = parse_words(parser, &["IF", "EXISTS"]);
    let name = object_name(parser);
    if name.is_none() {
        skip_brackets(parser)?;
    }
    if parse_words(parser, &["ON", "CLUSTER"]) {
        parser.advance_token();
    }
    let [mut update, mut delete, mut change, mut mutation] = [false; 4];
    loop {
        // Each command can stand in parentheses.
        let first = usize::from(parser.peek_token_ref().token == Token::LParen);
        mutation |= MUTATIONS.iter().any(|word| word_is(parser, first, word));
        if word_is(parser, first, "UPDATE") {
            update = true;
        } else if word_is(parser, first, "DELETE") {
            delete = true;
        } else if !assignment(parser) {
            change = true;
        }
        skip_command(parser)?;
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    Ok(ClickhouseStatement::AlterTable {
        name,
        temporary,
        update,
        delete,
        change,
        mutation,
    })
}

/// Is what stands at the position of the parser the next assignment of an
/// `UPDATE a = 1, b = 2`, rather than another command?
fn assignment(parser: &Parser) -> bool {
    let mut rank = 1;
    while parser.peek_nth_token_ref(rank).token == Token::Period {
        rank += 2;
    }
    parser.peek_nth_token_ref(rank).token == Token::Eq
}

/// Skips a command of an `ALTER TABLE`, up to the comma that follows it, or
/// to the end of the statement.
fn skip_command(parser: &mut Parser) -> Result<(), ParserError> {
    let start = parser.index();
    let mut depth = 0usize;
    loop {
        match &parser.peek_token_ref().token {
            Token::SemiColon | Token::EOF if depth > 0 => {
                return expected(parser, "a closing bracket");
            }
            Token::SemiColon | Token::EOF => break,
            Token::Comma if depth == 0 => break,
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace if depth == 0 => {
                return expected(parser, "end of statement");
            }
            Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
            _ if depth == 0 && at_end(parser, true) => break,
            _ => {}
        }
        parser.advance_token();
    }
    if parser.index() == start {
        return expected(parser, "a command of ALTER TABLE");
    }
    Ok(())
}

/// Reads a `RENAME`, from the word that follows it.
fn rename(parser: &mut Parser) -> Result<ClickhouseStatement, ParserError> {
    if parse_word(parser, "DATABASE") {
        return Ok(ClickhouseStatement::Object(ObjectStatement {
            action: Action::Alter,
            object: ChObject::Database,
            temporary: false,
            replace: false,
            names: Vec::new(),
        }));
    }
    let _ = parse_word(parser, "TABLE") || parse_word(parser, "DICTIONARY");
    let mut names = Vec::new();
    loop {
        let _ = parse_words(parser, &["IF", "EXISTS"]);
        let from = object_name(parser);
        if from.is_none() {
            skip_brackets(parser)?;
        }
        expect_word(parser, "TO")?;
        names.extend(from.zip(object_name(parser)));
        if !parser.consume_token(&Token::Comma) {
            return Ok(ClickhouseStatement::RenameTables(names));
        }
    }
}

/// Reads a `TRUNCATE`, from the word that follows it.
fn truncate(parser: &mut Parser) -> ClickhouseStatement {
    if parse_word(parser, "DATABASE") {
        return ClickhouseStatement::TruncateDatabase;
    }
    if parse_words(parser, &["ALL", "TABLES"]) || parse_words(parser, &["TABLES", "FROM"]) {
        return ClickhouseStatement::TruncateTable(None);
    }
    let _ = parse_word(parser, "TEMPORARY");
    let _ = parse_word(parser, "TABLE");
    let _ = parse_words(parser, &["IF", "EXISTS"]);
    ClickhouseStatement::TruncateTable(object_name(parser))
}

/// Reads a `SYSTEM`, from the word that follows it.
fn system(parser: &Parser) -> ClickhouseStatement {
    let starts = |words: &[&str]| {
        words
            .iter()
            .enumerate()
            .all(|(rank, word)| word_is(parser, rank, word))
    };
    let background = (word_is(parser, 0, "START") || word_is(parser, 0, "STOP"))
        && BACKGROUND_WORK.iter().any(|word| word_is(parser, 1, word));
    ClickhouseStatement::System {
        maintenance: background
            || MAINTENANCE_COMMANDS.iter().any(|words| starts(words))
            || drops_cache(parser),
    }
}

/// Does the command drop a cache (`DROP MARK CACHE`, `DROP FILESYSTEM CACHE
/// 'c'`)? Every word up to `CACHE` names it; those of a replica never do.
fn drops_cache(parser: &Parser) -> bool {
    const REPLICAS: [&str; 4] = ["REPLICA", "DATABASE", "CATALOG", "AMBER"];
    word_is(parser, 0, "DROP")
        && !REPLICAS.iter().any(|word| word_is(parser, 1, word))
        && (1..)
            .take_while(|rank| matches!(parser.peek_nth_token_ref(*rank).token, Token::Word(_)))
            .any(|rank| word_is(parser, rank, "CACHE") || word_is(parser, rank, "CACHES"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;
    use crate::parse::{Parsed, parse_statements};

    /// The statement `sql`.
    fn statement(sql: &str) -> ClickhouseStatement {
        match parse_statements(sql, Dialect::Clickhouse)
            .unwrap()
            .remove(0)
        {
            Parsed::Clickhouse(statement) => statement,
            other => panic!("{sql}: {other:?}"),
        }
    }

    #[test]
    fn reads_the_commands_of_an_alter_table() {
        for (sql, expected) in [
            (
                "ALTER TABLE t UPDATE a = 1, b = [1, 2] WHERE c = 3",
                [true, false, false],
            ),
            ("ALTER TABLE t DELETE WHERE a = 1", [false, true, false]),
            (
                "ALTER TABLE t UPDATE a = 1 WHERE b, DELETE WHERE c",
                [true, true, false],
            ),
            (
                "ALTER TABLE t UPDATE a = 1 WHERE b, DROP COLUMN c",
                [true, false, true],
            ),
            (
                "ALTER TABLE t UPDATE a = 1, delete = 2 WHERE b",
                [true, true, false],
            ),
            (
                "ALTER TABLE t (DELETE WHERE a), (ADD COLUMN b UInt8)",
                [false, true, true],
            ),
            (
                "ALTER TABLE t ON CLUSTER c DROP PART 'x'",
                [false, false, true],
            ),
            (
                "ALTER TABLE {t:Identifier} DROP COLUMN c",
                [false, false, true],
            ),
        ] {
            let ClickhouseStatement::AlterTable {
                update,
                delete,
                change,
                ..
            } = statement(sql)
            else {
                panic!("{sql}");
            };
            assert_eq!([update, delete, change], expected, "{sql}");
        }
    }

    #[test]
    fn reads_every_statement_of_a_parallel_with() {
        for sql in [
            "SELECT 1 PARALLEL WITH DROP TABLE t",
            "INSERT INTO t SELECT 1 PARALLEL WITH DROP TABLE t",
            "INSERT INTO t VALUES (1) PARALLEL WITH DROP TABLE t",
            "ALTER TABLE t DROP COLUMN a PARALLEL WITH DROP TABLE t",
            "(SELECT 1) PARALLEL WITH DROP TABLE t",
        ] {
            let ClickhouseStatement::Parallel(statements) = statement(sql) else {
                panic!("{sql}");
            };
            assert!(
                matches!(&statements[1], ClickhouseStatement::Object(drop)
                    if drop.action == Action::Drop),
                "{sql}"
            );
        }
    }
}
