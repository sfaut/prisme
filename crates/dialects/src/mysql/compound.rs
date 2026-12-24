//! Statements of MySQL and MariaDB that hold other statements, which run
//! with them: each statement held is parsed in turn, and the whole needs
//! what they need (`mysql/classify.rs`, `classify::Needs`).
//!
//! - The compound statements that MariaDB runs outside a stored program
//!   (<https://mariadb.com/docs/server/reference/sql-statements/programmatic-compound-statements/using-compound-statements-outside-of-stored-programs>):
//!   `BEGIN NOT ATOMIC ... END`, `IF`, `CASE`, `WHILE`, `REPEAT`, `LOOP`,
//!   `FOR`, with their labels, declarations (a `DECLARE ... HANDLER` holds
//!   the statement it runs) and statements of control (`LEAVE`, `ITERATE`,
//!   `OPEN`, `FETCH`, `CLOSE`, `SIGNAL`, `RESIGNAL`, `GET DIAGNOSTICS`,
//!   `RETURN`). As a routine, such a statement runs to the end of the text,
//!   which the `DELIMITER` command of the client cuts after it.
//! - `ANALYZE [FORMAT = JSON] statement` of MariaDB, which runs the
//!   statement and gives its plan;
//! - `SET STATEMENT variable = value, ... FOR statement` of MariaDB;
//! - `EXECUTE IMMEDIATE 'text'` of MariaDB, and `PREPARE name FROM 'text'`,
//!   whose text is parsed as a statement; a text computed
//!   (`PREPARE s FROM @v`) is refused, as nothing tells what it does;
//! - `DELETE` and `UPDATE` with `FOR PORTION OF period FROM a TO b` of
//!   MariaDB, which also insert the parts of the rows outside the portion
//!   (<https://mariadb.com/docs/server/reference/sql-structure/temporal-tables/application-time-periods>).
//!
//! Workaround: `sqlparser` does not parse these statements
//! (`docs/guides/DEVELOPER.md`, section "Workarounds").

use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::mysql::commands::Command;
use crate::mysql::parser::MySqlParserDialect;
use crate::mysql::statements::{MySqlStatement, statement_tokens};
use crate::parse::{Parsed, parse_statements};
use crate::rules::executes_prepared;
use crate::words::{
    expect_end, expect_word, expect_words, expected, parse_word, parse_words, skip_to_end, word_is,
};
use crate::{Dialect, DialectOptions};

/// How a statement held runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wrap {
    /// Now, as written: `ANALYZE`, `SET STATEMENT ... FOR`.
    Runs,
    /// Now, from the text given as a string: `EXECUTE IMMEDIATE`.
    Immediate,
    /// Later, at each `EXECUTE`: `PREPARE`, a setting of the session for a
    /// read.
    Prepared,
    /// Now, with the parts of the rows outside the portion inserted again:
    /// `FOR PORTION OF`.
    Portion,
}

/// Parser of a statement of the dialect, up to its `;` or the end of the
/// text (`DialectRules::parse_statement`).
pub(crate) type ParseInner<'a> = &'a dyn Fn(&mut Parser) -> Result<Parsed, ParserError>;

/// Words that open a compound statement where a statement starts.
const COMPOUND_WORDS: [&str; 6] = ["IF", "CASE", "WHILE", "REPEAT", "LOOP", "FOR"];

/// Parses a compound statement at the position of the parser, before
/// `sqlparser` (which reads an `IF` or a `CASE` as a statement of its own):
/// `None` (nothing consumed) for another statement.
pub(crate) fn parse_compound(
    parser: &mut Parser,
    inner: ParseInner,
) -> Option<Result<MySqlStatement, ParserError>> {
    let labelled = parser.peek_nth_token_ref(1).token == Token::Colon;
    let first = usize::from(labelled) * 2;
    let opens = COMPOUND_WORDS
        .iter()
        .any(|word| word_is(parser, first, word))
        || (word_is(parser, first, "BEGIN")
            && word_is(parser, first + 1, "NOT")
            && word_is(parser, first + 2, "ATOMIC"));
    if !opens {
        return None;
    }
    let mut statements = Vec::new();
    Some(compound(parser, inner, &mut statements).map(|()| MySqlStatement::Compound { statements }))
}

