//! Reading of the pieces of SQL that the catalog of ClickHouse gives as
//! text: a list of expressions, the engine of a table, and the `CREATE` of a
//! table, the only place of the TTL of its columns and of its constraints.
//! The server writes them again its own way (`formatQuery`), so that their
//! form is always the same: names of columns between backticks, clauses in a
//! fixed order.

use crate::catalog::{ConstraintInfo, ConstraintKind};

/// Characters of `text` outside its quotes and its brackets, with their
/// place; a bracket that opens or closes there is one of them.
fn top_level(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    text.char_indices().filter(move |(_, character)| {
        if std::mem::take(&mut escaped) {
            return false;
        }
        match (quote, *character) {
            (Some(_), '\\') => escaped = true,
            (Some(open), character) if character == open => quote = None,
            (Some(_), _) => {}
            (None, character @ ('\'' | '"' | '`')) => quote = Some(character),
            (None, '(' | '[' | '{') => {
                depth += 1;
                return depth == 1;
            }
            (None, ')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                return depth == 0;
            }
            (None, _) => return depth == 0,
        }
        false
    })
}

/// Parts of `text` between its commas, those in brackets or in quotes left
/// aside: the arguments of a type, the expressions of an index.
pub(super) fn split(text: &str) -> Vec<&str> {
    let commas = top_level(text).filter(|(_, character)| *character == ',');
    let mut parts = Vec::new();
    let mut start = 0;
    for (comma, _) in commas {
        parts.push(text[start..comma].trim());
        start = comma + 1;
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

/// What `text` holds before and after its last clause `word`, outside the
/// brackets and the quotes.
fn around<'a>(text: &'a str, word: &str) -> Option<(&'a str, &'a str)> {
    let clause = format!(" {word} ");
    let place = top_level(text)
        .filter(|(place, _)| text[*place..].starts_with(&clause))
        .last()?
        .0;
    Some((&text[..place], &text[place + clause.len()..]))
}

/// What `text` holds before the first of its clauses `words`.
fn before<'a>(text: &'a str, words: &[&str]) -> &'a str {
    words.iter().fold(text, |text, word| {
        around(text, word).map_or(text, |(before, _)| before)
    })
}

/// Engine of a table, its arguments included, from its whole definition
/// (`engine_full`): `ReplacingMergeTree(v)`.
pub(super) fn engine(definition: &str) -> &str {
    let end = top_level(definition).find(|(_, character)| *character == ' ');
    end.map_or(definition, |(end, _)| &definition[..end])
}

/// When the rows of a table expire, from its whole definition
/// (`engine_full`).
pub(super) fn table_ttl(definition: &str) -> Option<&str> {
    around(before(definition, &["SETTINGS"]), "TTL").map(|(_, ttl)| ttl)
}

/// What the `CREATE` of a table tells alone.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Created {
    /// Columns whose values expire, with when.
    pub ttls: Vec<(String, String)>,
    /// Constraints: conditions checked (`CHECK`), or only believed
    /// (`ASSUME`), which its definition tells.
    pub constraints: Vec<ConstraintInfo>,
}

impl Created {
    /// Reads the `CREATE` `sql`; nothing for one without a list of columns.
    pub(super) fn read(sql: &str) -> Self {
        let mut created = Self::default();
        let mut brackets = top_level(sql).filter(|(_, character)| "()".contains(*character));
        let (Some((open, _)), Some((close, _))) = (brackets.next(), brackets.next()) else {
            return created;
        };
        for item in split(&sql[open + 1..close]) {
            if let Some(constraint) = item.strip_prefix("CONSTRAINT ") {
                let Some((name, definition)) = name(constraint) else {
                    continue;
                };
                created.constraints.push(ConstraintInfo {
                    name,
                    kind: ConstraintKind::Check,
                    definition: definition.to_string(),
                    deferral: None,
                    comment: String::new(),
                });
            } else if item.starts_with('`')
                && let Some((name, definition)) = name(item)
                && let Some((_, ttl)) = around(before(definition, &["SETTINGS", "COLLATE"]), "TTL")
            {
                created.ttls.push((name, ttl.to_string()));
            }
        }
        created
    }
}

/// Name that starts `text`, its backticks and their escapes undone, and what
/// follows it.
fn name(text: &str) -> Option<(String, &str)> {
    let Some(quoted) = text.strip_prefix('`') else {
        let (name, rest) = text.split_once(' ')?;
        return Some((name.to_string(), rest));
    };
    let mut name = String::new();
    let mut characters = quoted.char_indices();
    while let Some((place, character)) = characters.next() {
        match character {
            '`' => return Some((name, quoted[place + 1..].trim_start())),
            '\\' => name.extend(characters.next().map(|(_, escaped)| escaped)),
            _ => name.push(character),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `CREATE` of a table, as 25.3 and 26.12 write it.
    const TABLE: &str = r"CREATE TABLE mz.`odd (name` (`a` UInt64 COMMENT 'it\'s, TTL key', `b` LowCardinality(Nullable(String)) DEFAULT 'x' CODEC(ZSTD(3)), `d` DateTime, `e` String TTL d + toIntervalDay(1), `odd \`name` UInt8 EPHEMERAL, INDEX i (b, lower(e)) TYPE set(10) GRANULARITY 4, CONSTRAINT c CHECK a > 0, CONSTRAINT z ASSUME a < 100, PROJECTION p (SELECT d ORDER BY d)) ENGINE = ReplacingMergeTree(d) ORDER BY (a, d) TTL d + toIntervalMonth(1) SETTINGS index_granularity = 8192 COMMENT 'table'";

    /// Definition of its engine.
    const ENGINE: &str = "ReplacingMergeTree(d, 'a b') PARTITION BY toYYYYMM(d) ORDER BY (a, d) TTL d + toIntervalMonth(1) SETTINGS index_granularity = 8192";

    #[test]
    fn reads_what_the_create_of_a_table_tells_alone() {
        let created = Created::read(TABLE);
        assert_eq!(
            created.ttls,
            [("e".to_string(), "d + toIntervalDay(1)".to_string())]
        );
        let constraints: Vec<_> = created
            .constraints
            .iter()
            .map(|constraint| (constraint.name.as_str(), constraint.definition.as_str()))
            .collect();
        assert_eq!(constraints, [("c", "CHECK a > 0"), ("z", "ASSUME a < 100")]);
        assert_eq!(
            Created::read("CREATE VIEW v AS SELECT 1"),
            Created::default()
        );
        assert_eq!(
            name(r"`odd \`name` UInt8"),
            Some(("odd `name".to_string(), "UInt8"))
        );
    }

    #[test]
    fn reads_the_engine_of_a_table() {
        assert_eq!(engine(ENGINE), "ReplacingMergeTree(d, 'a b')");
        assert_eq!(engine("Memory"), "Memory");
        assert_eq!(table_ttl(ENGINE), Some("d + toIntervalMonth(1)"));
        assert_eq!(table_ttl("MergeTree ORDER BY a"), None);
    }

    #[test]
    fn splits_at_the_commas_outside_the_brackets_and_the_quotes() {
        assert_eq!(split("b, lower(e, 'x')"), ["b", "lower(e, 'x')"]);
        assert_eq!(split(r"'a\',b', c"), [r"'a\',b'", "c"]);
        assert!(split("").is_empty());
    }
}
