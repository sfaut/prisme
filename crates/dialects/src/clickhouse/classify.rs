//! Classification of the statements of ClickHouse, for the write switches
//! (`classify.rs`), from the decision 11 of `docs/roadmaps/CLICKHOUSE.md`:
//!
//! - `ALTER TABLE ... UPDATE` / `DELETE`: "UPDATE" and "DELETE", as the
//!   statements of these names; the other commands: "ALTER TABLE";
//! - databases under the switches of the schemas, as for MySQL; dictionaries
//!   as tables; row and masking policies, as those of PostgreSQL, and indexes
//!   under "ALTER TABLE"; `EXCHANGE` as `RENAME`;
//! - `DETACH` as `DROP`: the object is gone until its `ATTACH`, which is
//!   under the switch of the `CREATE`, as `UNDROP`;
//! - `TRUNCATE DATABASE` drops the tables and the views of the database
//!   (measured): their `DROP`;
//! - users, roles, quotas, settings profiles and tokens under the switches
//!   of the roles; named collections, which hold how another server is
//!   reached, under those of the servers; workloads, resources and handlers
//!   under the settings of the server;
//! - `INSERT INTO FUNCTION`, `BACKUP`: "Writing files", as they write
//!   outside the tables;
//! - `RESTORE`: the creation and the filling of what it restores;
//! - `OPTIMIZE` and the commands of `SYSTEM` that destroy nothing:
//!   "Maintenance"; the others: the control of the server; `KILL`: the
//!   queries of the server;
//! - a `SET` that can lift the read-only mode of a session (`readonly`,
//!   `allow_ddl`) is refused there, as a `READ WRITE` transaction.

use sqlparser::ast::ObjectName;

use super::statements::{Action, ChObject, ClickhouseStatement, ObjectStatement};
use crate::classify::{Need, Needs, WriteKind, all_temporary, on};
use crate::parse::Parsed;
use crate::temporary::TableName;

/// Settings whose change can lift the read-only mode of the session.
const READ_ONLY_SETTINGS: [&str; 2] = ["readonly", "allow_ddl"];

/// What a statement of ClickHouse needs, `None` for one of another dialect;
/// `temporary` tells the temporary tables of the connection.
pub(crate) fn need(statement: &Parsed, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    match statement {
        Parsed::Clickhouse(statement) => Some(statement_need(statement, temporary)),
        _ => None,
    }
}

/// What a statement needs.
fn statement_need(statement: &ClickhouseStatement, temporary: &dyn Fn(&TableName) -> bool) -> Need {
    use ClickhouseStatement as S;
    use WriteKind::*;
    let kinds = match statement {
        S::Query(_) | S::Show | S::Use => return Need::Read,
        S::Output(clause) => return Need::Output(*clause),
        S::Setting(names)
            if names
                .iter()
                .any(|name| READ_ONLY_SETTINGS.contains(&name.as_str())) =>
        {
            return Need::Transaction { read_write: true };
        }
        S::Setting(_) | S::ExecuteAs(None) => return Need::Setting,
        S::Transaction { .. } => return Need::Transaction { read_write: false },
        S::ExecuteAs(Some(statement)) => return statement_need(statement, temporary),
        S::Parallel(statements) => {
            let mut needs = Needs::default();
            for statement in statements {
                if let Err(refusal) = needs.add_need(statement_need(statement, temporary)) {
                    return refusal.into();
                }
            }
            return needs.need();
        }
        S::Insert { function } => vec![if *function { FileWrite } else { Insert }],
        S::Update => vec![Update],
        S::Delete => vec![Delete],
        S::Object(object) => object_kinds(object, temporary),
        S::AlterTable {
            name,
            temporary: written,
            update,
            delete,
            change,
            mutation: _,
        } => {
            let on_temporary = *written || all_temporary(name, temporary);
            let mut kinds = Vec::new();
            if *update {
                kinds.push(Update);
            }
            if *delete {
                kinds.push(Delete);
            }
            if *change {
                kinds.push(on(on_temporary, AlterTable, AlterTemporaryTable));
            }
            kinds
        }
        S::RenameTables(names) => vec![on(
            all_temporary(names.iter().map(|(from, _)| from), temporary),
            RenameTable,
            RenameTemporaryTable,
        )],
        S::Exchange => vec![RenameTable],
        S::TruncateTable(_) => vec![TruncateTable],
        S::TruncateDatabase => vec![DropTable, DropView],
        S::Optimize | S::System { maintenance: true } => vec![Maintenance],
        S::System { maintenance: false } => vec![ServerControl],
        S::Grant => vec![Grant],
        S::AlterAccess => vec![AlterRole],
        S::Kill => vec![Sessions],
        S::Backup => vec![FileWrite],
        S::Restore { databases: false } => vec![Insert, CreateTable, CreateView],
        S::Restore { databases: true } => vec![Insert, CreateTable, CreateView, CreateSchema],
    };
    Need::Write(kinds)
}

