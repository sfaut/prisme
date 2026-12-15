//! Classification of the statements of MySQL and MariaDB, for the write
//! switches (`classify.rs`): the statements Prisme parses itself
//! (`mysql/statements.rs`), and a `SELECT ... INTO @v` read by `sqlparser`,
//! which sets variables.

use sqlparser::ast::{SetExpr, Statement};

use crate::classify::{Need, WriteKind, all_temporary, on};
use crate::mysql::statements::MySqlStatement;
use crate::parse::Parsed;
use crate::temporary::TableName;

/// What a statement of MySQL or MariaDB needs, `None` when the rules shared
/// by the dialects apply (`classify.rs`); `temporary` tells the temporary
/// tables of the connection.
pub(crate) fn need(statement: &Parsed, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    match statement {
        Parsed::MySql(statement) => Some(statement_need(statement, temporary)),
        // Sets variables: a setting of the session, as the `INTO @v` that
        // follows the `FROM`.
        Parsed::Sql(Statement::Query(query)) if matches!(query.body.as_ref(), SetExpr::Select(select) if select.into.is_some()) => {
            Some(Need::Setting)
        }
        _ => None,
    }
}

/// What a statement of `mysql/statements.rs` needs.
fn statement_need(statement: &MySqlStatement, temporary: &dyn Fn(&TableName) -> bool) -> Need {
    match statement {
        // The default of the sessions that open later, on the whole server.
        MySqlStatement::SetTransaction { global: true, .. } => {
            Need::Write(vec![WriteKind::ServerSettings])
        }
        MySqlStatement::SelectInto { file: false, .. } => Need::Setting,
        MySqlStatement::SetTransaction { read_write, .. }
        | MySqlStatement::StartTransaction { read_write } => Need::Transaction {
            read_write: *read_write,
        },
        MySqlStatement::EndTransaction { .. } => Need::Transaction { read_write: false },
        MySqlStatement::Xa => Need::Xa,
        statement => write_kinds(statement, temporary).map_or(Need::Forbidden, Need::Write),
    }
}

/// Kinds of a write that `sqlparser` does not parse, `None` for a statement
/// that writes nothing (a control of the transaction); `temporary` tells the
/// temporary tables of the connection.
fn write_kinds(
    statement: &MySqlStatement,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Option<Vec<WriteKind>> {
    match statement {
        // The driver reads no file of the client: asked for one, it closes
        // the session (measured on MariaDB 12.3.3, whose `local_infile` is
        // on by default; `docs/SQL-COMPARISON.md`, section 3.22).
        MySqlStatement::LoadData { local: true, .. } => return None,
        // The rows of the same key are deleted first.
        MySqlStatement::LoadData { replace: true, .. } => {
            return Some(vec![WriteKind::Insert, WriteKind::Delete]);
        }
        _ => {}
    }
    Some(vec![match statement {
        MySqlStatement::CreateProcedure { .. } => WriteKind::CreateProcedure,
        MySqlStatement::CreateFunction { .. } => WriteKind::CreateFunction,
        MySqlStatement::CreateEvent { .. } => WriteKind::CreateEvent,
        MySqlStatement::AlterEvent { .. } => WriteKind::AlterEvent,
        MySqlStatement::DropEvent { .. } => WriteKind::DropEvent,
        MySqlStatement::AlterDatabase { .. } => WriteKind::AlterSchema,
        MySqlStatement::CreateTrigger { .. } => WriteKind::CreateTrigger,
        MySqlStatement::CreateAccount => WriteKind::CreateRole,
        MySqlStatement::AlterAccount => WriteKind::AlterRole,
        MySqlStatement::DropAccount => WriteKind::DropRole,
        MySqlStatement::Privileges => WriteKind::Grant,
        MySqlStatement::CreateServer => WriteKind::CreateServer,
        MySqlStatement::AlterServer => WriteKind::AlterServer,
        MySqlStatement::DropServer => WriteKind::DropServer,
        MySqlStatement::LoadData { .. } => WriteKind::Insert,
        MySqlStatement::PersistSetting => WriteKind::ServerSettings,
        MySqlStatement::SelectInto { file: true, .. } => WriteKind::FileWrite,
        MySqlStatement::AlterTable { name } => on(
            all_temporary([name], temporary),
            WriteKind::AlterTable,
            WriteKind::AlterTemporaryTable,
        ),
        MySqlStatement::SetTransaction { .. }
        | MySqlStatement::StartTransaction { .. }
        | MySqlStatement::EndTransaction { .. }
        | MySqlStatement::SelectInto { file: false, .. }
        | MySqlStatement::Xa => return None,
    }])
}
