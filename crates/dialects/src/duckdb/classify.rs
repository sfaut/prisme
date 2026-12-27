//! Classification of the statements of DuckDB, for the write switches
//! (`classify.rs`), from the decisions 3, 13, 14 and 23 to 31 of
//! `docs/roadmaps/DUCKDB.md`:
//!
//! - `USE`, `ATTACH`, `DETACH`, `CONNECT`: "ATTACH / DETACH";
//! - `CHECKPOINT`, `VACUUM`, `ANALYZE`, the functions `checkpoint` and
//!   `force_checkpoint`: "Maintenance";
//! - `COPY ... TO`, `EXPORT DATABASE`: "Écriture de fichiers"; `COPY ... FROM`
//!   inserts;
//! - `INSTALL`, `FORCE INSTALL`, `UPDATE EXTENSIONS`, the functions of the
//!   extensions that write outside DuckDB (`duckdb/functions.rs`):
//!   "Extensions"; `LOAD` is a setting of the session;
//! - `CREATE PERSISTENT SECRET`, `DROP PERSISTENT SECRET`, and a secret kept
//!   in a storage other than the memory: "Secrets enregistrés"; a temporary
//!   secret is a setting of the session;
//! - a `SET`, `RESET` or `PRAGMA name = value` of a setting of security
//!   (`duckdb/pragmas.rs`), and `RESET ALL`: "Réglages de sécurité"; any
//!   other setting is free; `SET GLOBAL` and `RESET GLOBAL` add "Réglages
//!   du serveur", the setting being that of the whole instance;
//! - `CREATE SCHEMA`, `ALTER SCHEMA`, `DROP SCHEMA`: "Schémas";
//! - sequences and types under the switches of the tables, macros under
//!   those of the functions;
//! - `CALL`: "CALL" (`classify.rs`), and the role of the function it calls;
//! - `COPY FROM DATABASE`, `IMPORT DATABASE`: the switches of all they
//!   create, and `INSERT`;
//! - `COMMENT ON`: the switch that changes its object;
//! - a pragma: the role its list gives it; triggers are refused;
//! - `nextval`, `setval` and the functions of the external resources of 2.0:
//!   free, by decision (decisions 32 and 33), though they change a state
//!   DuckDB keeps.
//!
//! A function anywhere in a statement adds the switch of its role
//! (`duckdb/functions.rs`): `SELECT * FROM checkpoint()` is a maintenance.
//! The text of `query('...')` is classified in turn; a text computed is
//! refused, as nothing tells what it reads.

use std::ops::ControlFlow;

use sqlparser::ast::{
    ContextModifier, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName, ObjectType,
    Reset, Set, Statement, TableFactor, Value, Visit, Visitor,
};

use crate::Dialect;
use crate::classify::{Need, StatementKind, WriteKind, all_temporary, classify, on};
use crate::duckdb::functions::{FunctionRole, function_role};
use crate::duckdb::pragmas::{PragmaRole, is_security_setting, pragma_role};
use crate::duckdb::statements::{CommentObject, DuckdbStatement};
use crate::parse::Parsed;
use crate::temporary::TableName;

/// What a statement of DuckDB needs, `None` when the rules shared by the
/// dialects apply (`classify.rs`); `temporary` tells the temporary tables of
/// the connection, those of the schema `temp` included.
pub(crate) fn need(statement: &Parsed, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    match statement {
        Parsed::Duckdb(statement) => Some(statement_need(statement)),
        Parsed::Sql(statement) => sql_need(statement, temporary),
        _ => None,
    }
}

