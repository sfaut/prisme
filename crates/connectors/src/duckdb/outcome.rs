//! What a DuckDB statement wrote, read once it ran, and the outcome a
//! session tells of it (`docs/TODO-DUCKDB.md`, decision 18). A statement
//! that writes rows without returning them (`INSERT`, `UPDATE`, `DELETE`,
//! `COPY ... TO`) gives the count of its rows changed as its result
//! (`ResultType::ChangedRows`), which `drain` reads; a write with
//! `RETURNING` gives its rows instead, and no count. DuckDB tells neither
//! the identifier of a row inserted (`RETURNING` gives it) nor notices.

use prisme_dialects::verb::StatementVerb;

use crate::blocking;
use crate::outcome::{OutcomeCounts, StatementOutcome};

/// What a statement wrote, read once it ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Ending {
    /// Rows changed, for a statement whose result is their count.
    pub(super) changed: Option<u64>,
}

impl blocking::Ending for Ending {
    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        outcome(verb, *self)
    }
}

/// Outcome of the statement of verb `verb` that ended with `ending`: the
/// rows changed, counted by what happened to them as the verb tells.
pub(super) fn outcome(verb: StatementVerb, ending: Ending) -> StatementOutcome {
    let counts = match (verb, ending.changed) {
        (StatementVerb::Insert, Some(rows)) => OutcomeCounts {
            inserted: Some(rows),
            ..OutcomeCounts::default()
        },
        (StatementVerb::Update, Some(rows)) => OutcomeCounts {
            matched: Some(rows),
            ..OutcomeCounts::default()
        },
        (StatementVerb::Delete, Some(rows)) => OutcomeCounts {
            deleted: Some(rows),
            ..OutcomeCounts::default()
        },
        _ => OutcomeCounts::default(),
    };
    StatementOutcome {
        affected: ending.changed,
        counts,
        inserted_id: None,
        warnings: None,
        notices: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_rows_changed_by_the_verb() {
        let insert = outcome(StatementVerb::Insert, Ending { changed: Some(2) });
        assert_eq!(insert.affected, Some(2));
        assert_eq!(insert.counts.inserted, Some(2));
        let delete = outcome(StatementVerb::Delete, Ending { changed: Some(3) });
        assert_eq!(delete.counts.deleted, Some(3));
        let returning = outcome(StatementVerb::Insert, Ending::default());
        assert_eq!(returning.affected, None);
        assert_eq!(returning.counts, OutcomeCounts::default());
    }
}
