//! Query splitter: splits a SQL text into queries, and finds the one under
//! the cursor (Ctrl+Enter), those a selection touches (Ctrl+Shift+Enter) or
//! the selected parts of them ("Exécuter précisément").
//!
//! Splitting follows the lexical rules of the dialect (`LexicalRules`),
//! without parsing the SQL: a `;` separates two queries, except inside a
//! string (`'…'`, `"…"`, `$$…$$` and `E'…'` in DuckDB), a quoted name
//! (`` `…` ``, `[…]` in SQLite) or a comment (`-- …`, `# …` in MySQL,
//! `// …` in ClickHouse, `/* … */`, nested in DuckDB). In MySQL, the `DELIMITER`
//! command of the `mysql` client is recognised: it changes the separator (for
//! example `//` around a `CREATE PROCEDURE`) and is never sent to the server.
//! In SQLite, the body of a `CREATE TRIGGER` keeps its `;` up to its `END`.
//!
//! `split` gives the queries to run; `chunks` gives the whole text in pieces
//! (`DELIMITER` commands, queries with their comments and their separator),
//! for whoever must rewrite it without losing anything (the beautifier);
//! `text_end` tells how a query can be appended to the text (the navigator).
//!
//! Positions (`start`, `end`) are counted in UTF-16 units, like those of the
//! interface's editor (CodeMirror): a cursor compares to them directly.
//!
//! The scan goes byte by byte: all the characters that matter (quotes,
//! separators, comment markers) are ASCII, and the bytes of a multi-byte UTF-8
//! character are always at least 0x80, so they cannot be mistaken for them.
//! The scan may therefore stand inside a character: the separator is looked
//! for among the bytes, never by slicing the text there. A UTF-8 separator
//! can only match from the first byte of a character.

mod lexical;

use std::borrow::Cow;

pub use lexical::LexicalRules;
use lexical::{Body, Routine};

/// Default query separator.
const DEFAULT_DELIMITER: &str = ";";

/// Query cut out of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// Text of the query, without its separator nor the comments and spaces before it.
    pub sql: String,
    /// Start of the query in the text, in UTF-16 units: first significant character.
    pub start: usize,
    /// End of the query in the text, in UTF-16 units, separator included.
    pub end: usize,
}

/// Piece of the text, in order: put end to end, the pieces give the text
/// back, except for whitespace around `DELIMITER` commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chunk {
    /// `DELIMITER` command of the `mysql` client.
    Command {
        /// Line of the command, without the whitespace around it.
        line: String,
        /// New separator.
        delimiter: String,
    },
    /// Text of a query, with the spaces and comments before it.
    Sql {
        /// Text, without its separator; sometimes made only of whitespace
        /// and comments.
        text: String,
        /// Separator that ends it (`;`, `//`...), empty at the end of the text.
        delimiter: String,
    },
}

/// End of a text, for whoever appends a query to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEnd {
    /// Separator in force at the end of the text: `;`, or that of the last
    /// `DELIMITER` command.
    pub delimiter: String,
    /// Where the separator of the last query is missing, in UTF-16 units:
    /// right after its last significant character, before the comments and
    /// spaces that follow it. `None` if the text ends with no open query.
    pub open_end: Option<usize>,
}

/// Result of the scan of a text.
struct Scan {
    /// Commands and pieces, in order.
    events: Vec<Event>,
    /// Separator in force at the end of the text.
    delimiter: String,
    /// Byte that follows the last significant character of the text, 0 if there is none.
    token_end: usize,
    /// Bytes where a `//` opens a comment.
    slash_comments: Vec<usize>,
}

/// What the scan of the text comes across.
enum Event {
    /// `DELIMITER` command, from byte `start` to the end of its line `end`.
    Command {
        start: usize,
        end: usize,
        delimiter: String,
    },
    /// Query (or whitespace and comments only) ended by `delimiter`.
    Statement {
        /// Start of the piece: end of the previous separator or command.
        chunk_start: usize,
        /// First significant byte, absent if there are only whitespace and comments.
        first: Option<usize>,
        /// Start of the separator, or end of the text.
        body_end: usize,
        /// End of the separator.
        end: usize,
        delimiter: String,
    },
}

