//! Classification of the statements of PostgreSQL, for the write switches
//! (`classify.rs`), from the decisions 22 and 23 of
//! `docs/roadmaps/POSTGRESQL.md`:
//!
//! - `TRUNCATE`: "TRUNCATE TABLE", beside "DELETE", as for every engine;
//! - `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX`,
//!   `REPACK`, `CHECKPOINT`: "Maintenance";
//! - `DO`: "CALL", as a procedure whose code Prisme does not read;
//! - extensions, procedural languages, access methods, `LOAD`:
//!   "Extensions";
//! - `COPY ... FROM 'file'`: "INSERT"; `COPY ... TO 'file'`: "Écriture de
//!   fichiers"; a `COPY` through `STDIN`, `STDOUT` or a program is refused:
//!   the first two wait for the client to send or read the rows, the last
//!   runs a command on the server;
//! - `CREATE`, `ALTER`, `DROP SCHEMA`: the switches of the schemas, and
//!   `CREATE DATABASE`, `DROP DATABASE` as for MySQL; a `CREATE SCHEMA` adds
//!   the switches of the objects it creates;
//! - foreign tables and sequences as tables, `IMPORT FOREIGN SCHEMA` creates
//!   tables; types, domains, collations, conversions and the objects of the
//!   text search under the switches of the tables (as for DuckDB); indexes,
//!   extended statistics, policies, columns and constraints under
//!   "ALTER TABLE"; aggregates, operators, casts and transforms under those
//!   of the functions, a routine under those of the functions and the
//!   procedures; `SELECT ... INTO t` and `CREATE TABLE ... AS` create their
//!   table, with the writes of their query;
//! - `COMMENT ON`, `SECURITY LABEL`: the switch that changes its object;
//! - `LISTEN`, `UNLISTEN`, `NOTIFY`, `LOCK`, `DISCARD`, `DECLARE`, `CLOSE`,
//!   `DEALLOCATE`: settings of the session; `FETCH`, `MOVE`, `EXECUTE`:
//!   reads; a `PREPARE` needs the switches of the statement it prepares,
//!   which its `EXECUTE` runs later;
//! - triggers, event triggers and rules under the switches of the
//!   triggers; roles, users and groups under those of the roles, `GRANT`,
//!   `REVOKE`, `ALTER DEFAULT PRIVILEGES`, `REASSIGN OWNED` and the owner of
//!   a large object under "GRANT", `DROP OWNED` under "GRANT" and the
//!   `DROP` of every object; foreign data wrappers, servers and user
//!   mappings under the switches of the servers; publications and
//!   subscriptions under those of the replication; tablespaces under
//!   theirs; `ALTER SYSTEM` under "ALTER SYSTEM";
//! - `SET ROLE`, `SET` / `RESET SESSION AUTHORIZATION`: settings of the
//!   session, which change its privileges, not its data;
//! - `PREPARE TRANSACTION`, `COMMIT` / `ROLLBACK PREPARED`: refused as the
//!   XA transactions of MySQL, a prepared transaction outliving its session
//!   with its locks.
//!
//! A read-only session runs `SET SESSION CHARACTERISTICS AS TRANSACTION
//! READ ONLY`: what sets the variable `default_transaction_read_only` back
//! lifts it, and is refused there as a `READ WRITE` transaction: its `SET`,
//! its `RESET`, `RESET ALL`, `DISCARD ALL` (which resets all), and the
//! function `set_config` on it. `set_config` on a name computed is refused,
//! as nothing tells what it sets.

use std::ops::ControlFlow;

use sqlparser::ast::{
    CopyTarget, DiscardObject, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName,
    ObjectType, Reset, SetExpr, Statement, Value, Visit, Visitor,
};

use crate::Dialect;
use crate::classify::{
    Need, WriteKind, all_temporary, assigned_variables, nested_write_kinds, on, shared_need,
};
use crate::parse::Parsed;
use crate::postgresql::statements::{Action, ObjectStatement, PgObject, PostgresqlStatement};
use crate::temporary::{TableName, table_name};

/// Variables whose change can lift the read-only mode of the session.
const READ_ONLY_VARIABLES: [&str; 2] = ["default_transaction_read_only", "transaction_read_only"];

