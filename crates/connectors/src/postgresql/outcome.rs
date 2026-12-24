//! What a statement of PostgreSQL did, in the neutral form of
//! `crate::outcome`, from the tag of its `CommandComplete`
//! (`docs/roadmaps/POSTGRESQL.md`, decision 15;
//! `docs/reference/SQL-COMPARISON.md`, section 8, "Counts of a statement"):
//! `INSERT 0 5`, `UPDATE 3`, `DELETE 1`, `MERGE 2`, `COPY 10`, `SELECT 4`. The
//! rows a statement writes are its count; PostgreSQL tells no id of an inserted
//! row (`RETURNING` gives it), and sends the notices of a statement along with
//! it.

use prisme_dialects::verb::StatementVerb;

use crate::outcome::{Notice, OutcomeCounts, StatementOutcome};

/// Verbs of the tags whose count is that of the rows written.
const WRITES: [&str; 5] = ["INSERT", "UPDATE", "DELETE", "MERGE", "COPY"];

/// Verb and count of the tag `tag`: `("INSERT", Some(5))` for `INSERT 0
/// 5`, `("CREATE TABLE", None)` for a tag without a count.
pub(super) fn verb_and_count(tag: &str) -> (&str, Option<u64>) {
    match tag.rsplit_once(' ') {
        Some((verb, count)) => match count.parse() {
            // `INSERT oid count`: the oid is 0 from 12.
            Ok(count) => (verb.split(' ').next().unwrap_or(verb), Some(count)),
            Err(_) => (tag, None),
        },
        None => (tag, None),
    }
}

/// Outcome of the statement of verb `verb`, from its tag `tag` (`None`
/// without `CommandComplete`: an empty statement, or one that failed), with
/// the notices it raised; `returns_rows` tells a statement that returns
/// rows, whose count is then that of its rows, except for a write
/// (`INSERT ... RETURNING`).
pub(super) fn outcome(
    verb: StatementVerb,
    tag: Option<&str>,
    returns_rows: bool,
    notices: Vec<Notice>,
) -> StatementOutcome {
    let (tag_verb, count) = tag.map_or(("", None), verb_and_count);
    // `CREATE TABLE ... AS` and `SELECT ... INTO` tell `SELECT n`, the rows
    // they wrote.
    let writes = WRITES.contains(&tag_verb) || (tag_verb == "SELECT" && !returns_rows);
    let affected = count.filter(|_| writes);
    StatementOutcome {
        affected,
        counts: affected.map_or_else(OutcomeCounts::default, |rows| {
            OutcomeCounts::of_verb(verb, rows)
        }),
        inserted_id: None,
        warnings: Some(notices.len() as u64),
        notices,
        ..StatementOutcome::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::NoticeLevel;

    #[test]
    fn reads_the_count_of_a_tag() {
        assert_eq!(verb_and_count("INSERT 0 5"), ("INSERT", Some(5)));
        assert_eq!(verb_and_count("UPDATE 3"), ("UPDATE", Some(3)));
        assert_eq!(verb_and_count("MERGE 2"), ("MERGE", Some(2)));
        assert_eq!(verb_and_count("SELECT 0"), ("SELECT", Some(0)));
        assert_eq!(verb_and_count("CREATE TABLE"), ("CREATE TABLE", None));
        assert_eq!(verb_and_count("BEGIN"), ("BEGIN", None));
    }

    #[test]
    fn counts_the_rows_written() {
        let insert = outcome(StatementVerb::Insert, Some("INSERT 0 2"), false, Vec::new());
        assert_eq!(insert.affected, Some(2));
        assert_eq!(insert.counts.inserted, Some(2));
        let update = outcome(StatementVerb::Update, Some("UPDATE 3"), false, Vec::new());
        assert_eq!(update.counts.matched, Some(3));
        let created = outcome(StatementVerb::Other, Some("SELECT 4"), false, Vec::new());
        assert_eq!(created.affected, Some(4));
        let read = outcome(StatementVerb::Other, Some("SELECT 4"), true, Vec::new());
        assert_eq!(read.affected, None);
        let returning = outcome(StatementVerb::Insert, Some("INSERT 0 1"), true, Vec::new());
        assert_eq!(returning.affected, Some(1));
        let ddl = outcome(
            StatementVerb::Other,
            Some("CREATE TABLE"),
            false,
            Vec::new(),
        );
        assert_eq!(ddl.affected, None);
        assert_eq!(ddl.warnings, Some(0));
    }

    #[test]
    fn carries_the_notices_of_the_statement() {
        let notice = Notice {
            level: NoticeLevel::Note,
            code: "00000".to_string(),
            message: "table \"x\" does not exist, skipping".to_string(),
        };
        let dropped = outcome(
            StatementVerb::Other,
            Some("DROP TABLE"),
            false,
            vec![notice],
        );
        assert_eq!(dropped.warnings, Some(1));
        assert!(!dropped.lacks_notices());
    }
}