/// One compound statement, `[label:] BEGIN ... END`, `IF`, `CASE`, `WHILE`,
/// `REPEAT`, `LOOP` or `FOR`, its statements added to `statements`.
fn compound(
    parser: &mut Parser,
    inner: ParseInner,
    statements: &mut Vec<Parsed>,
) -> Result<(), ParserError> {
    let label = if parser.peek_nth_token_ref(1).token == Token::Colon {
        let label = parser.parse_identifier()?;
        parser.expect_token(&Token::Colon)?;
        Some(label)
    } else {
        None
    };
    if parse_word(parser, "BEGIN") {
        parse_words(parser, &["NOT", "ATOMIC"]);
        block(parser, inner, statements, &["END"])?;
        expect_word(parser, "END")?;
    } else if parse_word(parser, "IF") {
        loop {
            parser.parse_expr()?;
            expect_word(parser, "THEN")?;
            block(parser, inner, statements, &["ELSEIF", "ELSE", "END"])?;
            if !parse_word(parser, "ELSEIF") {
                break;
            }
        }
        if parse_word(parser, "ELSE") {
            block(parser, inner, statements, &["END"])?;
        }
        expect_closing(parser, "IF")?;
    } else if parse_word(parser, "CASE") {
        if !word_is(parser, 0, "WHEN") {
            parser.parse_expr()?;
        }
        while parse_word(parser, "WHEN") {
            parser.parse_expr()?;
            expect_word(parser, "THEN")?;
            block(parser, inner, statements, &["WHEN", "ELSE", "END"])?;
        }
        if parse_word(parser, "ELSE") {
            block(parser, inner, statements, &["END"])?;
        }
        expect_closing(parser, "CASE")?;
    } else if parse_word(parser, "WHILE") {
        parser.parse_expr()?;
        expect_word(parser, "DO")?;
        block(parser, inner, statements, &["END"])?;
        expect_closing(parser, "WHILE")?;
    } else if parse_word(parser, "REPEAT") {
        block(parser, inner, statements, &["UNTIL"])?;
        expect_word(parser, "UNTIL")?;
        parser.parse_expr()?;
        expect_closing(parser, "REPEAT")?;
    } else if parse_word(parser, "LOOP") {
        block(parser, inner, statements, &["END"])?;
        expect_closing(parser, "LOOP")?;
    } else if parse_word(parser, "FOR") {
        // `FOR i IN [REVERSE] a..b DO`, `FOR row IN cursor DO`,
        // `FOR row IN (SELECT ...) DO`: values and a query, read up to `DO`.
        let mut depth = 0usize;
        while !(depth == 0 && word_is(parser, 0, "DO")) {
            match parser.next_token().token {
                Token::LParen => depth += 1,
                Token::RParen => depth = depth.saturating_sub(1),
                Token::EOF => return expected(parser, "DO"),
                _ => {}
            }
        }
        expect_word(parser, "DO")?;
        block(parser, inner, statements, &["END"])?;
        expect_closing(parser, "FOR")?;
    } else {
        return expected(parser, "BEGIN, IF, CASE, WHILE, REPEAT, LOOP or FOR");
    }
    // `END label` closes a labelled statement.
    if let Some(label) = label
        && matches!(&parser.peek_token_ref().token, Token::Word(word) if word.value.eq_ignore_ascii_case(&label.value))
    {
        parser.advance_token();
    }
    Ok(())
}

/// `END IF`, `END CASE`...: the end of the statement `kind`, or an error.
fn expect_closing(parser: &mut Parser, kind: &str) -> Result<(), ParserError> {
    expect_words(parser, &["END", kind])
}

/// Statements of a block, each followed by its `;`, up to one of the words
/// `until`, added to `statements`.
fn block(
    parser: &mut Parser,
    inner: ParseInner,
    statements: &mut Vec<Parsed>,
    until: &[&str],
) -> Result<(), ParserError> {
    while !until.iter().any(|word| word_is(parser, 0, word)) {
        if parser.peek_token_ref().token == Token::EOF {
            return expected(parser, &until.join(" or "));
        }
        element(parser, inner, statements)?;
        parser.expect_token(&Token::SemiColon)?;
    }
    Ok(())
}

/// Statements of control, which change no data: they read the variables
/// and the cursors of the block, or raise a condition.
const CONTROL_WORDS: [&str; 9] = [
    "LEAVE", "ITERATE", "OPEN", "FETCH", "CLOSE", "SIGNAL", "RESIGNAL", "GET", "RETURN",
];

/// One element of a block: a compound statement, a declaration, a
/// statement of control, or a statement of the dialect.
fn element(
    parser: &mut Parser,
    inner: ParseInner,
    statements: &mut Vec<Parsed>,
) -> Result<(), ParserError> {
    let labelled = parser.peek_nth_token_ref(1).token == Token::Colon;
    let first = usize::from(labelled) * 2;
    if word_is(parser, first, "BEGIN")
        || COMPOUND_WORDS
            .iter()
            .any(|word| word_is(parser, first, word))
    {
        return compound(parser, inner, statements);
    }
    if parse_word(parser, "DECLARE") {
        return declaration(parser, inner, statements);
    }
    if CONTROL_WORDS.iter().any(|word| word_is(parser, 0, word)) {
        return skip_statement(parser);
    }
    statements.push(inner(parser)?);
    Ok(())
}