/// Kinds of the switches of an action on an object.
fn object_kinds(
    statement: &ObjectStatement,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Vec<WriteKind> {
    use ChObject::*;
    use WriteKind::*;
    let by_action = |create: WriteKind, alter: WriteKind, drop: WriteKind| match statement.action {
        Action::Create => create,
        Action::Alter => alter,
        Action::Drop => drop,
    };
    let known = |names: &Vec<ObjectName>| {
        statement.action == Action::Drop && all_temporary(names, temporary)
    };
    let on_temporary = statement.temporary || known(&statement.names);
    let drop_table = on(on_temporary, DropTable, DropTemporaryTable);
    let mut kinds = vec![match statement.object {
        Database => by_action(CreateSchema, AlterSchema, DropSchema),
        Table | Dictionary => by_action(
            on(on_temporary, CreateTable, CreateTemporaryTable),
            AlterTable,
            drop_table,
        ),
        View => by_action(CreateView, CreateView, DropView),
        Function => by_action(CreateFunction, CreateFunction, DropFunction),
        Index => on(
            all_temporary(&statement.names, temporary),
            AlterTable,
            AlterTemporaryTable,
        ),
        Policy => AlterTable,
        Access => by_action(CreateRole, AlterRole, DropRole),
        NamedCollection => by_action(CreateServer, AlterServer, DropServer),
        ServerObject => ServerSettings,
    }];
    // The table replaced is dropped, with its data.
    if statement.replace && matches!(statement.object, Table | Dictionary) {
        kinds.push(drop_table);
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;
    use crate::classify::{
        OutputClause, SettingRefusal, StatementKind, changes_database, classify, ends_transaction,
        session_setting_refusal,
    };

    /// Nature of `sql`.
    fn class(sql: &str) -> StatementKind {
        classify(sql, Dialect::Clickhouse)
    }

    #[test]
    fn a_read_needs_nothing() {
        for sql in [
            "SELECT 1",
            "WITH 1 AS x SELECT x",
            "FROM t SELECT a",
            "(SELECT 1) UNION ALL (SELECT 2)",
            "SELECT a ? b : c FROM t",
            "SELECT 1 // DROP TABLE t",
            "SHOW TABLES",
            "DESC t",
            "EXPLAIN AST DROP TABLE t",
            "CHECK TABLE t",
            "USE db",
            "EXECUTE AS u SELECT 1",
        ] {
            assert_eq!(class(sql), StatementKind::Read, "{sql}");
        }
    }

    #[test]
    fn a_write_is_found_behind_another_statement() {
        use WriteKind::*;
        for (sql, kinds) in [
            (
                "WITH c AS (SELECT 1 AS a) INSERT INTO t SELECT a FROM c",
                vec![Insert],
            ),
            ("EXECUTE AS u DROP TABLE t", vec![DropTable]),
            ("SELECT 1 PARALLEL WITH DROP TABLE t", vec![DropTable]),
            (
                "CREATE TABLE a (x UInt8) ENGINE = Memory PARALLEL WITH DROP VIEW v",
                vec![CreateTable, DropView],
            ),
            (
                "INSERT INTO TABLE FUNCTION file('a.csv') SELECT 1",
                vec![FileWrite],
            ),
            ("INSERT INTO function (a) VALUES (1)", vec![Insert]),
            ("SYSTEM DROP REPLICA 'cache'", vec![ServerControl]),
            ("SYSTEM SOMETHING NEW", vec![ServerControl]),
            ("SYSTEM STOP LISTEN HTTP", vec![ServerControl]),
        ] {
            assert_eq!(
                class(sql),
                StatementKind::Write(kinds.into_iter().collect()),
                "{sql}"
            );
        }
    }

    #[test]
    fn a_setting_stays_in_the_session() {
        assert_eq!(class("SET max_threads = 1"), StatementKind::Setting);
        assert_eq!(class("SET ROLE r"), StatementKind::Setting);
        assert_eq!(
            class("SET readonly = 0"),
            StatementKind::ReadWriteTransaction
        );
        assert_eq!(
            class("SET max_threads = 1, allow_ddl = 1"),
            StatementKind::ReadWriteTransaction
        );
        assert_eq!(class("BEGIN TRANSACTION"), StatementKind::Transaction);
        assert!(ends_transaction("COMMIT", Dialect::Clickhouse));
        assert_eq!(
            session_setting_refusal("SET max_threads = 1", Dialect::Clickhouse),
            None
        );
        assert_eq!(
            session_setting_refusal("SELECT 1", Dialect::Clickhouse),
            Some(SettingRefusal::NotASetting)
        );
    }

    #[test]
    fn a_clause_that_exchanges_a_file_with_the_client_is_told() {
        for (sql, clause) in [
            ("SELECT 1 FORMAT JSON", OutputClause::Format),
            ("SHOW TABLES FORMAT JSON", OutputClause::Format),
            ("SELECT 1 INTO OUTFILE 'a.csv'", OutputClause::IntoOutfile),
            (
                "INSERT INTO t FROM INFILE 'a.csv' FORMAT CSV",
                OutputClause::FromInfile,
            ),
        ] {
            assert_eq!(class(sql), StatementKind::Output(clause), "{sql}");
        }
    }

    #[test]
    fn tells_what_changes_the_current_database() {
        for sql in [
            "USE db",
            "DROP DATABASE db",
            "DETACH DATABASE db",
            "RENAME DATABASE a TO b",
            "DROP TABLE t PARALLEL WITH DROP DATABASE db",
        ] {
            assert!(changes_database(sql, Dialect::Clickhouse), "{sql}");
        }
        for sql in ["SELECT 1", "DROP TABLE t", "TRUNCATE DATABASE db"] {
            assert!(!changes_database(sql, Dialect::Clickhouse), "{sql}");
        }
    }
}
