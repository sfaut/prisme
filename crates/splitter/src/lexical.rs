//! Lexical rules of a dialect: what the splitter needs to tell a separator
//! from a character inside a string, a name or a comment, and what the
//! editor's highlighting needs to read the same text.
//!
//! Each dialect declares its rules (`prisme_dialects`): the splitter has no
//! code of its own per dialect.

use serde::Serialize;
use ts_rs::TS;

/// Lexical rules of a dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LexicalRules {
    /// Does `#` open a comment up to the end of the line (MySQL)?
    pub hash_comments: bool,
    /// Does `//` open a comment up to the end of the line (ClickHouse)?
    pub slash_comments: bool,
    /// Does `--` open a comment only when a space, a control character or
    /// the end of the text follows it (MySQL: `5--2` is a subtraction)?
    pub space_after_dashes: bool,
    /// Does a backslash escape the next character of a string (MySQL)?
    pub backslash_escapes: bool,
    /// Are double quotes those of a string (MySQL), rather than those of a
    /// name (SQLite)? The splitter skips their content either way.
    pub double_quoted_strings: bool,
    /// Characters that quote a name, square brackets apart (`` ` `` for
    /// MySQL, `"` and `` ` `` for SQLite).
    pub identifier_quotes: &'static str,
    /// Do square brackets quote a name (`[a b]`, SQLite)? A `]` ends it: it
    /// does not double.
    pub bracket_identifiers: bool,
    /// Is the `DELIMITER` command of the `mysql` client recognised?
    pub delimiter_command: bool,
    /// Does the body of a `CREATE TRIGGER` hold statements ended by `;`, up
    /// to a `END` that follows a `;` (SQLite, as `sqlite3_complete` reads it)?
    pub trigger_bodies: bool,
    /// Does a `BEGIN ... END` block of a `CREATE [OR REPLACE] FUNCTION` or
    /// `PROCEDURE` hold statements ended by `;` (the body in standard SQL
    /// of PostgreSQL 14 and later, `BEGIN ATOMIC ... END`), as psql reads it?
    pub routine_bodies: bool,
    /// Do block comments nest, each opening inside a comment needing its own
    /// closing (DuckDB)?
    pub nested_comments: bool,
    /// Do `$$` and `$tag$` quote a string up to the same `$$` or `$tag$`
    /// (DuckDB), its content read as is? A tag starts with a letter or `_`,
    /// as in PostgreSQL; a `$` right after a character of a name opens
    /// nothing (`a$b`, `x$$` are names).
    pub dollar_quoted_strings: bool,
    /// Does an `E` or `e` right before a quote open a string whose backslash
    /// escapes the next character (`E'it\'s'`, DuckDB), the backslash being
    /// an ordinary character of the other strings?
    pub escape_strings: bool,
    /// Does a name written without quotes hold letters beyond ASCII (`été`)?
    /// The interface quotes such a name otherwise (ClickHouse).
    pub unicode_names: bool,
}

/// Where a statement stands with respect to the body of a trigger, word after
/// word, as `sqlite3_complete` follows it: a separator ends the statement,
/// except inside the body of a `CREATE [TEMP] TRIGGER`, which only `; END ;`
/// closes. A `CASE ... END;` of the body does not, its `END` following no `;`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// Start of the statement.
    #[default]
    Start,
    /// After `EXPLAIN`, at the start.
    Explain,
    /// After `CREATE`, and `TEMP` or `TEMPORARY`.
    Create,
    /// A statement without a body: its separator ends it.
    Plain,
    /// Inside the body of a trigger.
    Trigger,
    /// Right after a `;` of the body.
    Semicolon,
    /// After `; END`: the next separator ends the trigger.
    End,
}

impl Body {
    /// State after the word `word`.
    pub(crate) fn word(self, word: &str) -> Self {
        let is = |keyword: &str| word.eq_ignore_ascii_case(keyword);
        match self {
            Self::Start if is("EXPLAIN") => Self::Explain,
            Self::Start | Self::Explain if is("CREATE") => Self::Create,
            Self::Create if is("TEMP") || is("TEMPORARY") => Self::Create,
            Self::Create if is("TRIGGER") => Self::Trigger,
            Self::Semicolon if is("END") => Self::End,
            Self::Trigger | Self::Semicolon | Self::End => Self::Trigger,
            _ => Self::Plain,
        }
    }

    /// State after a token that is no word (string, name, number sign...).
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Trigger | Self::Semicolon | Self::End => Self::Trigger,
            _ => Self::Plain,
        }
    }

    /// State after a separator, `None` if the separator ends the statement.
    pub(crate) fn separator(self) -> Option<Self> {
        matches!(self, Self::Trigger | Self::Semicolon).then_some(Self::Semicolon)
    }
}

/// Where a statement stands with respect to the blocks of a routine, word
/// after word, as psql follows them (`src/fe_utils/psqlscan.l`,
/// <https://github.com/postgres/postgres/blob/master/src/fe_utils/psqlscan.l>):
/// in a statement that starts with `CREATE [OR REPLACE] FUNCTION` or
/// `PROCEDURE`, a `BEGIN` outside parentheses opens a block, a `CASE`
/// inside a block opens one too, and an `END` closes one; a separator
/// inside a block does not end the statement.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Routine {
    /// The words read at the start of the statement.
    start: RoutineStart,
    /// Parentheses open.
    parentheses: usize,
    /// Blocks open.
    blocks: usize,
}