/// Splits `text` into queries, following the lexical rules `rules`. Empty
/// pieces (spaces, comments only) are ignored.
pub fn split(text: &str, rules: &LexicalRules) -> Vec<Statement> {
    scan(text, rules)
        .events
        .into_iter()
        .filter_map(|event| match event {
            Event::Statement {
                first: Some(first),
                body_end,
                end,
                ..
            } => Some(statement(text, first, body_end, end)),
            _ => None,
        })
        .collect()
}

/// Cuts `text` into pieces, without losing anything: `DELIMITER` commands,
/// queries with their comments, whitespace and comments at the end of the text.
pub fn chunks(text: &str, rules: &LexicalRules) -> Vec<Chunk> {
    scan(text, rules)
        .events
        .into_iter()
        .map(|event| match event {
            Event::Command {
                start,
                end,
                delimiter,
            } => Chunk::Command {
                line: text[start..end].trim().to_string(),
                delimiter,
            },
            Event::Statement {
                chunk_start,
                body_end,
                delimiter,
                ..
            } => Chunk::Sql {
                text: text[chunk_start..body_end].to_string(),
                delimiter,
            },
        })
        .collect()
}

/// Tells how a query can be appended to `text`: with which separator, and
/// where the last query lacks its own, so that the two do not make one.
pub fn text_end(text: &str, rules: &LexicalRules) -> TextEnd {
    let scan = scan(text, rules);
    let open = matches!(
        scan.events.last(),
        Some(Event::Statement { first: Some(_), delimiter, .. }) if delimiter.is_empty()
    );
    TextEnd {
        open_end: open.then(|| utf16_offset(text, scan.token_end)),
        delimiter: scan.delimiter,
    }
}

/// Writes the comments that a `//` opens with `--`, which every tokenizer of
/// SQL reads: the text keeps its length, so that a position in the one is a
/// position in the other. Unchanged in a dialect without them.
pub fn dash_comments<'a>(text: &'a str, rules: &LexicalRules) -> Cow<'a, str> {
    if !rules.slash_comments || !text.contains("//") {
        return Cow::Borrowed(text);
    }
    let mut result = text.to_string();
    for start in scan(text, rules).slash_comments {
        result.replace_range(start..start + 2, "--");
    }
    Cow::Owned(result)
}

/// Scans `text` and collects, in order, the `DELIMITER` commands and the
/// pieces that end with a separator or with the end of the text.
fn scan(text: &str, rules: &LexicalRules) -> Scan {
    let bytes = text.as_bytes();
    let mut events = Vec::new();
    let mut delimiter = DEFAULT_DELIMITER.to_string();
    // Start of the current piece, and its first significant byte if there is one.
    let mut chunk_start = 0;
    let mut start: Option<usize> = None;
    let mut token_end = 0;
    let mut slash_comments = Vec::new();
    let mut body = Body::default();
    let mut routine = Routine::default();
    let mut i = 0;

    while i < bytes.len() {
        if rules.delimiter_command
            && start.is_none()
            && at_line_start(bytes, i)
            && let Some((new_delimiter, line_end)) = delimiter_command(text, i)
        {
            // Comments before the command: a piece of their own.
            if !text[chunk_start..i].trim().is_empty() {
                events.push(Event::Statement {
                    chunk_start,
                    first: None,
                    body_end: i,
                    end: i,
                    delimiter: String::new(),
                });
            }
            events.push(Event::Command {
                start: i,
                end: line_end,
                delimiter: new_delimiter.clone(),
            });
            delimiter = new_delimiter;
            i = line_end;
            chunk_start = i;
            continue;
        }
        if bytes[i..].starts_with(delimiter.as_bytes()) {
            // A `;` of the body of a trigger is part of the statement.
            if let Some(next) = body.separator() {
                body = next;
                i += delimiter.len();
                token_end = i;
                continue;
            }
            // So is a `;` of a block of a routine.
            if routine.inside() {
                i += delimiter.len();
                token_end = i;
                continue;
            }
            body = Body::default();
            routine = Routine::default();
            events.push(Event::Statement {
                chunk_start,
                first: start.take(),
                body_end: i,
                end: i + delimiter.len(),
                delimiter: delimiter.clone(),
            });
            i += delimiter.len();
            chunk_start = i;
            continue;
        }
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'-' if is_dash_comment(bytes, i, rules.space_after_dashes) => {
                i = line_end(bytes, i);
            }
            b'#' if rules.hash_comments => i = line_end(bytes, i),
            b'/' if rules.slash_comments && bytes.get(i + 1) == Some(&b'/') => {
                slash_comments.push(i);
                i = line_end(bytes, i);
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = block_comment_end(bytes, i, rules.nested_comments);
            }
            quote @ (b'\'' | b'"' | b'`') => {
                start.get_or_insert(i);
                let escapes = rules.backslash_escapes
                    && (quote == b'\'' || quote == b'"' && rules.double_quoted_strings);
                i = quoted_end(bytes, i, quote, escapes);
                token_end = i;
                body = body.other();
            }
            b'$' if rules.dollar_quoted_strings && dollar_tag(bytes, i).is_some() => {
                start.get_or_insert(i);
                i = dollar_quoted_end(bytes, i);
                token_end = i;
                body = body.other();
            }
            b'E' | b'e'
                if rules.escape_strings
                    && bytes.get(i + 1) == Some(&b'\'')
                    && !follows_word(bytes, i) =>
            {
                start.get_or_insert(i);
                i = quoted_end(bytes, i + 1, b'\'', true);
                token_end = i;
                body = body.other();
            }
            b'[' if rules.bracket_identifiers => {
                start.get_or_insert(i);
                i = bracket_end(bytes, i);
                token_end = i;
                body = body.other();
            }
            byte if (rules.trigger_bodies || rules.routine_bodies) && is_word_byte(byte) => {
                start.get_or_insert(i);
                let end = word_end(bytes, i);
                if rules.trigger_bodies {
                    body = body.word(&text[i..end]);
                }
                if rules.routine_bodies {
                    routine = routine.word(&text[i..end]);
                }
                i = end;
                token_end = i;
            }
            byte => {
                start.get_or_insert(i);
                i += 1;
                token_end = i;
                body = body.other();
                routine = routine.other(byte);
            }
        }
    }
    if start.is_some() || !text[chunk_start..].trim().is_empty() {
        events.push(Event::Statement {
            chunk_start,
            first: start,
            body_end: bytes.len(),
            end: bytes.len(),
            delimiter: String::new(),
        });
    }
    Scan {
        events,
        delimiter,
        token_end,
        slash_comments,
    }
}

