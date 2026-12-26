//! Row limit and write refusal of the queries, as the client sees them. The
//! rules are those of `docs/roadmaps/V1.md`, sections 2.3 and 2.4.

use std::collections::BTreeSet;

use prisme_dialects::classify::{StatementKind, WriteKind};
use prisme_dialects::limit::{LimitError, LimitOutcome};
use prisme_dialects::qualified::QualifiedKind;

use super::protocol::LimitReport;
use crate::api::AppState;
use crate::error_detail::ErrorDetail;
use crate::settings::{self, check_row_limit};

/// Rows of a result read to its end, whatever their number.
pub(super) const NO_LIMIT: usize = usize::MAX;

/// What the settings of the user let the queries of a request do, read when
/// the request arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RunLimits {
    /// Rows of a result shown at most: the requested limit, otherwise the
    /// user's setting; `NO_LIMIT` for a cell of a notebook, whose text goes
    /// as it is.
    pub(super) max_rows: usize,
    /// Writes allowed.
    pub(super) writes: Writes,
}

/// Writes the settings of the user allow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Writes {
    /// Are the sessions read-only? Only the kinds that write no file stay
    /// allowed then (`WriteKind::allowed_read_only`).
    pub(super) read_only: bool,
    /// Kinds whose switch is on.
    pub(super) allowed: BTreeSet<WriteKind>,
    /// Kinds of statement that must name the database of their object.
    pub(super) qualified: BTreeSet<QualifiedKind>,
}

/// Limits of a request of user `user_id`, with its requested row limit.
pub(super) async fn run_limits(
    state: &AppState,
    user_id: i64,
    requested: Option<u32>,
) -> Result<RunLimits, ErrorDetail> {
    if let Some(row_limit) = requested {
        check_row_limit(row_limit).map_err(|error| error.detail())?;
    }
    let settings = state
        .with_db(move |db, _key| settings::load(db, user_id))
        .await
        .map_err(|_| ErrorDetail::SettingsUnreadable)?;
    Ok(RunLimits {
        max_rows: requested.unwrap_or(settings.row_limit) as usize,
        writes: Writes {
            read_only: settings.read_only_session,
            allowed: settings.allowed_writes.into_iter().collect(),
            qualified: settings.qualified_names.into_iter().collect(),
        },
    })
}

/// Returns the reason for the refusal if the query, of nature `kind`
/// (`classify_with`), is neither a read, a setting, a control of the
/// transaction nor a write of the kinds `writes` allows.
///
/// A write that no switch covers is refused, and so is a query that cannot
/// be parsed, as nothing proves what it does. A read-only session refuses
/// the writes, except `ATTACH` / `DETACH` under their switch, and the
/// controls of the transaction that would lift its mode.
pub(super) fn write_refusal(kind: &StatementKind, writes: &Writes) -> Option<ErrorDetail> {
    match kind {
        StatementKind::Read | StatementKind::Setting | StatementKind::Transaction => None,
        StatementKind::ReadWriteTransaction => writes
            .read_only
            .then_some(ErrorDetail::ReadWriteTransactionReadOnly),
        StatementKind::Write(kinds) => {
            if writes.read_only && !kinds.iter().all(|kind| kind.allowed_read_only()) {
                return Some(ErrorDetail::WriteReadOnly);
            }
            let kinds: Vec<WriteKind> = kinds.difference(&writes.allowed).copied().collect();
            (!kinds.is_empty()).then_some(ErrorDetail::WriteNotAllowed { kinds })
        }
        StatementKind::Forbidden => Some(ErrorDetail::WriteForbidden),
        StatementKind::XaTransaction => Some(ErrorDetail::XaTransactionUnsupported),
        StatementKind::Output(clause) => Some(ErrorDetail::OutputClauseRefused {
            clause: clause.as_str().to_string(),
        }),
        StatementKind::Unparsed => Some(ErrorDetail::UnparsedQueryRefused),
    }
}

/// Returns the reason for the refusal if the query names, among `unqualified`
/// (`unqualified_names`), objects without their database in a kind of
/// statement that the settings of the user require to name it.
pub(super) fn qualified_refusal(
    unqualified: &BTreeSet<QualifiedKind>,
    writes: &Writes,
) -> Option<ErrorDetail> {
    let kinds: Vec<QualifiedKind> = unqualified
        .intersection(&writes.qualified)
        .copied()
        .collect();
    (!kinds.is_empty()).then_some(ErrorDetail::UnqualifiedName { kinds })
}

/// Detail of a text that cannot run: no query, or several.
pub(crate) fn limit_error(error: &LimitError) -> ErrorDetail {
    match error {
        LimitError::Empty => ErrorDetail::NoQuery,
        LimitError::MultipleStatements(count) => ErrorDetail::MultipleQueries {
            count: u32::try_from(*count).unwrap_or(u32::MAX),
        },
    }
}

/// Translates the handling of the limit for the client.
pub(super) fn report(outcome: LimitOutcome) -> LimitReport {
    match outcome {
        LimitOutcome::Added => LimitReport::Added,
        LimitOutcome::UserLimit => LimitReport::UserLimit,
        LimitOutcome::NotApplicable => LimitReport::NotApplicable,
        LimitOutcome::Unparsed => LimitReport::Unparsed,
        LimitOutcome::Capped => LimitReport::Capped,
    }
}