/// A declaration, after `DECLARE`: of variables, a condition or a cursor
/// (values and a query that only runs when opened), or a handler, with the
/// statement it runs.
fn declaration(
    parser: &mut Parser,
    inner: ParseInner,
    statements: &mut Vec<Parsed>,
) -> Result<(), ParserError> {
    let handler = ["CONTINUE", "EXIT", "UNDO"]
        .iter()
        .any(|word| word_is(parser, 0, word))
        && word_is(parser, 1, "HANDLER");
    if !handler {
        return skip_statement(parser);
    }
    parser.advance_token();
    parser.advance_token();
    expect_word(parser, "FOR")?;
    loop {
        if parse_word(parser, "SQLSTATE") {
            parse_word(parser, "VALUE");
            parser.parse_literal_string()?;
        } else if !(parse_word(parser, "SQLWARNING")
            || parse_words(parser, &["NOT", "FOUND"])
            || parse_word(parser, "SQLEXCEPTION"))
        {
            parser.next_token();
        }
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    element(parser, inner, statements)
}

/// Skips a statement of the block up to its `;`, parentheses balanced.
fn skip_statement(parser: &mut Parser) -> Result<(), ParserError> {
    let mut depth = 0usize;
    loop {
        match parser.peek_token_ref().token {
            Token::SemiColon if depth == 0 => return Ok(()),
            Token::EOF => return expected(parser, ";"),
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
        parser.advance_token();
    }
}

/// Parses a statement that runs another, before `sqlparser`: `ANALYZE` of
/// a statement, `SET STATEMENT ... FOR`, `EXECUTE IMMEDIATE`, `PREPARE ...
/// FROM`. `None` (nothing consumed) for another statement.
pub(crate) fn parse_wrapping(
    parser: &mut Parser,
    dialect: Dialect,
    inner: ParseInner,
) -> Option<Result<MySqlStatement, ParserError>> {
    if word_is(parser, 0, "ANALYZE") && analyzes_statement(parser) {
        parser.advance_token();
        return Some(analyzed(parser, inner));
    }
    if word_is(parser, 0, "SET") && word_is(parser, 1, "STATEMENT") {
        return Some(set_statement(parser, inner));
    }
    if word_is(parser, 0, "EXECUTE") && word_is(parser, 1, "IMMEDIATE") {
        parser.advance_token();
        parser.advance_token();
        return Some(text_statement(parser, dialect, Wrap::Immediate, &["USING"]));
    }
    if word_is(parser, 0, "PREPARE") && word_is(parser, 2, "FROM") {
        parser.advance_token();
        parser.advance_token();
        parser.advance_token();
        return Some(text_statement(parser, dialect, Wrap::Prepared, &[]));
    }
    None
}

/// `ANALYZE [FORMAT = name] statement`, after `ANALYZE`.
fn analyzed(parser: &mut Parser, inner: ParseInner) -> Result<MySqlStatement, ParserError> {
    if parse_word(parser, "FORMAT") {
        parser.expect_token(&Token::Eq)?;
        parser.parse_identifier()?;
    }
    wrapped(parser, inner, Wrap::Runs)
}

/// Does the `ANALYZE` at the position of the parser run a statement, rather
/// than maintain tables (`ANALYZE [NO_WRITE_TO_BINLOG | LOCAL] TABLE`)?
fn analyzes_statement(parser: &Parser) -> bool {
    // `ANALYZE FORMAT = JSON statement`: the statement after the format.
    let first = if word_is(parser, 1, "FORMAT") { 4 } else { 1 };
    parser.peek_nth_token_ref(first).token == Token::LParen
        || [
            "SELECT", "WITH", "INSERT", "UPDATE", "DELETE", "REPLACE", "VALUES",
        ]
        .iter()
        .any(|word| word_is(parser, first, word))
}

/// The statement at the position of the parser, held as `wrap`.
fn wrapped(
    parser: &mut Parser,
    inner: ParseInner,
    wrap: Wrap,
) -> Result<MySqlStatement, ParserError> {
    let statement = inner(parser)?;
    Ok(MySqlStatement::Wrapped {
        statement: Box::new(statement),
        wrap,
    })
}

/// `SET STATEMENT variable = value, ... FOR statement`: the settings, up to
/// the `FOR` outside parentheses, then the statement.
fn set_statement(parser: &mut Parser, inner: ParseInner) -> Result<MySqlStatement, ParserError> {
    parser.advance_token();
    parser.advance_token();
    let mut depth = 0usize;
    while !(depth == 0 && word_is(parser, 0, "FOR")) {
        match parser.next_token().token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::EOF | Token::SemiColon => return expected(parser, "FOR"),
            _ => {}
        }
    }
    parser.advance_token();
    wrapped(parser, inner, Wrap::Runs)
}

/// The statement written in the text at the position of the parser, held
/// as `wrap`, then the words of `rest` skipped to the end (`USING`); a text
/// computed is refused.
fn text_statement(
    parser: &mut Parser,
    dialect: Dialect,
    wrap: Wrap,
    rest: &[&str],
) -> Result<MySqlStatement, ParserError> {
    let literal = match &parser.peek_token_ref().token {
        Token::SingleQuotedString(text) | Token::DoubleQuotedString(text) => Some(text.clone()),
        _ => None,
    };
    let Some(text) = literal else {
        skip_to_end(parser)?;
        return Ok(MySqlStatement::Command(Command::Dynamic));
    };
    parser.advance_token();
    if rest.iter().any(|word| word_is(parser, 0, word)) {
        skip_to_end(parser)?;
    }
    expect_end(parser)?;
    let mut statements = parse_statements(&text, dialect)?;
    if statements.len() != 1 {
        return Err(ParserError::ParserError(format!(
            "one statement expected in the text, found {}",
            statements.len()
        )));
    }
    Ok(MySqlStatement::Wrapped {
        statement: Box::new(statements.remove(0)),
        wrap,
    })
}

/// Parses a `DELETE` or an `UPDATE` with `FOR PORTION OF period FROM a TO
/// b`: the portion taken out of its tokens, the rest parsed by `sqlparser`.
/// Called after `sqlparser` failed: `None` (nothing consumed) for another
/// statement.
pub(crate) fn parse_portion(parser: &mut Parser) -> Option<Result<MySqlStatement, ParserError>> {
    if !(word_is(parser, 0, "DELETE") || word_is(parser, 0, "UPDATE")) {
        return None;
    }
    let tokens = parser
        .try_parse(|parser| {
            let tokens = statement_tokens(parser);
            without_portion(tokens)
                .ok_or_else(|| ParserError::ParserError("no portion".to_string()))
        })
        .ok()?;
    let dialect = MySqlParserDialect::new(DialectOptions::default());
    let mut statement = Parser::new(&dialect).with_tokens_with_locations(tokens);
    Some(statement.parse_statement().and_then(|tree| {
        expect_end(&statement)?;
        Ok(MySqlStatement::Wrapped {
            statement: Box::new(Parsed::Sql(tree)),
            wrap: Wrap::Portion,
        })
    }))
}

/// Words that end the portion of a `FOR PORTION OF`.
const AFTER_PORTION: [&str; 5] = ["WHERE", "SET", "ORDER", "LIMIT", "RETURNING"];

/// The tokens without their `FOR PORTION OF ... TO ...` outside parentheses,
/// `None` if there is none.
fn without_portion(mut tokens: Vec<TokenWithSpan>) -> Option<Vec<TokenWithSpan>> {
    let is_word = |token: &TokenWithSpan, expected: &str| matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected));
    let significant: Vec<usize> = (0..tokens.len())
        .filter(|&n| !matches!(tokens[n].token, Token::Whitespace(_)))
        .collect();
    let start = significant.windows(3).position(|w| {
        is_word(&tokens[w[0]], "FOR")
            && is_word(&tokens[w[1]], "PORTION")
            && is_word(&tokens[w[2]], "OF")
    })?;
    let mut depth = 0usize;
    let end = significant[start..]
        .iter()
        .find(|&&n| {
            match tokens[n].token {
                Token::LParen => depth += 1,
                Token::RParen => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && AFTER_PORTION.iter().any(|word| is_word(&tokens[n], word))
        })
        .copied()
        .unwrap_or(tokens.len());
    tokens.drain(significant[start]..end);
    Some(tokens)
}

/// Does the statement run statements beside itself
/// (`DialectRules::runs_other_statements`): a compound statement, an
/// `EXECUTE IMMEDIATE`, an `EXECUTE` of a statement prepared, or a statement
/// that holds one of them?
pub(crate) fn runs_other_statements(statement: &Parsed) -> bool {
    match statement {
        Parsed::MySql(
            MySqlStatement::Compound { .. }
            | MySqlStatement::Wrapped {
                wrap: Wrap::Immediate,
                ..
            },
        ) => true,
        Parsed::MySql(MySqlStatement::Wrapped { statement, .. }) => {
            runs_other_statements(statement)
        }
        statement => executes_prepared(statement),
    }
}