/// What a statement of PostgreSQL needs, `None` when the rules shared by the
/// dialects apply (`classify.rs`); `temporary` tells the temporary tables of
/// the connection, those of the schema `pg_temp` included.
pub(crate) fn need(statement: &Parsed, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    match statement {
        Parsed::Postgresql(statement) => Some(statement_need(statement, temporary)),
        Parsed::Sql(statement) => {
            let need = sql_need(statement, temporary)?;
            Some(with_set_config(statement, need))
        }
        _ => None,
    }
}

/// What a statement of `postgresql/statements.rs` needs.
fn statement_need(statement: &PostgresqlStatement, temporary: &dyn Fn(&TableName) -> bool) -> Need {
    use WriteKind::*;
    match statement {
        PostgresqlStatement::Do => Need::Write(vec![Call]),
        PostgresqlStatement::Move | PostgresqlStatement::Fetch | PostgresqlStatement::Wait => {
            Need::Read
        }
        PostgresqlStatement::Maintenance => Need::Write(vec![Maintenance]),
        PostgresqlStatement::Object(object) => object_need(object, temporary),
        PostgresqlStatement::CreateSchema { elements } => {
            let mut kinds = vec![CreateSchema];
            for element in elements {
                match statement_need(element, temporary) {
                    Need::Write(element) => kinds.extend(element),
                    _ => return Need::Forbidden,
                }
            }
            Need::Write(kinds)
        }
        PostgresqlStatement::ImportForeignSchema => Need::Write(vec![CreateTable]),
        PostgresqlStatement::SetConstraints | PostgresqlStatement::Setting => Need::Setting,
        PostgresqlStatement::Privileges | PostgresqlStatement::ReassignOwned => {
            Need::Write(vec![Grant])
        }
        // The objects of the roles, of every kind, dropped.
        PostgresqlStatement::DropOwned => Need::Write(vec![
            Grant,
            DropTable,
            DropView,
            DropFunction,
            DropProcedure,
            DropTrigger,
            DropSchema,
        ]),
        // A prepared transaction outlives its session, with its locks, as an
        // XA transaction of MySQL.
        PostgresqlStatement::PrepareTransaction | PostgresqlStatement::FinishPrepared => Need::Xa,
    }
}

/// What a statement on an object needs: the switch of its action on its
/// kind, those of the writes in the query of a `CREATE TABLE ... AS`.
fn object_need(statement: &ObjectStatement, temporary: &dyn Fn(&TableName) -> bool) -> Need {
    let on_temporary = statement.temporary
        || statement.names.iter().any(in_temporary_schema)
        || all_temporary(&statement.names, temporary);
    let mut kinds = kinds_of(statement.action, statement.object, on_temporary);
    if let Some(query) = &statement.query {
        let query = Parsed::Sql(Statement::Query(query.clone()));
        match nested_write_kinds(&query, Dialect::Postgresql, temporary) {
            Some(nested) => kinds.extend(nested),
            None => return Need::Forbidden,
        }
    }
    Need::Write(kinds)
}

/// Kinds of the switches of an action on a kind of object; `temporary` when
/// the object is temporary.
fn kinds_of(action: Action, object: PgObject, temporary: bool) -> Vec<WriteKind> {
    use PgObject::*;
    use WriteKind::*;
    // A comment or a label changes its object as an `ALTER` does.
    let comment = action == Action::Comment;
    let action = if comment { Action::Alter } else { action };
    let by_action = |create: WriteKind, alter: WriteKind, drop: WriteKind| match action {
        Action::Create => vec![create],
        Action::Alter | Action::Comment => vec![alter],
        Action::Drop => vec![drop],
    };
    match object {
        Table | ForeignTable | Sequence => by_action(
            on(temporary, CreateTable, CreateTemporaryTable),
            on(temporary, AlterTable, AlterTemporaryTable),
            on(temporary, DropTable, DropTemporaryTable),
        ),
        // A column, a constraint, an index, extended statistics, a policy:
        // parts of their table.
        Column | Constraint | Index | Statistics | Policy => {
            vec![on(temporary, AlterTable, AlterTemporaryTable)]
        }
        View | MaterializedView => by_action(CreateView, CreateView, DropView),
        // Types, and what types and text are read with: as tables.
        Type | Domain | Collation | Conversion | TextSearch => {
            by_action(CreateTable, AlterTable, DropTable)
        }
        // What runs as functions: as functions.
        Function | Aggregate | Operator | Cast | Transform => {
            by_action(CreateFunction, CreateFunction, DropFunction)
        }
        Procedure => by_action(CreateProcedure, CreateProcedure, DropProcedure),
        Routine => match action {
            Action::Drop => vec![DropFunction, DropProcedure],
            _ => vec![CreateFunction, CreateProcedure],
        },
        Schema | Database => by_action(CreateSchema, AlterSchema, DropSchema),
        Extension | Language | AccessMethod => vec![Extensions],
        // What runs on the writes of a table, or of the database.
        Trigger | EventTrigger | Rule => by_action(CreateTrigger, AlterTrigger, DropTrigger),
        Role | User | Group => by_action(CreateRole, AlterRole, DropRole),
        DefaultPrivileges => vec![Grant],
        // Its only change is its owner; a comment on it is data.
        LargeObject if comment => vec![Update],
        LargeObject => vec![Grant],
        ForeignDataWrapper | Server | UserMapping => {
            by_action(CreateServer, AlterServer, DropServer)
        }
        Publication | Subscription => {
            by_action(CreateReplication, AlterReplication, DropReplication)
        }
        Tablespace => by_action(CreateTablespace, AlterTablespace, DropTablespace),
        System => vec![ServerSettings],
    }
}

