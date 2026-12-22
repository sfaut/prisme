//! What a statement of ClickHouse did, in the neutral form of
//! `crate::outcome`, from the header `X-ClickHouse-Summary` of its answer
//! (`docs/SQL-COMPARISON.md`, section 9, "Outcome of a write, mutations").
//!
//! The header leaves with the first bytes of the answer. A statement without
//! rows has then ended: its counts are whole. A statement that returns rows
//! may still read its tables: what it read is told only when the header
//! gives the whole of what it had to read, never as a part.

use prisme_dialects::verb::StatementVerb;
use reqwest::Response;
use serde_json::Value;

use crate::outcome::{OutcomeCounts, ReadCost, StatementOutcome};

/// Counts of a statement, as its header gives them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Summary {
    /// Rows read.
    read_rows: u64,
    /// Bytes read.
    read_bytes: u64,
    /// Rows it has to read, as the server expects them.
    total_rows: u64,
    /// Rows written.
    written_rows: u64,
}

impl Summary {
    /// Counts of the answer `response`, zero without the header.
    pub(super) fn of(response: &Response) -> Self {
        response
            .headers()
            .get("x-clickhouse-summary")
            .and_then(|summary| summary.to_str().ok())
            .map(Self::read)
            .unwrap_or_default()
    }

    /// Reads the text of the header, a JSON object of numbers as texts.
    fn read(text: &str) -> Self {
        let summary: Value = serde_json::from_str(text).unwrap_or_default();
        let count = |name: &str| {
            summary[name]
                .as_str()
                .and_then(|count| count.parse().ok())
                .unwrap_or(0)
        };
        Self {
            read_rows: count("read_rows"),
            read_bytes: count("read_bytes"),
            total_rows: count("total_rows_to_read"),
            written_rows: count("written_rows"),
        }
    }
}

/// Outcome of the statement of verb `verb`, from its counts `summary`.
/// `returns_rows` tells a statement that returns rows, `started_only` a
/// mutation that goes on, `exact_counts` a server that counts once the rows
/// of an insert which feeds materialized views: another one tells the rows
/// written everywhere, which are not those inserted in the table.
pub(super) fn outcome(
    verb: StatementVerb,
    summary: Summary,
    returns_rows: bool,
    started_only: bool,
    exact_counts: bool,
) -> StatementOutcome {
    let insert = verb == StatementVerb::Insert;
    let affected =
        (!returns_rows && (insert || summary.written_rows > 0)).then_some(summary.written_rows);
    let whole = !returns_rows || summary.read_rows >= summary.total_rows;
    StatementOutcome {
        affected,
        counts: match affected {
            Some(rows) if insert && exact_counts => OutcomeCounts::of_verb(verb, rows),
            _ => OutcomeCounts::default(),
        },
        read: (whole && summary.read_rows > 0).then_some(ReadCost {
            rows: summary.read_rows,
            bytes: summary.read_bytes,
        }),
        started_only,
        ..StatementOutcome::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Header of a statement that read `read` rows of `total`, and wrote
    /// `written`.
    fn summary(read: u64, total: u64, written: u64) -> Summary {
        Summary::read(&format!(
            r#"{{"read_rows":"{read}","read_bytes":"8","written_rows":"{written}","total_rows_to_read":"{total}","elapsed_ns":"1"}}"#
        ))
    }

    #[test]
    fn counts_the_rows_inserted() {
        let insert = outcome(StatementVerb::Insert, summary(2, 0, 2), false, false, true);
        assert_eq!(insert.affected, Some(2));
        assert_eq!(insert.counts.inserted, Some(2));
        // The views fed by the table counted too: not the rows inserted.
        let older = outcome(StatementVerb::Insert, summary(6, 0, 4), false, false, false);
        assert_eq!(older.affected, Some(4));
        assert_eq!(older.counts.inserted, None);
    }

    #[test]
    fn tells_no_count_of_a_mutation() {
        let started = outcome(StatementVerb::Update, summary(0, 0, 0), false, true, true);
        assert_eq!(started.affected, None);
        assert!(started.started_only);
    }

    #[test]
    fn tells_what_a_result_read_only_when_it_is_whole() {
        let read = |read, total| {
            outcome(
                StatementVerb::Other,
                summary(read, total, 0),
                true,
                false,
                true,
            )
            .read
        };
        assert_eq!(
            read(1000, 1000),
            Some(ReadCost {
                rows: 1000,
                bytes: 8
            })
        );
        assert_eq!(read(65_409, 1_000_000), None);
        assert_eq!(read(0, 0), None);
    }
}