/// Index of the query under the cursor `cursor` (in UTF-16 units).
///
/// It is the last query that starts before the cursor: a cursor placed
/// between two queries (after the separator of one, before the start of the
/// next) designates the previous one. Before the first query, it is the
/// first one. `None` if there is no query.
pub fn statement_at(statements: &[Statement], cursor: usize) -> Option<usize> {
    if statements.is_empty() {
        return None;
    }
    Some(
        statements
            .iter()
            .rposition(|statement| statement.start <= cursor)
            .unwrap_or(0),
    )
}

/// Indexes of the queries that the passage from `start` to `end` (UTF-16
/// units, `end` excluded) touches: those that share at least one character
/// with it, from their first significant character to their separator. The
/// comments and spaces before a query are not part of it. An empty passage
/// touches none.
pub fn statements_in(statements: &[Statement], start: usize, end: usize) -> Vec<usize> {
    if start >= end {
        return Vec::new();
    }
    statements
        .iter()
        .enumerate()
        .filter(|(_, statement)| statement.start < end && start < statement.end)
        .map(|(index, _)| index)
        .collect()
}

/// Parts of the queries that the passage from `start` to `end` (UTF-16
/// units, `end` excluded) touches, as `statements_in` finds them: of each
/// one, only the text inside the passage, without the whitespace around it
/// nor the separator. A part left with whitespace only is left out.
pub fn pieces_in(statements: &[Statement], start: usize, end: usize) -> Vec<Statement> {
    statements_in(statements, start, end)
        .into_iter()
        .filter_map(|index| piece(&statements[index], start, end))
        .collect()
}

/// Part of `statement` inside the passage from `start` to `end` (UTF-16
/// units of the whole text), trimmed; `None` if only whitespace remains.
fn piece(statement: &Statement, start: usize, end: usize) -> Option<Statement> {
    let text = &statement.sql;
    let from = byte_at(text, start.saturating_sub(statement.start));
    let to = byte_at(text, end.saturating_sub(statement.start));
    let inside = &text[from..to];
    let first = from + inside.len() - inside.trim_start().len();
    let sql = inside.trim();
    (!sql.is_empty()).then(|| Statement {
        sql: sql.to_string(),
        start: statement.start + utf16_offset(text, first),
        end: statement.start + utf16_offset(text, first + sql.len()),
    })
}