/// Is the object in the temporary schema `pg_temp`?
fn in_temporary_schema(name: &ObjectName) -> bool {
    table_name(name)
        .and_then(|table| table.schema)
        .is_some_and(|schema| schema.eq_ignore_ascii_case("pg_temp"))
}

/// What a statement of `sqlparser` needs in PostgreSQL, `None` for the rules
/// shared by the dialects.
fn sql_need(statement: &Statement, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    use WriteKind::*;
    let write = |kinds: Vec<WriteKind>| Some(Need::Write(kinds));
    match statement {
        Statement::RefreshMaterializedView(_) => write(vec![Maintenance]),
        Statement::Load { .. } => write(vec![Extensions]),
        Statement::Copy { to, target, .. } => match (to, target) {
            (true, CopyTarget::File { .. }) => write(vec![FileWrite]),
            (false, CopyTarget::File { .. }) => write(vec![Insert]),
            _ => Some(Need::Forbidden),
        },
        Statement::Drop {
            object_type: ObjectType::Database,
            ..
        } => write(vec![DropSchema]),
        Statement::Query(query) if let Some(need) = select_into(&query.body, temporary) => {
            Some(need)
        }
        Statement::Prepare { statement, .. } => Some(prepared_need(statement, temporary)),
        Statement::Execute { .. } => Some(Need::Read),
        Statement::LISTEN { .. }
        | Statement::UNLISTEN { .. }
        | Statement::NOTIFY { .. }
        | Statement::Lock(_)
        | Statement::Declare { .. }
        | Statement::Close { .. }
        | Statement::Deallocate { .. } => Some(Need::Setting),
        Statement::Discard { object_type } => Some(match object_type {
            DiscardObject::ALL => Need::Transaction { read_write: true },
            _ => Need::Setting,
        }),
        Statement::Reset(reset) => Some(match &reset.reset {
            Reset::ALL => Need::Transaction { read_write: true },
            Reset::ConfigurationParameter(name) if lifts_read_only(name) => {
                Need::Transaction { read_write: true }
            }
            Reset::ConfigurationParameter(_) => Need::Setting,
            // Who the session acts as: its privileges, not its data.
            Reset::SessionAuthorization => Need::Setting,
        }),
        Statement::Set(set)
            if assigned_variables(set)
                .iter()
                .any(|name| READ_ONLY_VARIABLES.contains(&name.as_str())) =>
        {
            Some(Need::Transaction { read_write: true })
        }
        _ => Some(shared_need(
            &Parsed::Sql(statement.clone()),
            Dialect::Postgresql,
            temporary,
        )),
    }
}

/// Is the variable one that can lift the read-only mode of the session?
fn lifts_read_only(name: &ObjectName) -> bool {
    let name = name.to_string().to_ascii_lowercase();
    READ_ONLY_VARIABLES.contains(&name.as_str())
}