/// The words of `CREATE [OR REPLACE] FUNCTION | PROCEDURE` read so far.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum RoutineStart {
    /// No word yet.
    #[default]
    None,
    /// `CREATE`.
    Create,
    /// `CREATE OR`.
    Or,
    /// `CREATE OR REPLACE`.
    Replace,
    /// The statement creates a function or a procedure.
    Routine,
    /// Any other statement.
    Other,
}

impl Routine {
    /// State after the word `word`.
    pub(crate) fn word(mut self, word: &str) -> Self {
        let is = |keyword: &str| word.eq_ignore_ascii_case(keyword);
        self.start = match self.start {
            RoutineStart::None if is("CREATE") => RoutineStart::Create,
            RoutineStart::Create if is("OR") => RoutineStart::Or,
            RoutineStart::Or if is("REPLACE") => RoutineStart::Replace,
            RoutineStart::Create | RoutineStart::Replace if is("FUNCTION") || is("PROCEDURE") => {
                RoutineStart::Routine
            }
            RoutineStart::Routine => {
                if self.parentheses == 0 {
                    if is("BEGIN") || is("CASE") && self.blocks > 0 {
                        self.blocks += 1;
                    } else if is("END") {
                        self.blocks = self.blocks.saturating_sub(1);
                    }
                }
                RoutineStart::Routine
            }
            _ => RoutineStart::Other,
        };
        self
    }

    /// State after a token that is no word: a parenthesis opens or closes.
    pub(crate) fn other(mut self, byte: u8) -> Self {
        match byte {
            b'(' => self.parentheses += 1,
            b')' => self.parentheses = self.parentheses.saturating_sub(1),
            _ => {}
        }
        if self.start != RoutineStart::Routine {
            self.start = RoutineStart::Other;
        }
        self
    }

    /// Does a separator here stand inside a block, without ending the
    /// statement?
    pub(crate) fn inside(self) -> bool {
        self.blocks > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Does the separator after these words end the statement of a routine?
    fn routine_ends_after(words: &[&str]) -> bool {
        let state = words
            .iter()
            .fold(Routine::default(), |state, word| match *word {
                "(" | ")" => state.other(word.as_bytes()[0]),
                _ => state.word(word),
            });
        !state.inside()
    }

    #[test]
    fn closes_a_routine_after_the_end_of_its_blocks() {
        assert!(!routine_ends_after(&[
            "CREATE",
            "PROCEDURE",
            "p",
            "(",
            ")",
            "BEGIN",
            "ATOMIC"
        ]));
        assert!(!routine_ends_after(&[
            "create", "or", "replace", "function", "f", "BEGIN", "ATOMIC", "SELECT", "CASE", "1",
            "END"
        ]));
        assert!(routine_ends_after(&[
            "CREATE", "FUNCTION", "f", "BEGIN", "ATOMIC", "SELECT", "CASE", "1", "END", "END"
        ]));
        // A CASE outside a block, a BEGIN in parentheses or in another
        // statement opens nothing.
        assert!(routine_ends_after(&[
            "CREATE", "FUNCTION", "f", "RETURN", "CASE", "1"
        ]));
        assert!(routine_ends_after(&[
            "CREATE", "FUNCTION", "f", "(", "BEGIN", ")"
        ]));
        assert!(routine_ends_after(&["BEGIN"]));
        assert!(routine_ends_after(&["CREATE", "TABLE", "begin"]));
    }

    /// Does the separator after these words end the statement?
    fn ends_after(words: &[&str]) -> bool {
        let state = words.iter().fold(Body::default(), |state, word| {
            if *word == ";" {
                state.separator().unwrap_or_default()
            } else {
                state.word(word)
            }
        });
        state.separator().is_none()
    }

    #[test]
    fn closes_a_trigger_only_after_a_semicolon_and_end() {
        assert!(ends_after(&["SELECT", "1"]));
        assert!(!ends_after(&[
            "CREATE", "TRIGGER", "tr", "BEGIN", "SELECT", "1"
        ]));
        assert!(!ends_after(&[
            "CREATE", "temp", "TRIGGER", "tr", "BEGIN", "SELECT", "1", ";", "SELECT", "2"
        ]));
        assert!(ends_after(&[
            "CREATE", "TRIGGER", "tr", "BEGIN", "SELECT", "1", ";", "END"
        ]));
        assert!(ends_after(&[
            "EXPLAIN",
            "CREATE",
            "TEMPORARY",
            "TRIGGER",
            "tr",
            "BEGIN",
            "SELECT",
            "1",
            ";",
            "end"
        ]));
        // The END of a CASE follows no `;`.
        assert!(!ends_after(&[
            "CREATE", "TRIGGER", "tr", "BEGIN", "SELECT", "CASE", "1", "END"
        ]));
        assert!(ends_after(&["CREATE", "TABLE", "trigger_log"]));
    }
}