/// Byte of `text` that starts `unit` UTF-16 units after its start; a unit
/// inside a character goes to the end of that character, a unit beyond the
/// text to its end.
fn byte_at(text: &str, unit: usize) -> usize {
    let mut units = 0;
    for (byte, character) in text.char_indices() {
        if units >= unit {
            return byte;
        }
        units += character.len_utf16();
    }
    text.len()
}

/// Builds a query from its byte positions.
fn statement(text: &str, first: usize, body_end: usize, end: usize) -> Statement {
    Statement {
        sql: text[first..body_end].trim_end().to_string(),
        start: utf16_offset(text, first),
        end: utf16_offset(text, end),
    }
}

/// Position in UTF-16 units of byte `byte` of the text.
fn utf16_offset(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

/// Tells whether byte `i` is only preceded, on its line, by spaces.
fn at_line_start(bytes: &[u8], i: usize) -> bool {
    bytes[..i]
        .iter()
        .rev()
        .take_while(|&&byte| byte != b'\n')
        .all(|&byte| byte == b' ' || byte == b'\t' || byte == b'\r')
}

/// Recognises a `DELIMITER x` command starting at byte `i` (spaces
/// included). Returns the new separator and the end of the line.
fn delimiter_command(text: &str, i: usize) -> Option<(String, usize)> {
    let end = line_end(text.as_bytes(), i);
    let line = text[i..end].trim();
    let (keyword, rest) = line.split_once(char::is_whitespace)?;
    if !keyword.eq_ignore_ascii_case("delimiter") {
        return None;
    }
    let new_delimiter = rest.split_whitespace().next()?;
    Some((new_delimiter.to_string(), end))
}

/// Tells whether `--` at byte `i` opens a comment; with `space_after`, it
/// must be followed by a space, a control character or the end of the text
/// (MySQL rule).
fn is_dash_comment(bytes: &[u8], i: usize, space_after: bool) -> bool {
    bytes.get(i + 1) == Some(&b'-')
        && (!space_after || bytes.get(i + 2).is_none_or(|&byte| byte <= b' '))
}

/// Can the byte be part of a word (letters, digits, `_`, `$`, and the bytes
/// of a non-ASCII character)?
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

/// Position following the end of the word that starts at byte `i`. It ends
/// on an ASCII byte, never inside a character.
fn word_end(bytes: &[u8], i: usize) -> usize {
    bytes[i..]
        .iter()
        .position(|&byte| !is_word_byte(byte))
        .map_or(bytes.len(), |offset| i + offset)
}

/// Position following the end of the name `[…]` opened at byte `i`: the
/// first `]`, which does not double (SQLite).
fn bracket_end(bytes: &[u8], i: usize) -> usize {
    bytes[i + 1..]
        .iter()
        .position(|&byte| byte == b']')
        .map_or(bytes.len(), |offset| i + 1 + offset + 1)
}

/// Position of the line feed that ends the line of byte `i`, or end of the text.
fn line_end(bytes: &[u8], i: usize) -> usize {
    bytes[i..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |offset| i + offset)
}

/// Position following the end of the `/* … */` comment opened at byte `i`.
/// With `nested`, each `/*` inside it needs its own `*/`.
fn block_comment_end(bytes: &[u8], i: usize, nested: bool) -> usize {
    let mut depth = 0;
    let mut j = i;
    while j + 1 < bytes.len() {
        match &bytes[j..j + 2] {
            b"/*" if depth == 0 || nested => {
                depth += 1;
                j += 2;
            }
            b"*/" => {
                depth -= 1;
                j += 2;
                if depth == 0 {
                    return j;
                }
            }
            _ => j += 1,
        }
    }
    bytes.len()
}

/// Does byte `i` follow a character of a name? An `E` or a `$` there is part
/// of the name, and opens no string.
fn follows_word(bytes: &[u8], i: usize) -> bool {
    i > 0 && is_word_byte(bytes[i - 1])
}

/// Opening `$$` or `$tag$` of a string at byte `i`, `None` if none starts
/// there: a `$` that follows no character of a name, then a tag of letters,
/// digits and `_` that starts with no digit, then a `$`.
fn dollar_tag(bytes: &[u8], i: usize) -> Option<&[u8]> {
    if follows_word(bytes, i) {
        return None;
    }
    let tag_end = bytes[i + 1..]
        .iter()
        .position(|&byte| byte == b'$' || !is_word_byte(byte))
        .map(|offset| i + 1 + offset)?;
    let starts_with_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
    (bytes[tag_end] == b'$' && !starts_with_digit).then(|| &bytes[i..=tag_end])
}

/// Position following the end of the string in dollars opened at byte `i`:
/// after the next occurrence of its opening tag, or end of the text.
fn dollar_quoted_end(bytes: &[u8], i: usize) -> usize {
    let Some(tag) = dollar_tag(bytes, i) else {
        return i + 1;
    };
    let content = i + tag.len();
    bytes[content..]
        .windows(tag.len())
        .position(|window| window == tag)
        .map_or(bytes.len(), |offset| content + offset + tag.len())
}

/// Position following the end of the string or identifier opened by `quote` at byte `i`.
///
/// A doubled quote stays in the string. With `escapes`, the backslash
/// escapes the next character.
fn quoted_end(bytes: &[u8], i: usize, quote: u8, escapes: bool) -> usize {
    let mut j = i + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' if escapes => j += 2,
            byte if byte == quote => {
                if bytes.get(j + 1) == Some(&quote) {
                    j += 2;
                } else {
                    return j + 1;
                }
            }
            _ => j += 1,
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rules of MySQL (`prisme_dialects`).
    const MYSQL: LexicalRules = LexicalRules {
        hash_comments: true,
        slash_comments: false,
        space_after_dashes: true,
        backslash_escapes: true,
        double_quoted_strings: true,
        identifier_quotes: "`",
        bracket_identifiers: false,
        delimiter_command: true,
        trigger_bodies: false,
        routine_bodies: false,
        nested_comments: false,
        dollar_quoted_strings: false,
        escape_strings: false,
        unicode_names: true,
    };

    /// Rules of SQLite (`prisme_dialects`).
    const SQLITE: LexicalRules = LexicalRules {
        hash_comments: false,
        slash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: true,
        delimiter_command: false,
        trigger_bodies: true,
        routine_bodies: false,
        nested_comments: false,
        dollar_quoted_strings: false,
        escape_strings: false,
        unicode_names: true,
    };

    /// Rules of DuckDB (`prisme_dialects`).
    const DUCKDB: LexicalRules = LexicalRules {
        hash_comments: false,
        slash_comments: false,
        space_after_dashes: false,
        backslash_escapes: false,
        double_quoted_strings: false,
        identifier_quotes: "\"`",
        bracket_identifiers: false,
        delimiter_command: false,
        trigger_bodies: false,
        routine_bodies: false,
        nested_comments: true,
        dollar_quoted_strings: true,
        escape_strings: true,
        unicode_names: true,
    };

    /// Queries of a MySQL text.
    fn sqls(text: &str) -> Vec<String> {
        sqls_of(text, &MYSQL)
    }

    /// Queries of a text, following `rules`.
    fn sqls_of(text: &str, rules: &LexicalRules) -> Vec<String> {
        split(text, rules)
            .into_iter()
            .map(|statement| statement.sql)
            .collect()
    }

    #[test]
    fn follows_the_lexical_rules_of_sqlite() {
        // `#` opens no comment, `--` needs no space, the backslash escapes nothing.
        assert_eq!(
            sqls_of(
                "SELECT 1 # x; SELECT 5--2; x\nSELECT 'a\\'; SELECT 3",
                &SQLITE
            ),
            ["SELECT 1 # x", "SELECT 5--2; x\nSELECT 'a\\'", "SELECT 3"]
        );
        // Square brackets quote a name, and their `]` does not double.
        assert_eq!(
            sqls_of("SELECT [a;b], \"c;d\", `e;f`; SELECT [x]]; 2", &SQLITE),
            ["SELECT [a;b], \"c;d\", `e;f`", "SELECT [x]]", "2"]
        );
        // DELIMITER is no command of SQLite.
        assert_eq!(
            sqls_of("DELIMITER //\nSELECT 1//", &SQLITE),
            ["DELIMITER //\nSELECT 1//"]
        );
    }

    #[test]
    fn follows_the_lexical_rules_of_duckdb() {
        // Strings in dollars end at their own tag only.
        assert_eq!(
            sqls_of("SELECT $$a;b$$; SELECT $t$a;$$;b$t$, $T1$;$T1$; 3", &DUCKDB),
            ["SELECT $$a;b$$", "SELECT $t$a;$$;b$t$, $T1$;$T1$", "3"]
        );
        // A `$` after a name, or before a digit, opens no string.
        assert_eq!(
            sqls_of(
                "SELECT 1 AS a$b$c; SELECT x$$; SELECT $1; SELECT $1$;$",
                &DUCKDB
            ),
            [
                "SELECT 1 AS a$b$c",
                "SELECT x$$",
                "SELECT $1",
                "SELECT $1$",
                "$"
            ]
        );
        // Block comments nest.
        assert_eq!(
            sqls_of("SELECT 1 /* a /* ; */ ; */; SELECT 2", &DUCKDB),
            ["SELECT 1 /* a /* ; */ ; */", "SELECT 2"]
        );
        // The backslash escapes in an `E` string only.
        assert_eq!(
            sqls_of("SELECT E'\\';', e'\\';'; SELECT 'a\\'", &DUCKDB),
            ["SELECT E'\\';', e'\\';'", "SELECT 'a\\'"]
        );
        // `#` opens no comment, `[` quotes no name, a trigger has no body.
        assert_eq!(
            sqls_of("SELECT [1, 2] # x; CREATE TRIGGER g BEGIN; END", &DUCKDB),
            ["SELECT [1, 2] # x", "CREATE TRIGGER g BEGIN", "END"]
        );
    }

    #[test]
    fn follows_the_slash_comments_of_clickhouse() {
        let rules = LexicalRules {
            slash_comments: true,
            backslash_escapes: true,
            ..DUCKDB
        };
        let text = "SELECT 'a//b', 1 // it's; DROP TABLE t\n, 2 /* // */; SELECT 3";
        assert_eq!(split(text, &rules).len(), 2);
        assert_eq!(
            dash_comments(text, &rules),
            "SELECT 'a//b', 1 -- it's; DROP TABLE t\n, 2 /* // */; SELECT 3"
        );
        // DuckDB divides whole numbers with `//`.
        assert_eq!(dash_comments("SELECT 7 // 2", &DUCKDB), "SELECT 7 // 2");
    }

    #[test]
    fn nests_no_comment_where_the_dialect_does_not() {
        assert_eq!(
            sqls("SELECT 1 /* a /* b */; SELECT 2"),
            ["SELECT 1 /* a /* b */", "SELECT 2"]
        );
    }

    #[test]
    fn keeps_the_body_of_a_postgresql_routine_whole() {
        let rules = LexicalRules {
            routine_bodies: true,
            ..DUCKDB
        };
        let procedure = "CREATE OR REPLACE PROCEDURE p() LANGUAGE sql BEGIN ATOMIC\n  \
                         INSERT INTO t VALUES (CASE WHEN true THEN 1 END);\n  \
                         INSERT INTO t VALUES (2);\nEND";
        assert_eq!(
            sqls_of(&format!("{procedure};\nSELECT 1; BEGIN; COMMIT"), &rules),
            [procedure, "SELECT 1", "BEGIN", "COMMIT"]
        );
        // Without the rule, each `;` ends a statement.
        assert_eq!(sqls_of(procedure, &DUCKDB).len(), 3);
    }

    #[test]
    fn keeps_the_body_of_a_sqlite_trigger_whole() {
        let trigger = "CREATE TEMP TRIGGER tr AFTER INSERT ON t BEGIN\n  \
                       UPDATE u SET b = CASE WHEN new.a > 0 THEN 1 END;\n  \
                       DELETE FROM v; -- ; END;\nEND";
        assert_eq!(
            sqls_of(&format!("{trigger};\nSELECT 1; SELECT 2"), &SQLITE),
            [trigger, "SELECT 1", "SELECT 2"]
        );
        // A body left open runs to the end of the text.
        assert_eq!(
            sqls_of(
                "create trigger tr after insert on t begin select 1; select 2",
                &SQLITE
            )
            .len(),
            1
        );
        // Names that hold `trigger` or `end` open nothing.
        assert_eq!(
            sqls_of(
                "CREATE TABLE trigger_log (end_at); SELECT end_at FROM trigger_log;",
                &SQLITE
            ),
            [
                "CREATE TABLE trigger_log (end_at)",
                "SELECT end_at FROM trigger_log"
            ]
        );
        // MySQL leaves triggers to DELIMITER.
        assert_eq!(sqls("CREATE TRIGGER tr BEGIN SELECT 1; END").len(), 2);
    }

    #[test]
    fn splits_on_semicolons() {
        assert_eq!(
            sqls("select * from xlist.video;\nselect * from xlist.person;\n"),
            ["select * from xlist.video", "select * from xlist.person"]
        );
        assert_eq!(sqls("SELECT 1"), ["SELECT 1"]);
        assert!(sqls("  ;; -- none\n").is_empty());
    }

    #[test]
    fn ignores_semicolons_in_strings_identifiers_and_comments() {
        assert_eq!(
            sqls("SELECT 'a;b', \"c;d\", `e;f`; SELECT 'it''s; ok', 'x\\';y'"),
            [
                "SELECT 'a;b', \"c;d\", `e;f`",
                "SELECT 'it''s; ok', 'x\\';y'"
            ]
        );
        assert_eq!(
            sqls("SELECT 1 -- end; not here\n; # none; either\nSELECT /* ; */ 2"),
            ["SELECT 1 -- end; not here", "SELECT /* ; */ 2"]
        );
    }

    #[test]
    fn double_dash_needs_a_space_to_open_a_comment() {
        assert_eq!(sqls("SELECT 5--2; SELECT 3"), ["SELECT 5--2", "SELECT 3"]);
    }

    #[test]
    fn statements_start_after_leading_comments() {
        let statements = split("-- title\n/* note */ SELECT 1;", &MYSQL);
        assert_eq!(statements[0].sql, "SELECT 1");
        assert_eq!(statements[0].start, 20);
        assert_eq!(statements[0].end, 29);
    }

    #[test]
    fn follows_the_delimiter_command() {
        let text = "DELIMITER //\nCREATE PROCEDURE p() BEGIN SELECT 1; SELECT 2; END //\ndelimiter ;\nCALL p();";
        assert_eq!(
            sqls(text),
            [
                "CREATE PROCEDURE p() BEGIN SELECT 1; SELECT 2; END",
                "CALL p()"
            ]
        );
    }

    #[test]
    fn cuts_the_whole_text_into_chunks() {
        let text = "-- purge\nDELIMITER //\nCREATE PROCEDURE p() BEGIN SELECT 1; END //\n delimiter ;\nCALL p(); # end\n";
        assert_eq!(
            chunks(text, &MYSQL),
            [
                Chunk::Sql {
                    text: "-- purge\n".to_string(),
                    delimiter: String::new(),
                },
                Chunk::Command {
                    line: "DELIMITER //".to_string(),
                    delimiter: "//".to_string(),
                },
                Chunk::Sql {
                    text: "\nCREATE PROCEDURE p() BEGIN SELECT 1; END ".to_string(),
                    delimiter: "//".to_string(),
                },
                // Whitespace alone before a command does not make a piece.
                Chunk::Command {
                    line: "delimiter ;".to_string(),
                    delimiter: ";".to_string(),
                },
                Chunk::Sql {
                    text: "\nCALL p()".to_string(),
                    delimiter: ";".to_string(),
                },
                Chunk::Sql {
                    text: " # end\n".to_string(),
                    delimiter: String::new(),
                },
            ]
        );
    }

    #[test]
    fn counts_positions_in_utf16_units() {
        // "é" counts for 1 UTF-16 unit (2 bytes), "😀" for 2 units (4 bytes).
        let statements = split("SELECT 'é😀';\nSELECT 2;", &MYSQL);
        assert_eq!(statements[0].end, 13);
        assert_eq!(statements[1].start, 14);
    }

    #[test]
    fn splits_around_multibyte_characters_outside_strings() {
        // Ticket #12: the scan stood inside "é" when looking for the separator.
        assert_eq!(
            sqls("SELECT prénom FROM élève; SELECT 'à' AS ça"),
            ["SELECT prénom FROM élève", "SELECT 'à' AS ça"]
        );
        assert_eq!(
            sqls("DELIMITER €\nSELECT ç€SELECT 2"),
            ["SELECT ç", "SELECT 2"]
        );
    }

    #[test]
    fn finds_the_statement_under_the_cursor() {
        let text = "select * from xlist.video;\n\nselect * from xlist.person;\n";
        let statements = split(text, &MYSQL);
        let second = text.find("select * from xlist.person").unwrap();

        assert_eq!(statement_at(&statements, 0), Some(0));
        assert_eq!(statement_at(&statements, 10), Some(0));
        // Empty line between the two: the previous one.
        assert_eq!(statement_at(&statements, 27), Some(0));
        assert_eq!(statement_at(&statements, second), Some(1));
        assert_eq!(statement_at(&statements, text.len()), Some(1));
        assert_eq!(statement_at(&[], 0), None);
    }

    #[test]
    fn finds_the_statements_a_passage_touches() {
        // Queries at 12..21, 23..32 and 34..43.
        let text = "-- comment\n\nSELECT 1;\n\nSELECT 2;\n\nSELECT 3;\n";
        let statements = split(text, &MYSQL);
        assert_eq!(statements_in(&statements, 0, text.len()), [0, 1, 2]);
        // A single character of the query, or its separator, is enough.
        assert_eq!(statements_in(&statements, 30, 31), [1]);
        assert_eq!(statements_in(&statements, 20, 24), [0, 1]);
        // The comment before a query and the blanks between two do not count.
        assert!(statements_in(&statements, 0, 12).is_empty());
        assert!(statements_in(&statements, 21, 23).is_empty());
        // An empty passage, a cursor, touches nothing.
        assert!(statements_in(&statements, 25, 25).is_empty());
    }

    #[test]
    fn cuts_out_the_selected_parts_of_the_statements() {
        // Queries at 0..9 and 10..53.
        let text = "SELECT 1;
SELECT id, name FROM user WHERE id > 1;";
        let statements = split(text, &MYSQL);
        let pieces = |start, end| {
            pieces_in(&statements, start, end)
                .into_iter()
                .map(|piece| (piece.sql, piece.start, piece.end))
                .collect::<Vec<_>>()
        };
        let user = text.find("user").unwrap();
        // From the second SELECT to "user": its WHERE clause is left out.
        assert_eq!(
            pieces(10, user + 4),
            [("SELECT id, name FROM user".to_string(), 10, user + 4)]
        );
        // From the first SELECT to "user": two queries, the second one cut.
        assert_eq!(
            pieces(0, user + 4),
            [
                ("SELECT 1".to_string(), 0, 8),
                ("SELECT id, name FROM user".to_string(), 10, user + 4)
            ]
        );
        // The blanks around a part go; a separator alone is no part.
        let from = text.find(" FROM").unwrap();
        assert_eq!(
            pieces(from, user + 5),
            [("FROM user".to_string(), from + 1, user + 4)]
        );
        assert!(pieces(8, 10).is_empty());
        // Positions in UTF-16 units, past a character outside the BMP.
        let statements = split("SELECT '😀', 2 FROM t;", &MYSQL);
        let piece = &pieces_in(&statements, 0, 14)[0];
        assert_eq!((piece.sql.as_str(), piece.end), ("SELECT '😀', 2", 14));
        // A separator set by DELIMITER is kept inside the parts.
        let statements = split(
            "DELIMITER //
CREATE PROCEDURE p() BEGIN SELECT 1; END//",
            &MYSQL,
        );
        assert_eq!(
            pieces_in(&statements, 0, 100)[0].sql,
            "CREATE PROCEDURE p() BEGIN SELECT 1; END"
        );
    }

    #[test]
    fn tells_how_to_append_a_query() {
        let end = |text: &str| {
            let end = text_end(text, &MYSQL);
            (end.delimiter, end.open_end)
        };
        assert_eq!(end("SELECT 1;\n"), (";".to_string(), None));
        assert_eq!(end(""), (";".to_string(), None));
        assert_eq!(end("-- notes only\n"), (";".to_string(), None));
        // Last query without its separator: it goes before the comment that follows.
        assert_eq!(
            end("SELECT 1;\nSELECT 'é' -- note\n"),
            (";".to_string(), Some(20))
        );
        assert_eq!(end("SELECT `a;b`"), (";".to_string(), Some(12)));
        // Separator of the last DELIMITER command.
        assert_eq!(end("DELIMITER //\nCALL p()//\n"), ("//".to_string(), None));
        assert_eq!(end("DELIMITER //\nCALL p()"), ("//".to_string(), Some(21)));
    }

    #[test]
    fn cursor_before_the_first_statement_designates_it() {
        let statements = split("\n\n-- comment\nSELECT 1;", &MYSQL);
        assert_eq!(statement_at(&statements, 0), Some(0));
    }
}