/// What a query needs when it is a `SELECT ... INTO t`, which creates the
/// table `t`; `None` for any other query.
fn select_into(body: &SetExpr, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    let SetExpr::Select(select) = body else {
        return None;
    };
    let into = select.into.as_ref()?;
    let names: Vec<ObjectName> = into
        .targets
        .iter()
        .filter_map(|target| match target {
            Expr::Identifier(name) => Some(ObjectName::from(vec![name.clone()])),
            Expr::CompoundIdentifier(names) => Some(ObjectName::from(names.clone())),
            _ => None,
        })
        .collect();
    let temporary =
        into.temporary || names.iter().any(in_temporary_schema) || all_temporary(&names, temporary);
    Some(Need::Write(vec![on(
        temporary,
        WriteKind::CreateTable,
        WriteKind::CreateTemporaryTable,
    )]))
}

/// What a `PREPARE` needs: the switches of the statement it prepares, which
/// its `EXECUTE` runs; a setting of the session for a read.
fn prepared_need(statement: &Statement, temporary: &dyn Fn(&TableName) -> bool) -> Need {
    match need(&Parsed::Sql(statement.clone()), temporary) {
        Some(Need::Read) | None => Need::Setting,
        Some(need) => need,
    }
}

/// The need of a statement, with what its calls of `set_config` add: one on
/// a variable of the read-only mode makes a read-write transaction of a
/// read or a setting, one on another variable a setting, one on a name
/// computed is refused.
fn with_set_config(statement: &Statement, need: Need) -> Need {
    let mut calls = SetConfigCalls::default();
    let _ = statement.visit(&mut calls);
    if calls.computed {
        return Need::Forbidden;
    }
    match need {
        Need::Read | Need::Setting if calls.read_only => Need::Transaction { read_write: true },
        Need::Read if calls.other => Need::Setting,
        need => need,
    }
}

/// Calls of `set_config` found in a statement.
#[derive(Default)]
struct SetConfigCalls {
    /// One sets a variable of the read-only mode.
    read_only: bool,
    /// One sets another variable.
    other: bool,
    /// One sets a variable whose name is computed.
    computed: bool,
}