/// What a statement of `duckdb/statements.rs` needs.
fn statement_need(statement: &DuckdbStatement) -> Need {
    use WriteKind::*;
    match statement {
        DuckdbStatement::Variable => Need::Setting,
        DuckdbStatement::Reset { global, name } => scoped(*global, setting_need(name)),
        DuckdbStatement::Pivot { .. } | DuckdbStatement::Summarize { .. } => Need::Read,
        DuckdbStatement::Comment { object } => Need::Write(vec![match object {
            CommentObject::Table
            | CommentObject::Column
            | CommentObject::Sequence
            | CommentObject::Index
            | CommentObject::Type => AlterTable,
            CommentObject::View => CreateView,
            CommentObject::Macro => CreateFunction,
            CommentObject::Schema => AlterSchema,
        }]),
        DuckdbStatement::CreateTrigger => Need::Forbidden,
        DuckdbStatement::DropMacro => Need::Write(vec![DropFunction]),
        DuckdbStatement::AlterSequence => Need::Write(vec![AlterTable]),
        DuckdbStatement::Attach { .. } | DuckdbStatement::Connect => Need::Write(vec![Attach]),
        DuckdbStatement::Install => Need::Write(vec![Extensions]),
        DuckdbStatement::CopyFromDatabase | DuckdbStatement::ImportDatabase => {
            Need::Write(database_copy())
        }
        DuckdbStatement::ExportDatabase => Need::Write(vec![FileWrite]),
        DuckdbStatement::Checkpoint | DuckdbStatement::Vacuum => Need::Write(vec![Maintenance]),
        DuckdbStatement::PragmaCall { name } => pragma_need(name, false),
    }
}

/// Switches of a copy of a whole database (`COPY FROM DATABASE`,
/// `IMPORT DATABASE`): its tables, sequences and types, its views, its
/// macros, and their rows.
fn database_copy() -> Vec<WriteKind> {
    use WriteKind::*;
    vec![CreateTable, CreateView, CreateFunction, Insert]
}

/// What a change of the setting `name` needs: "Réglages de sécurité" for a
/// setting of security, nothing for another one.
fn setting_need(name: &str) -> Need {
    if is_security_setting(name) {
        Need::Write(vec![WriteKind::SecuritySettings])
    } else {
        Need::Setting
    }
}

/// What a statement of `sqlparser` needs in DuckDB, `None` for the rules
/// shared by the dialects.
fn sql_need(statement: &Statement, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    use WriteKind::*;
    let write = |kinds: Vec<WriteKind>| Some(Need::Write(kinds));
    match statement {
        Statement::Use(_)
        | Statement::AttachDuckDBDatabase { .. }
        | Statement::DetachDuckDBDatabase { .. }
        | Statement::AttachDatabase { .. } => write(vec![Attach]),
        Statement::Copy { to: true, .. } => write(vec![FileWrite]),
        Statement::Copy { to: false, .. } => write(vec![Insert]),
        Statement::Install { .. } => write(vec![Extensions]),
        Statement::Load { .. } => Some(Need::Setting),
        Statement::CreateSecret {
            temporary,
            storage_specifier,
            ..
        }
        | Statement::DropSecret {
            temporary,
            storage_specifier,
            ..
        } => {
            // A secret is temporary unless it says otherwise, or names a
            // storage other than the memory.
            let persistent = *temporary == Some(false)
                || storage_specifier
                    .as_ref()
                    .is_some_and(|storage| !storage.value.eq_ignore_ascii_case("memory"));
            if persistent {
                write(vec![PersistentSecrets])
            } else {
                Some(Need::Setting)
            }
        }
        Statement::Set(set) => set_need(set),
        Statement::Reset(reset) => Some(match &reset.reset {
            Reset::ALL => Need::Write(vec![SecuritySettings]),
            Reset::ConfigurationParameter(name) => setting_need(&last_part(name)),
            Reset::SessionAuthorization => Need::Forbidden,
        }),
        Statement::Pragma { name, is_eq, .. } => Some(pragma_need(&last_part(name), *is_eq)),
        Statement::CreateSequence {
            temporary: create_temporary,
            name,
            ..
        } => write(vec![on(
            *create_temporary || all_temporary([name], temporary),
            CreateTable,
            CreateTemporaryTable,
        )]),
        Statement::CreateType { .. } => write(vec![CreateTable]),
        Statement::CreateMacro { .. } => write(vec![CreateFunction]),
        Statement::Drop {
            object_type: ObjectType::Sequence | ObjectType::Type,
            names,
            ..
        } => write(vec![on(
            all_temporary(names, temporary),
            DropTable,
            DropTemporaryTable,
        )]),
        _ => None,
    }
}

