//! What a SQLite statement wrote, read once it ran, and the outcome a
//! session tells of it. It comes from `changes()`, which keeps the count of
//! the last write after a statement that writes nothing: it counts only
//! when `total_changes()` grew (`docs/SQL-COMPARISON.md`, section 6).

use prisme_dialects::verb::StatementVerb;
use rusqlite::Connection;

use crate::blocking;
use crate::outcome::{OutcomeCounts, StatementOutcome};

/// What a statement wrote, read once it ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Ending {
    /// Rows the statement wrote itself (`changes()`), 0 for a statement that
    /// wrote none.
    pub(super) changes: u64,
    /// Did the statement write rows (`total_changes()` grew)?
    pub(super) wrote: bool,
    /// Row id of the row it inserted, when it inserted a single one.
    pub(super) inserted_rowid: Option<i64>,
}

/// Counters of a connection, read before a statement to tell what it wrote.
#[derive(Debug, Clone, Copy)]
pub(super) struct Counters {
    /// `total_changes()`.
    total: u64,
    /// `last_insert_rowid()`.
    rowid: i64,
}

impl Counters {
    /// Counters of `connection` now.
    pub(super) fn of(connection: &Connection) -> Self {
        Self {
            total: connection.total_changes(),
            rowid: connection.last_insert_rowid(),
        }
    }

    /// What the statement run since these counters wrote.
    pub(super) fn ending(self, connection: &Connection) -> Ending {
        let wrote = connection.total_changes() > self.total;
        let changes = if wrote { connection.changes() } else { 0 };
        let rowid = connection.last_insert_rowid();
        Ending {
            changes,
            wrote,
            inserted_rowid: (wrote && changes == 1 && rowid != self.rowid).then_some(rowid),
        }
    }
}

impl blocking::Ending for Ending {
    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        outcome(verb, *self)
    }
}

/// Outcome of a statement of verb `verb` from what it wrote. `changes()`
/// counts the rows found by an `UPDATE`, changed or not, and, for an
/// upsert or a replacement, the rows inserted and updated or replaced
/// together: only their sum is told then.
pub(super) fn outcome(verb: StatementVerb, ending: Ending) -> StatementOutcome {
    let rows = ending.changes;
    let counts = match verb {
        StatementVerb::Insert => OutcomeCounts {
            inserted: Some(rows),
            ..OutcomeCounts::default()
        },
        StatementVerb::Update => OutcomeCounts {
            matched: Some(rows),
            ..OutcomeCounts::default()
        },
        StatementVerb::Delete => OutcomeCounts {
            deleted: Some(rows),
            ..OutcomeCounts::default()
        },
        _ => OutcomeCounts::default(),
    };
    let data = matches!(
        verb,
        StatementVerb::Insert
            | StatementVerb::Replace
            | StatementVerb::Upsert
            | StatementVerb::Update
            | StatementVerb::Delete
            | StatementVerb::Truncate
    );
    StatementOutcome {
        affected: (data || ending.wrote).then_some(rows),
        counts,
        inserted_id: ending.inserted_rowid.map(|rowid| rowid.to_string()),
        warnings: None,
        notices: Vec::new(),
    }
}