impl Visitor for SetConfigCalls {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        let Expr::Function(function) = expr else {
            return ControlFlow::Continue(());
        };
        let name = function.name.0.last().map(ToString::to_string);
        if !name.is_some_and(|name| name.eq_ignore_ascii_case("set_config")) {
            return ControlFlow::Continue(());
        }
        let FunctionArguments::List(arguments) = &function.args else {
            self.computed = true;
            return ControlFlow::Continue(());
        };
        let variable = arguments.args.first().and_then(|argument| match argument {
            FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(value))) => match &value.value {
                Value::SingleQuotedString(name) => Some(name.to_ascii_lowercase()),
                _ => None,
            },
            _ => None,
        });
        match variable {
            Some(name) if READ_ONLY_VARIABLES.contains(&name.as_str()) => self.read_only = true,
            Some(_) => self.other = true,
            None => self.computed = true,
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::Dialect;
    use crate::classify::{StatementKind, WriteKind, classify};

    /// Class of the PostgreSQL statement `sql`.
    fn class(sql: &str) -> StatementKind {
        classify(sql, Dialect::Postgresql)
    }

    /// The class of a write of these kinds.
    fn write(kinds: &[WriteKind]) -> StatementKind {
        StatementKind::Write(kinds.iter().copied().collect::<BTreeSet<_>>())
    }

    #[test]
    fn puts_the_writes_under_their_switches() {
        use WriteKind::*;
        for (sql, kinds) in [
            ("TRUNCATE t RESTART IDENTITY CASCADE", &[TruncateTable][..]),
            ("REFRESH MATERIALIZED VIEW CONCURRENTLY mv", &[Maintenance]),
            ("VACUUM (VERBOSE, ANALYZE) t", &[Maintenance]),
            ("ANALYZE t", &[Maintenance]),
            ("CLUSTER t USING i", &[Maintenance]),
            ("REINDEX TABLE CONCURRENTLY t", &[Maintenance]),
            ("CHECKPOINT", &[Maintenance]),
            ("DO $$BEGIN PERFORM 1; END$$", &[Call]),
            ("CALL p()", &[Call]),
            ("CREATE EXTENSION IF NOT EXISTS pgcrypto", &[Extensions]),
            ("DROP EXTENSION pgcrypto", &[Extensions]),
            ("LOAD 'auto_explain'", &[Extensions]),
            ("COPY t FROM '/tmp/t.csv'", &[Insert]),
            ("COPY t TO '/tmp/t.csv'", &[FileWrite]),
            ("COPY (SELECT 1) TO '/tmp/one.csv'", &[FileWrite]),
            ("CREATE SCHEMA s", &[CreateSchema]),
            (
                "CREATE SCHEMA s CREATE TABLE t (a int) CREATE VIEW v AS SELECT 1",
                &[CreateSchema, CreateTable, CreateView],
            ),
            ("ALTER SCHEMA s RENAME TO r", &[AlterSchema]),
            ("DROP SCHEMA s CASCADE", &[DropSchema]),
            ("CREATE DATABASE d", &[CreateSchema]),
            ("DROP DATABASE d", &[DropSchema]),
            (
                "MERGE INTO t USING u ON t.id = u.id WHEN MATCHED THEN UPDATE SET a = 1 \
                 WHEN NOT MATCHED THEN INSERT VALUES (1)",
                &[Insert, Update],
            ),
            ("INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING", &[Insert]),
            (
                "INSERT INTO t VALUES (1) ON CONFLICT (a) DO UPDATE SET a = 2",
                &[Insert, Update],
            ),
            (
                "WITH d AS (DELETE FROM t RETURNING *) SELECT * FROM d",
                &[Delete],
            ),
            ("SELECT * INTO n FROM t", &[CreateTable]),
            // The query of a CREATE TABLE ... AS writes too (measured).
            (
                "CREATE TABLE y AS WITH d AS (DELETE FROM x RETURNING *) SELECT * FROM d",
                &[CreateTable, Delete],
            ),
            ("CREATE TEMP TABLE y AS TABLE x", &[CreateTemporaryTable]),
            (
                "CREATE PROCEDURE p() LANGUAGE sql BEGIN ATOMIC DELETE FROM t; END",
                &[CreateProcedure],
            ),
            ("ALTER SEQUENCE s RESTART", &[AlterTable]),
            ("ALTER DATABASE d SET work_mem = '8MB'", &[AlterSchema]),
            ("ALTER EXTENSION x UPDATE", &[Extensions]),
            ("COMMENT ON FUNCTION f(int) IS 'x'", &[CreateFunction]),
            ("COMMENT ON PROCEDURE p() IS 'x'", &[CreateProcedure]),
            ("CREATE FOREIGN TABLE ft (a int) SERVER sv", &[CreateTable]),
            ("CREATE COLLATION c (locale = 'C')", &[CreateTable]),
            (
                "IMPORT FOREIGN SCHEMA s FROM SERVER sv INTO public",
                &[CreateTable],
            ),
            ("SELECT * INTO TEMP n FROM t", &[CreateTemporaryTable]),
            ("CREATE TEMP TABLE x (a int)", &[CreateTemporaryTable]),
            ("CREATE TABLE pg_temp.x (a int)", &[CreateTemporaryTable]),
            ("CREATE SEQUENCE s", &[CreateTable]),
            ("CREATE TEMP SEQUENCE s", &[CreateTemporaryTable]),
            ("DROP SEQUENCE s", &[DropTable]),
            ("CREATE TYPE mood AS ENUM ('a')", &[CreateTable]),
            ("ALTER TYPE mood ADD VALUE 'b'", &[AlterTable]),
            ("DROP TYPE mood", &[DropTable]),
            ("CREATE DOMAIN d AS int NOT NULL", &[CreateTable]),
            ("DROP DOMAIN d", &[DropTable]),
            ("CREATE MATERIALIZED VIEW mv AS SELECT 1", &[CreateView]),
            ("DROP MATERIALIZED VIEW mv", &[DropView]),
            ("CREATE INDEX CONCURRENTLY i ON t (a)", &[AlterTable]),
            ("ALTER INDEX i RENAME TO j", &[AlterTable]),
            ("DROP INDEX CONCURRENTLY i", &[AlterTable]),
            ("ALTER TABLE t SET SCHEMA s", &[AlterTable]),
            ("CREATE STATISTICS st ON a, b FROM t", &[AlterTable]),
            (
                "CREATE FUNCTION f() RETURNS int LANGUAGE sql AS 'SELECT 1'",
                &[CreateFunction],
            ),
            ("ALTER FUNCTION f() RENAME TO g", &[CreateFunction]),
            (
                "CREATE AGGREGATE a (int) (sfunc = int4pl, stype = int)",
                &[CreateFunction],
            ),
            (
                "CREATE OPERATOR === (LEFTARG = int, RIGHTARG = int, FUNCTION = int4eq)",
                &[CreateFunction],
            ),
            ("CREATE POLICY p ON t USING (true)", &[AlterTable]),
            ("COMMENT ON TABLE t IS 'x'", &[AlterTable]),
            ("COMMENT ON COLUMN t.a IS 'x'", &[AlterTable]),
            ("COMMENT ON SCHEMA s IS 'x'", &[AlterSchema]),
            ("PREPARE p AS DELETE FROM t", &[Delete]),
            ("EXPLAIN ANALYZE DELETE FROM t", &[Delete]),
        ] {
            assert_eq!(class(sql), write(kinds), "{sql}");
        }
    }

    #[test]
    fn leaves_the_statements_of_the_session_free() {
        for sql in [
            "LISTEN c",
            "UNLISTEN *",
            "NOTIFY c, 'x'",
            "LOCK TABLE t IN ACCESS SHARE MODE",
            "DISCARD PLANS",
            "DISCARD TEMP",
            "PREPARE q (int) AS SELECT $1",
            "DEALLOCATE p",
            "DECLARE c CURSOR FOR SELECT 1",
            "CLOSE c",
            "SET work_mem = '8MB'",
            "SET LOCAL work_mem = '8MB'",
            "SET search_path TO a, public",
            "SET TIME ZONE 'UTC'",
            "RESET work_mem",
            "SELECT set_config('search_path', 'a', false)",
        ] {
            assert_eq!(class(sql), StatementKind::Setting, "{sql}");
        }
        for sql in [
            "SELECT * FROM t",
            "TABLE t",
            "SHOW work_mem",
            "EXPLAIN SELECT 1",
            "FETCH 1 FROM c",
            "MOVE 1 IN c",
            "EXECUTE p",
            "SELECT nextval('s')",
        ] {
            assert_eq!(class(sql), StatementKind::Read, "{sql}");
        }
        for sql in [
            "BEGIN",
            "START TRANSACTION READ ONLY",
            "COMMIT",
            "SAVEPOINT a",
        ] {
            assert_eq!(class(sql), StatementKind::Transaction, "{sql}");
        }
    }

    #[test]
    fn refuses_what_lifts_the_read_only_mode_in_a_read_only_session() {
        for sql in [
            "SET default_transaction_read_only = off",
            "SET SESSION default_transaction_read_only TO off",
            "SET transaction_read_only = off",
            "SET SESSION CHARACTERISTICS AS TRANSACTION READ WRITE",
            "BEGIN READ WRITE",
            "SET TRANSACTION READ WRITE",
            "RESET default_transaction_read_only",
            "RESET ALL",
            "DISCARD ALL",
            "SELECT set_config('default_transaction_read_only', 'off', false)",
            "SELECT SET_CONFIG('Transaction_Read_Only', 'off', true)",
        ] {
            assert_eq!(class(sql), StatementKind::ReadWriteTransaction, "{sql}");
        }
    }

    #[test]
    fn refuses_what_no_switch_allows() {
        for sql in [
            "COPY t TO STDOUT",
            "COPY t FROM STDIN",
            "COPY t TO PROGRAM 'gzip > /tmp/t.gz'",
            "COPY t FROM PROGRAM 'cat /etc/passwd'",
            "SELECT set_config(name, 'x', false) FROM t",
        ] {
            assert_eq!(class(sql), StatementKind::Forbidden, "{sql}");
        }
        // A prepared transaction outlives its session, as an XA transaction.
        for sql in [
            "PREPARE TRANSACTION 'x'",
            "COMMIT PREPARED 'x'",
            "ROLLBACK PREPARED 'x'",
        ] {
            assert_eq!(class(sql), StatementKind::XaTransaction, "{sql}");
        }
    }

    #[test]
    fn asks_the_switches_of_the_objects_of_the_server() {
        use WriteKind::*;
        for (sql, kinds) in [
            (
                "CREATE TRIGGER tr BEFORE INSERT ON t FOR EACH ROW EXECUTE FUNCTION f()",
                &[CreateTrigger][..],
            ),
            (
                "CREATE CONSTRAINT TRIGGER tr AFTER INSERT ON t FOR EACH ROW EXECUTE FUNCTION f()",
                &[CreateTrigger],
            ),
            ("ALTER TRIGGER tr ON t RENAME TO tu", &[AlterTrigger]),
            ("DROP TRIGGER tr ON t", &[DropTrigger]),
            (
                "CREATE EVENT TRIGGER e ON ddl_command_start EXECUTE FUNCTION f()",
                &[CreateTrigger],
            ),
            ("ALTER EVENT TRIGGER e DISABLE", &[AlterTrigger]),
            (
                "CREATE RULE r AS ON INSERT TO t DO NOTHING",
                &[CreateTrigger],
            ),
            ("COMMENT ON RULE r ON t IS 'x'", &[AlterTrigger]),
            ("DROP RULE r ON t", &[DropTrigger]),
            ("CREATE ROLE r", &[CreateRole]),
            ("CREATE USER u", &[CreateRole]),
            ("CREATE GROUP g", &[CreateRole]),
            ("ALTER ROLE r WITH LOGIN", &[AlterRole]),
            ("ALTER GROUP g ADD USER u", &[AlterRole]),
            ("COMMENT ON ROLE r IS 'x'", &[AlterRole]),
            ("DROP ROLE IF EXISTS a, b", &[DropRole]),
            ("DROP USER u", &[DropRole]),
            ("GRANT SELECT ON t TO r", &[Grant]),
            ("REVOKE ALL ON t FROM r", &[Grant]),
            ("GRANT r TO u", &[Grant]),
            (
                "ALTER DEFAULT PRIVILEGES IN SCHEMA s GRANT SELECT ON TABLES TO r",
                &[Grant],
            ),
            ("REASSIGN OWNED BY a TO b", &[Grant]),
            (
                "DROP OWNED BY r",
                &[
                    Grant,
                    DropTable,
                    DropView,
                    DropFunction,
                    DropProcedure,
                    DropTrigger,
                    DropSchema,
                ],
            ),
            ("ALTER LARGE OBJECT 1234 OWNER TO r", &[Grant]),
            ("COMMENT ON LARGE OBJECT 1234 IS 'x'", &[Update]),
            (
                "CREATE SCHEMA s CREATE TABLE t (a int) GRANT SELECT ON t TO r",
                &[CreateSchema, CreateTable, Grant],
            ),
            (
                "CREATE FOREIGN DATA WRAPPER w HANDLER h VALIDATOR v",
                &[CreateServer],
            ),
            (
                "CREATE SERVER sv FOREIGN DATA WRAPPER postgres_fdw OPTIONS (host 'h')",
                &[CreateServer],
            ),
            (
                "CREATE USER MAPPING FOR u SERVER sv OPTIONS (user 'x')",
                &[CreateServer],
            ),
            ("ALTER SERVER sv VERSION '2'", &[AlterServer]),
            ("DROP USER MAPPING FOR u SERVER sv", &[DropServer]),
            ("DROP FOREIGN DATA WRAPPER w", &[DropServer]),
            ("CREATE PUBLICATION p FOR ALL TABLES", &[CreateReplication]),
            (
                "CREATE SUBSCRIPTION sub CONNECTION 'host=h' PUBLICATION p",
                &[CreateReplication],
            ),
            ("ALTER SUBSCRIPTION sub DISABLE", &[AlterReplication]),
            ("DROP PUBLICATION p", &[DropReplication]),
            ("CREATE TABLESPACE ts LOCATION '/x'", &[CreateTablespace]),
            ("ALTER TABLESPACE ts RENAME TO tt", &[AlterTablespace]),
            ("DROP TABLESPACE IF EXISTS ts", &[DropTablespace]),
            ("ALTER SYSTEM SET work_mem = '8MB'", &[ServerSettings]),
            ("ALTER SYSTEM RESET ALL", &[ServerSettings]),
        ] {
            assert_eq!(class(sql), write(kinds), "{sql}");
        }
        // Who the session acts as: its privileges, not its data.
        for sql in [
            "SET ROLE r",
            "SET ROLE NONE",
            "RESET ROLE",
            "SET SESSION AUTHORIZATION r",
            "SET SESSION AUTHORIZATION DEFAULT",
            "RESET SESSION AUTHORIZATION",
        ] {
            assert_eq!(class(sql), StatementKind::Setting, "{sql}");
        }
    }
}