/// What a `SET` needs in DuckDB, `None` for a control of the transaction.
fn set_need(set: &Set) -> Option<Need> {
    let global = |scope: &Option<ContextModifier>| *scope == Some(ContextModifier::Global);
    let (names, global) = match set {
        Set::SingleAssignment {
            scope, variable, ..
        } => (vec![last_part(variable)], global(scope)),
        Set::MultipleAssignments { assignments } => (
            assignments
                .iter()
                .map(|assignment| last_part(&assignment.name))
                .collect(),
            assignments
                .iter()
                .any(|assignment| global(&assignment.scope)),
        ),
        Set::SetTimeZone { .. } => (vec!["timezone".to_string()], false),
        _ => return None,
    };
    let need = if names.iter().any(|name| is_security_setting(name)) {
        Need::Write(vec![WriteKind::SecuritySettings])
    } else {
        Need::Setting
    };
    Some(scoped(global, need))
}

/// The need of a setting, with "Réglages du serveur" when it is `GLOBAL`:
/// the setting of the whole instance, for every session of the connection.
fn scoped(global: bool, need: Need) -> Need {
    match (global, need) {
        (false, need) => need,
        (true, Need::Write(mut kinds)) => {
            kinds.push(WriteKind::ServerSettings);
            Need::Write(kinds)
        }
        (true, _) => Need::Write(vec![WriteKind::ServerSettings]),
    }
}

/// What a `PRAGMA` needs: `PRAGMA name = value` sets the setting `name`;
/// `PRAGMA name` and `PRAGMA name(arguments)` call a pragma function, by its
/// role (`duckdb/pragmas.rs`).
fn pragma_need(name: &str, is_eq: bool) -> Need {
    use WriteKind::*;
    if is_eq {
        return setting_need(name);
    }
    match pragma_role(name) {
        Some(PragmaRole::Read) => Need::Read,
        Some(PragmaRole::Setting) => Need::Setting,
        Some(PragmaRole::Maintenance) => Need::Write(vec![Maintenance]),
        Some(PragmaRole::CopyDatabase | PragmaRole::ImportDatabase) => Need::Write(database_copy()),
        Some(PragmaRole::Extensions) => Need::Write(vec![Extensions]),
        None => Need::Forbidden,
    }
}

/// Last part of a name, in lowercase: the setting of `SET main.threads` or
/// `SET SESSION threads`.
fn last_part(name: &ObjectName) -> String {
    name.0
        .last()
        .and_then(|part| part.as_ident())
        .map(|ident| ident.value.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Kinds of the functions that a statement calls, at any depth, by their
/// role (`duckdb/functions.rs`); `None` if one of them is refused.
pub(crate) fn function_kinds(statement: &Parsed) -> Option<Vec<WriteKind>> {
    let mut functions = Functions { kinds: Vec::new() };
    let refused = match statement {
        Parsed::Sql(statement) => {
            if let Statement::Call(function) = statement
                && functions.called(&function.name, None).is_break()
            {
                return None;
            }
            statement.visit(&mut functions)
        }
        Parsed::Duckdb(DuckdbStatement::Pivot {
            source: Some(query),
            ..
        })
        | Parsed::Duckdb(DuckdbStatement::Summarize { query: Some(query) }) => {
            query.visit(&mut functions)
        }
        _ => ControlFlow::Continue(()),
    };
    refused.is_continue().then_some(functions.kinds)
}

/// Visitor of the functions of a statement: the kinds of their roles.
struct Functions {
    /// Kinds of the functions met so far.
    kinds: Vec<WriteKind>,
}

impl Functions {
    /// Adds the kind of the function `name`, whose first argument is
    /// `first`; breaks if it is refused.
    fn called(&mut self, name: &ObjectName, first: Option<&FunctionArg>) -> ControlFlow<()> {
        let kind = match function_role(&last_part(name)) {
            None => return ControlFlow::Continue(()),
            Some(FunctionRole::Maintenance) => WriteKind::Maintenance,
            Some(FunctionRole::SecuritySettings) => WriteKind::SecuritySettings,
            Some(FunctionRole::Extensions) => WriteKind::Extensions,
            Some(FunctionRole::Query) => return self.query(first),
            // By decision, without a switch (`docs/roadmaps/DUCKDB.md`,
            // decisions 32 and 33): a switch here would put them under it.
            Some(FunctionRole::Free) => return ControlFlow::Continue(()),
            Some(FunctionRole::Forbidden) => return ControlFlow::Break(()),
        };
        self.kinds.push(kind);
        ControlFlow::Continue(())
    }

    /// Adds the kinds of the query that `query(...)` runs, written as a
    /// literal in its first argument; breaks for a text computed, or for a
    /// query refused.
    fn query(&mut self, first: Option<&FunctionArg>) -> ControlFlow<()> {
        let text = match first {
            Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(value)))) => {
                match &value.value {
                    Value::SingleQuotedString(text) => text,
                    _ => return ControlFlow::Break(()),
                }
            }
            _ => return ControlFlow::Break(()),
        };
        match classify(text, Dialect::Duckdb) {
            StatementKind::Read => ControlFlow::Continue(()),
            StatementKind::Write(kinds) => {
                self.kinds.extend(kinds);
                ControlFlow::Continue(())
            }
            _ => ControlFlow::Break(()),
        }
    }
}

