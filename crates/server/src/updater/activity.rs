//! What Prisme is doing that an installation must not cut: the statements
//! running, the transactions open and the exports running
//! (`docs/roadmaps/UPDATE.md`, decision 6). The installation restarts Prisme:
//! it waits until none of them is left, or asks the user to confirm.
//!
//! The counters are moved by the sessions of the queries
//! (`query_session/session.rs`, `query_session/execution.rs`); the exports
//! are counted by their registry (`exports.rs`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use prisme_connectors::api::TransactionState;
use serde::Serialize;
use ts_rs::TS;

/// Counters of the work in progress.
#[derive(Default)]
pub(crate) struct Activity {
    /// Statements running.
    statements: AtomicUsize,
    /// Sessions with a transaction open (or failed, not yet rolled back).
    transactions: AtomicUsize,
}

/// A statement running: counted until the guard is dropped.
pub(crate) struct StatementGuard<'a> {
    /// The counters it was counted in.
    activity: &'a Activity,
}

impl Drop for StatementGuard<'_> {
    fn drop(&mut self) {
        self.activity.statements.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Watches the transaction of a session until the session ends: a
/// transaction still open then stops being counted.
pub(crate) struct TransactionWatch<'a> {
    /// The counters the transaction is counted in.
    activity: &'a Activity,
    /// State of the transaction of the session.
    transaction: &'a Mutex<TransactionState>,
}

impl Drop for TransactionWatch<'_> {
    fn drop(&mut self) {
        let open = self
            .transaction
            .lock()
            .is_ok_and(|state| *state != TransactionState::None);
        if open {
            self.activity.transactions.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Activity {
    /// Counts a statement that starts to run.
    pub(crate) fn statement(&self) -> StatementGuard<'_> {
        self.statements.fetch_add(1, Ordering::Relaxed);
        StatementGuard { activity: self }
    }

    /// Watches the `transaction` of a session that starts, until it ends.
    pub(crate) fn watch<'a>(
        &'a self,
        transaction: &'a Mutex<TransactionState>,
    ) -> TransactionWatch<'a> {
        TransactionWatch {
            activity: self,
            transaction,
        }
    }

    /// Counts the change of a session's transaction, from `before` to `after`.
    pub(crate) fn transaction_changed(&self, before: TransactionState, after: TransactionState) {
        let was_open = before != TransactionState::None;
        let is_open = after != TransactionState::None;
        match (was_open, is_open) {
            (false, true) => {
                self.transactions.fetch_add(1, Ordering::Relaxed);
            }
            (true, false) => {
                self.transactions.fetch_sub(1, Ordering::Relaxed);
            }
            _ => {}
        }
    }

    /// What is in progress, with the `exports` the registry counts.
    pub(crate) fn busy(&self, exports: u32) -> Busy {
        let count = |counter: &AtomicUsize| {
            u32::try_from(counter.load(Ordering::Relaxed)).unwrap_or(u32::MAX)
        };
        Busy {
            statements: count(&self.statements),
            transactions: count(&self.transactions),
            exports,
        }
    }
}

/// The work in progress that an installation would cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct Busy {
    /// Statements running.
    pub statements: u32,
    /// Transactions open.
    pub transactions: u32,
    /// Exports running.
    pub exports: u32,
}

impl Busy {
    /// Is nothing in progress?
    pub(crate) fn is_idle(self) -> bool {
        self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_statements_running() {
        let activity = Activity::default();
        assert!(activity.busy(0).is_idle());
        let first = activity.statement();
        let second = activity.statement();
        assert_eq!(activity.busy(0).statements, 2);
        drop(first);
        assert_eq!(activity.busy(0).statements, 1);
        drop(second);
        assert!(activity.busy(0).is_idle());
    }

    #[test]
    fn counts_a_transaction_from_its_opening_to_its_end() {
        let activity = Activity::default();
        activity.transaction_changed(TransactionState::None, TransactionState::Open);
        assert_eq!(activity.busy(0).transactions, 1);
        // Open then failed: still one.
        activity.transaction_changed(TransactionState::Open, TransactionState::Failed);
        assert_eq!(activity.busy(0).transactions, 1);
        activity.transaction_changed(TransactionState::Failed, TransactionState::None);
        assert!(activity.busy(0).is_idle());
    }

    #[test]
    fn stops_counting_the_transaction_of_a_session_that_ends() {
        let activity = Activity::default();
        let transaction = Mutex::new(TransactionState::None);
        {
            let _watch = activity.watch(&transaction);
            activity.transaction_changed(TransactionState::None, TransactionState::Open);
            *transaction.lock().unwrap() = TransactionState::Open;
            assert_eq!(activity.busy(0).transactions, 1);
        }
        assert!(activity.busy(0).is_idle());
    }

    #[test]
    fn adds_the_exports_to_the_work_in_progress() {
        let busy = Activity::default().busy(2);
        assert_eq!(busy.exports, 2);
        assert!(!busy.is_idle());
    }
}