impl Visitor for Functions {
    type Break = ();

    fn pre_visit_table_factor(&mut self, table_factor: &TableFactor) -> ControlFlow<()> {
        match table_factor {
            TableFactor::Table {
                name,
                args: Some(args),
                ..
            } => self.called(name, args.args.first()),
            _ => ControlFlow::Continue(()),
        }
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Function(function) => {
                let first = match &function.args {
                    FunctionArguments::List(list) => list.args.first(),
                    _ => None,
                };
                self.called(&function.name, first)
            }
            _ => ControlFlow::Continue(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Dialect;
    use crate::classify::{SettingRefusal, StatementKind, WriteKind, classify, classify_with};
    use crate::classify::{changes_database, ends_transaction, session_setting_refusal};

    /// Classification of the DuckDB text `sql`.
    fn kind(sql: &str) -> StatementKind {
        classify(sql, Dialect::Duckdb)
    }

    /// A write of these kinds.
    fn write<const N: usize>(kinds: [WriteKind; N]) -> StatementKind {
        StatementKind::Write(kinds.into())
    }

    #[test]
    fn reads() {
        for sql in [
            "FROM t",
            "SELECT * FROM read_csv('a.csv')",
            "SELECT * FROM t AS x ASOF JOIN u AS y ON x.a >= y.a",
            "PIVOT t ON a USING sum(b)",
            "SUMMARIZE t",
            "SUMMARIZE SELECT * FROM range(3)",
            "DESCRIBE t",
            "SHOW TABLES",
            "SHOW ALL TABLES",
            "PRAGMA table_info('t')",
            "PRAGMA version",
            "EXPLAIN SELECT 1",
            "SELECT * FROM query('SELECT 1')",
            "SELECT * FROM duckdb_settings()",
            // Free by decision (`docs/roadmaps/DUCKDB.md`, decisions 32 and
            // 33).
            "SELECT nextval('q'), setval('q', 1)",
            "SELECT * FROM register_external_resource('t', 'r', MAP {})",
            "SELECT * FROM duckdb_external_resources()",
        ] {
            assert_eq!(kind(sql), StatementKind::Read, "{sql}");
        }
    }

    #[test]
    fn allows_the_settings_of_the_session() {
        for sql in [
            "SET threads = 4",
            "SET SESSION TimeZone = 'UTC'",
            "SET VARIABLE x = 1",
            "RESET threads",
            "RESET SESSION threads",
            "PRAGMA threads = 2",
            "PRAGMA enable_progress_bar",
            "LOAD spatial",
            "CREATE SECRET s (TYPE s3, KEY_ID 'k', SECRET 'v')",
            "CREATE TEMPORARY SECRET s (TYPE s3)",
            "DROP SECRET s",
        ] {
            assert_eq!(kind(sql), StatementKind::Setting, "{sql}");
        }
    }

    #[test]
    fn asks_the_switches_of_duckdb() {
        use WriteKind::*;
        for (sql, expected) in [
            ("USE other", write([Attach])),
            ("ATTACH 'a.duckdb' AS a (READ_ONLY)", write([Attach])),
            (
                "ATTACH 'ducklake:x.ducklake' AS l (DATA_PATH 'd')",
                write([Attach]),
            ),
            ("DETACH a", write([Attach])),
            ("CONNECT 'quack:host' AS r", write([Attach])),
            ("CHECKPOINT", write([Maintenance])),
            ("FORCE CHECKPOINT shop", write([Maintenance])),
            ("VACUUM ANALYZE t", write([Maintenance])),
            ("ANALYZE t", write([Maintenance])),
            ("PRAGMA force_checkpoint", write([Maintenance])),
            ("SELECT * FROM checkpoint()", write([Maintenance])),
            ("COPY t TO 'a.parquet' (FORMAT parquet)", write([FileWrite])),
            ("COPY (SELECT 1) TO 'a.csv'", write([FileWrite])),
            ("EXPORT DATABASE 'dir'", write([FileWrite])),
            ("COPY t FROM 'a.csv'", write([Insert])),
            ("INSTALL spatial", write([Extensions])),
            ("FORCE INSTALL httpfs FROM core", write([Extensions])),
            ("UPDATE EXTENSIONS", write([Extensions])),
            (
                "SELECT * FROM postgres_execute('pg', 'DROP TABLE t')",
                write([Extensions]),
            ),
            (
                "CALL postgres_execute('pg', 'DROP TABLE t')",
                write([Call, Extensions]),
            ),
            (
                "PRAGMA create_fts_index('t', 'id', 'body')",
                write([Extensions]),
            ),
            (
                "CREATE PERSISTENT SECRET s (TYPE s3)",
                write([PersistentSecrets]),
            ),
            (
                "CREATE SECRET s IN local_file (TYPE s3)",
                write([PersistentSecrets]),
            ),
            ("DROP PERSISTENT SECRET s", write([PersistentSecrets])),
            (
                "SET enable_external_access = true",
                write([SecuritySettings]),
            ),
            ("SET allowed_directories = ['/']", write([SecuritySettings])),
            (
                "RESET autoinstall_known_extensions",
                write([SecuritySettings]),
            ),
            ("RESET ALL", write([SecuritySettings])),
            (
                "PRAGMA secret_directory = '/tmp'",
                write([SecuritySettings]),
            ),
            ("CALL enable_logging()", write([Call, SecuritySettings])),
            ("CREATE SCHEMA s", write([CreateSchema])),
            ("ALTER SCHEMA s RENAME TO r", write([AlterSchema])),
            ("DROP SCHEMA s CASCADE", write([DropSchema])),
            ("CREATE SEQUENCE q", write([CreateTable])),
            ("CREATE TEMP SEQUENCE q", write([CreateTemporaryTable])),
            ("CREATE TYPE mood AS ENUM ('a', 'b')", write([CreateTable])),
            ("DROP SEQUENCE q", write([DropTable])),
            ("DROP TYPE mood", write([DropTable])),
            ("ALTER SEQUENCE q RESTART WITH 1", write([AlterTable])),
            ("CREATE MACRO m(x) AS x + 1", write([CreateFunction])),
            (
                "CREATE TEMP MACRO m(x) AS TABLE SELECT x",
                write([CreateFunction]),
            ),
            ("DROP MACRO m", write([DropFunction])),
            ("DROP MACRO TABLE m", write([DropFunction])),
            ("CALL duckdb_settings()", write([Call])),
            (
                "COPY FROM DATABASE a TO b",
                write([CreateTable, CreateView, CreateFunction, Insert]),
            ),
            (
                "IMPORT DATABASE 'dir'",
                write([CreateTable, CreateView, CreateFunction, Insert]),
            ),
            (
                "PRAGMA copy_database('a', 'b')",
                write([CreateTable, CreateView, CreateFunction, Insert]),
            ),
            ("COMMENT ON TABLE t IS 'x'", write([AlterTable])),
            ("COMMENT ON COLUMN t.a IS 'x'", write([AlterTable])),
            ("COMMENT ON VIEW v IS 'x'", write([CreateView])),
            ("COMMENT ON MACRO m IS 'x'", write([CreateFunction])),
            ("COMMENT ON SEQUENCE q IS 'x'", write([AlterTable])),
            ("COMMENT ON SCHEMA s IS 'x'", write([AlterSchema])),
            (
                "CREATE OR REPLACE TABLE t (a INTEGER)",
                write([CreateTable, DropTable]),
            ),
            (
                "WITH x AS (DELETE FROM t RETURNING *) SELECT * FROM x",
                write([Delete]),
            ),
            (
                "MERGE INTO t USING s ON t.a = s.a WHEN MATCHED THEN DELETE",
                write([Delete]),
            ),
            ("INSERT INTO t BY NAME SELECT 1 AS a", write([Insert])),
            (
                "SELECT * FROM query('SELECT * FROM checkpoint()')",
                write([Maintenance]),
            ),
        ] {
            assert_eq!(kind(sql), expected, "{sql}");
        }
    }

    #[test]
    fn refuses_what_no_switch_allows() {
        for sql in [
            "CREATE TRIGGER g AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (NEW.a)",
            "PRAGMA no_such_pragma",
            "PRAGMA json_execute_serialized_sql('x')",
            "SELECT * FROM json_execute_serialized_sql('x')",
            "SELECT * FROM arrow_scan(1, 2, 3)",
            "SELECT * FROM query('SELECT ' || '1')",
            "CREATE DATABASE d",
            "DROP DATABASE d",
        ] {
            assert_eq!(kind(sql), StatementKind::Forbidden, "{sql}");
        }
    }

    #[test]
    fn asks_the_settings_of_the_server_for_a_global_setting() {
        use WriteKind::*;
        // The setting of the whole instance, for every session.
        for (sql, kinds) in [
            ("SET GLOBAL threads = 4", &[ServerSettings][..]),
            ("RESET GLOBAL threads", &[ServerSettings]),
            (
                "SET GLOBAL enable_external_access = true",
                &[SecuritySettings, ServerSettings],
            ),
        ] {
            assert_eq!(
                kind(sql),
                StatementKind::Write(kinds.iter().copied().collect()),
                "{sql}"
            );
        }
    }

    #[test]
    fn knows_the_temporary_tables() {
        let temporary = |sql| classify_with(sql, Dialect::Duckdb, &|table| table.name == "x");
        assert_eq!(
            temporary("DROP TABLE x"),
            write([WriteKind::DropTemporaryTable])
        );
        assert_eq!(
            temporary("CREATE TABLE temp.y (a INTEGER)"),
            write([WriteKind::CreateTemporaryTable])
        );
    }

    #[test]
    fn tells_the_end_of_a_transaction_and_a_change_of_database() {
        for sql in ["COMMIT", "END", "ROLLBACK", "ABORT"] {
            assert!(ends_transaction(sql, Dialect::Duckdb), "{sql}");
        }
        for sql in [
            "USE a.main",
            "DETACH a",
            "CONNECT 'quack:host' AS r",
            "DROP SCHEMA s",
        ] {
            assert!(changes_database(sql, Dialect::Duckdb), "{sql}");
        }
        assert!(!changes_database("ATTACH 'a.duckdb' AS a", Dialect::Duckdb));
    }

    #[test]
    fn checks_the_queries_run_when_a_connection_opens() {
        let refusal = |sql| session_setting_refusal(sql, Dialect::Duckdb);
        for sql in [
            "SET threads = 4",
            "SET VARIABLE x = 1",
            "LOAD spatial",
            "PRAGMA threads = 2",
        ] {
            assert_eq!(refusal(sql), None, "{sql}");
        }
        assert_eq!(
            refusal("SET GLOBAL threads = 4"),
            Some(SettingRefusal::Global)
        );
        assert_eq!(
            refusal("RESET GLOBAL threads"),
            Some(SettingRefusal::Global)
        );
        for sql in [
            "SET enable_external_access = true",
            "INSTALL spatial",
            "SELECT 1",
        ] {
            assert_eq!(refusal(sql), Some(SettingRefusal::NotASetting), "{sql}");
        }
    }
}
