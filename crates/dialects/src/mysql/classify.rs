//! Classification of the statements of MySQL and MariaDB, for the write
//! switches (`classify.rs`), every command of both measured
//! (`tests/fixtures/mysql/commands.sql`, `tests/fixtures/mariadb/commands.sql`,
//! `docs/SQL-COMPARISON.md`, section 3.23):
//!
//! - reads: `SHOW`, `HELP`, `DESCRIBE`, `CHECKSUM TABLE`, `CHECK VIEW`,
//!   `HANDLER ... READ`, and `EXECUTE` of a statement prepared, checked by
//!   its `PREPARE`, as in PostgreSQL (`docs/ROADMAP-POSTGRESQL.md`,
//!   decision 22); `NEXT VALUE FOR` of a sequence, as `nextval`;
//! - settings of the session: `SELECT ... INTO @v`, `DO`, `LOCK TABLES`,
//!   `UNLOCK TABLES`, `HANDLER ... OPEN` and `CLOSE`, `DEALLOCATE PREPARE`,
//!   `SET CHARACTER SET`, `SET ROLE`, `SET RESOURCE GROUP g`, and a
//!   `PREPARE` of a read;
//! - "Maintenance": `ANALYZE`, `OPTIMIZE`, `REPAIR`, `CHECK TABLE`, `FLUSH`,
//!   `CACHE INDEX`, `LOAD INDEX`, `RESET QUERY CACHE`;
//! - "Extensions": plugins, components and loadable functions;
//! - "Réplication": `CHANGE REPLICATION SOURCE`, `CHANGE MASTER`, `START`
//!   and `STOP REPLICA`, `RESET REPLICA` under its `ALTER`; the binary logs
//!   deleted (`PURGE BINARY LOGS`, `RESET MASTER`) and `RESET REPLICA ALL`
//!   under its `DROP`;
//! - "Tablespaces": tablespaces, undo tablespaces, log file groups;
//! - "KILL": the sessions of the server; "SHUTDOWN": `SHUTDOWN`, `RESTART`,
//!   `ALTER INSTANCE`, `CLONE INSTANCE`, `LOCK INSTANCE FOR BACKUP`,
//!   `BACKUP STAGE`; `CLONE LOCAL DATA DIRECTORY` writes a file;
//! - "GLOBAL": the settings of the server, and its resource groups;
//! - sequences of MariaDB and spatial reference systems of MySQL under the
//!   switches of the tables, `IMPORT TABLE` under `CREATE TABLE`; a package
//!   of MariaDB under the switches of the functions and the procedures;
//!   `DELETE HISTORY` deletes;
//! - a statement that runs another needs what it needs (`ANALYZE SELECT`,
//!   `SET STATEMENT ... FOR`, `EXECUTE IMMEDIATE`), and `FOR PORTION OF`
//!   inserts too; a compound statement needs what its statements need;
//! - refused: `BINLOG`, which replays any write, a statement whose text is
//!   computed, `LOAD DATA LOCAL`, and the XA transactions.

use sqlparser::ast::{ObjectType, SetExpr, Statement};

use crate::Dialect;
use crate::classify::{Need, Needs, Refusal, WriteKind, all_temporary, on};
use crate::mysql::commands::{Action, Command};
use crate::mysql::compound::Wrap;
use crate::mysql::statements::MySqlStatement;
use crate::parse::Parsed;
use crate::temporary::TableName;

/// What a statement of MySQL or MariaDB needs, `None` when the rules shared
/// by the dialects apply (`classify.rs`); `temporary` tells the temporary
/// tables of the connection.
pub(crate) fn need(
    statement: &Parsed,
    dialect: Dialect,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Option<Need> {
    match statement {
        Parsed::MySql(statement) => Some(statement_need(statement, dialect, temporary)),
        Parsed::Sql(statement) => sql_need(statement, temporary),
        _ => None,
    }
}

/// What a statement of `sqlparser` needs in MySQL and MariaDB, `None` for
/// the rules shared by the dialects.
fn sql_need(statement: &Statement, temporary: &dyn Fn(&TableName) -> bool) -> Option<Need> {
    use WriteKind::*;
    let write = |kinds: Vec<WriteKind>| Some(Need::Write(kinds));
    match statement {
        // Sets variables: a setting of the session, as the `INTO @v` that
        // follows the `FROM`.
        Statement::Query(query) if matches!(query.body.as_ref(), SetExpr::Select(select) if select.into.is_some()) => {
            Some(Need::Setting)
        }
        Statement::Flush { .. } => write(vec![Maintenance]),
        Statement::Kill { .. } => write(vec![Sessions]),
        Statement::LockTables { .. } | Statement::UnlockTables | Statement::Deallocate { .. } => {
            Some(Need::Setting)
        }
        Statement::Execute { .. } => Some(Need::Read),
        Statement::CreateSequence {
            temporary: created_temporary,
            ..
        } => write(vec![on(
            *created_temporary,
            CreateTable,
            CreateTemporaryTable,
        )]),
        Statement::Drop {
            object_type: ObjectType::Sequence,
            names,
            temporary: drop_temporary,
            ..
        } => write(vec![on(
            *drop_temporary || all_temporary(names, temporary),
            DropTable,
            DropTemporaryTable,
        )]),
        _ => None,
    }
}

/// What a statement of `mysql/statements.rs` needs.
fn statement_need(
    statement: &MySqlStatement,
    dialect: Dialect,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Need {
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
        MySqlStatement::Command(command) => command_need(*command),
        MySqlStatement::Wrapped { statement, wrap } => {
            wrapped_need(statement, *wrap, dialect, temporary)
        }
        MySqlStatement::Compound { statements } => {
            let mut needs = Needs::default();
            for statement in statements {
                if let Err(refusal) = needs.add(statement, dialect, temporary) {
                    return refused(refusal);
                }
            }
            needs.need()
        }
        statement => write_kinds(statement, temporary).map_or(Need::Forbidden, Need::Write),
    }
}

/// What a statement run by another needs: the same, a setting for a read
/// prepared, and an insertion with the parts of the rows outside a
/// portion.
fn wrapped_need(
    statement: &Parsed,
    wrap: Wrap,
    dialect: Dialect,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Need {
    let mut needs = Needs::default();
    if let Err(refusal) = needs.add(statement, dialect, temporary) {
        return refused(refusal);
    }
    match (wrap, needs.need()) {
        (Wrap::Prepared, Need::Read) => Need::Setting,
        (Wrap::Portion, Need::Write(mut kinds)) => {
            kinds.push(WriteKind::Insert);
            Need::Write(kinds)
        }
        (_, need) => need,
    }
}

/// The need of statements that cannot run.
fn refused(refusal: Refusal) -> Need {
    match refusal {
        Refusal::Forbidden => Need::Forbidden,
        Refusal::Xa => Need::Xa,
    }
}

/// What a command recognised by its first words needs.
fn command_need(command: Command) -> Need {
    use WriteKind::*;
    let by_action = |action: Action, create, alter, drop| match action {
        Action::Create => create,
        Action::Alter => alter,
        Action::Drop => drop,
    };
    let kind = match command {
        Command::Read => return Need::Read,
        Command::Setting => return Need::Setting,
        Command::Binlog | Command::Dynamic => return Need::Forbidden,
        Command::Maintenance => Maintenance,
        Command::Plugins => Extensions,
        Command::Replication => AlterReplication,
        Command::ReplicationReset => DropReplication,
        Command::Sessions => Sessions,
        Command::ServerControl => ServerControl,
        Command::ResourceGroups => ServerSettings,
        Command::CloneLocal => FileWrite,
        Command::Tablespace(action) => {
            by_action(action, CreateTablespace, AlterTablespace, DropTablespace)
        }
        Command::SpatialReferenceSystem(action) => {
            by_action(action, CreateTable, AlterTable, DropTable)
        }
        Command::ImportTable => CreateTable,
    };
    Need::Write(vec![kind])
}

/// Kinds of a write that `sqlparser` does not parse, `None` for a statement
/// that writes nothing (a control of the transaction); `temporary` tells the
/// temporary tables of the connection.
fn write_kinds(
    statement: &MySqlStatement,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Option<Vec<WriteKind>> {
    use WriteKind::*;
    Some(match statement {
        // The driver reads no file of the client: asked for one, it closes
        // the session (measured on MariaDB 12.3.3, whose `local_infile` is
        // on by default; `docs/SQL-COMPARISON.md`, section 3.22).
        MySqlStatement::LoadData { local: true, .. } => return None,
        // The rows of the same key are deleted first.
        MySqlStatement::LoadData { replace: true, .. } => vec![Insert, Delete],
        MySqlStatement::LoadData { .. } => vec![Insert],
        MySqlStatement::CreateProcedure { .. } => vec![CreateProcedure],
        MySqlStatement::CreateFunction { .. } => vec![CreateFunction],
        MySqlStatement::AlterRoutine { procedure: true } => vec![CreateProcedure],
        MySqlStatement::AlterRoutine { procedure: false } => vec![CreateFunction],
        MySqlStatement::Package {
            action: Action::Drop,
        } => vec![DropFunction, DropProcedure],
        MySqlStatement::Package { .. } => vec![CreateFunction, CreateProcedure],
        MySqlStatement::CreateEvent { .. } => vec![CreateEvent],
        MySqlStatement::AlterEvent { .. } => vec![AlterEvent],
        MySqlStatement::DropEvent { .. } => vec![DropEvent],
        MySqlStatement::AlterDatabase { .. } => vec![AlterSchema],
        // The database it replaces is dropped, with its tables.
        MySqlStatement::CreateDatabase { or_replace: true } => vec![CreateSchema, DropSchema],
        MySqlStatement::CreateDatabase { or_replace: false } => vec![CreateSchema],
        MySqlStatement::CreateView => vec![CreateView],
        MySqlStatement::CreateTrigger { .. } => vec![CreateTrigger],
        MySqlStatement::CreateAccount => vec![CreateRole],
        MySqlStatement::AlterAccount => vec![AlterRole],
        MySqlStatement::DropAccount => vec![DropRole],
        MySqlStatement::Privileges => vec![Grant],
        MySqlStatement::CreateServer => vec![CreateServer],
        MySqlStatement::AlterServer => vec![AlterServer],
        MySqlStatement::DropServer => vec![DropServer],
        MySqlStatement::PersistSetting => vec![ServerSettings],
        MySqlStatement::SelectInto { file: true, .. } => vec![FileWrite],
        MySqlStatement::AlterTable { name } => vec![on(
            all_temporary([name], temporary),
            AlterTable,
            AlterTemporaryTable,
        )],
        MySqlStatement::DeleteHistory { .. } => vec![Delete],
        MySqlStatement::Sequence {
            action,
            temporary,
            or_replace,
        } => {
            let temporary = *temporary;
            match action {
                Action::Create if *or_replace => vec![
                    on(temporary, CreateTable, CreateTemporaryTable),
                    on(temporary, DropTable, DropTemporaryTable),
                ],
                Action::Create => vec![on(temporary, CreateTable, CreateTemporaryTable)],
                Action::Alter => vec![on(temporary, AlterTable, AlterTemporaryTable)],
                Action::Drop => vec![on(temporary, DropTable, DropTemporaryTable)],
            }
        }
        MySqlStatement::SetTransaction { .. }
        | MySqlStatement::StartTransaction { .. }
        | MySqlStatement::EndTransaction { .. }
        | MySqlStatement::SelectInto { file: false, .. }
        | MySqlStatement::Xa
        | MySqlStatement::Command(_)
        | MySqlStatement::Wrapped { .. }
        | MySqlStatement::Compound { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use crate::Dialect;
    use crate::classify::{StatementKind, WriteKind, classify};

    use WriteKind::*;

    /// Kind of the MySQL statement `sql`.
    fn mysql(sql: &str) -> StatementKind {
        classify(sql, Dialect::MySql)
    }

    /// Kind of the MariaDB statement `sql`.
    fn mariadb(sql: &str) -> StatementKind {
        classify(sql, Dialect::MariaDb)
    }

    /// A write of the `kinds`.
    fn write(kinds: &[WriteKind]) -> StatementKind {
        StatementKind::Write(kinds.iter().copied().collect())
    }

    #[test]
    fn reads_the_commands_that_change_nothing() {
        for sql in [
            "SHOW TABLES",
            "HELP 'SELECT'",
            "DESCRIBE t a",
            "EXPLAIN FOR CONNECTION 12",
            "CHECKSUM TABLE t",
            "HANDLER h READ FIRST",
            "EXECUTE s USING @a",
        ] {
            assert_eq!(mysql(sql), StatementKind::Read, "{sql}");
        }
        assert_eq!(mariadb("CHECK VIEW v"), StatementKind::Read);
        assert_eq!(mariadb("SELECT NEXT VALUE FOR s"), StatementKind::Read);
    }

    #[test]
    fn sets_the_session() {
        for sql in [
            "SET CHARACTER SET utf8mb4",
            "SET ROLE r",
            "SET RESOURCE GROUP g",
            "DO SLEEP(1)",
            "LOCK TABLES t READ",
            "UNLOCK TABLES",
            "HANDLER t OPEN",
            "DEALLOCATE PREPARE s",
            "PREPARE s FROM 'SELECT 1'",
        ] {
            assert_eq!(mysql(sql), StatementKind::Setting, "{sql}");
        }
    }

    #[test]
    fn prepares_what_the_text_does() {
        assert_eq!(mysql("PREPARE s FROM 'DELETE FROM t'"), write(&[Delete]));
        assert_eq!(mysql("PREPARE s FROM @v"), StatementKind::Forbidden);
        assert_eq!(
            mariadb("EXECUTE IMMEDIATE 'UPDATE t SET a = 1'"),
            write(&[Update])
        );
        assert_eq!(
            mariadb("EXECUTE IMMEDIATE CONCAT('SELECT ', 1)"),
            StatementKind::Forbidden
        );
    }

    #[test]
    fn runs_the_statement_held() {
        assert_eq!(mariadb("ANALYZE SELECT * FROM t"), StatementKind::Read);
        assert_eq!(mariadb("ANALYZE DELETE FROM t"), write(&[Delete]));
        assert_eq!(
            mariadb("SET STATEMENT max_statement_time = 1 FOR UPDATE t SET a = 1"),
            write(&[Update])
        );
        assert_eq!(
            mariadb("DELETE FROM t FOR PORTION OF p FROM '2026-01-01' TO '2026-02-01'"),
            write(&[Delete, Insert])
        );
        assert_eq!(
            mariadb("DELETE HISTORY FROM t BEFORE SYSTEM_TIME '2026-01-01'"),
            write(&[Delete])
        );
    }

    #[test]
    fn folds_the_statements_of_a_compound_statement() {
        assert_eq!(
            mariadb("BEGIN NOT ATOMIC SELECT 1; END"),
            StatementKind::Read
        );
        assert_eq!(
            mariadb(
                "BEGIN NOT ATOMIC DECLARE CONTINUE HANDLER FOR SQLEXCEPTION DELETE FROM u; \
                 IF 1 THEN INSERT INTO t VALUES (1); END IF; END"
            ),
            write(&[Insert, Delete])
        );
        assert_eq!(
            mariadb("WHILE 0 DO DROP TABLE t; END WHILE"),
            write(&[DropTable])
        );
    }

    #[test]
    fn gives_each_command_of_the_server_its_switch() {
        for (sql, kind) in [
            ("ANALYZE TABLE t", Maintenance),
            ("FLUSH TABLES", Maintenance),
            ("CACHE INDEX t IN c", Maintenance),
            ("INSTALL PLUGIN p SONAME 'p.so'", Extensions),
            (
                "CREATE FUNCTION f RETURNS INTEGER SONAME 'f.so'",
                Extensions,
            ),
            ("START REPLICA", AlterReplication),
            ("RESET REPLICA", AlterReplication),
            ("RESET REPLICA ALL", DropReplication),
            ("PURGE BINARY LOGS TO 'b.000002'", DropReplication),
            ("KILL QUERY 12", Sessions),
            ("SHUTDOWN", ServerControl),
            ("ALTER INSTANCE RELOAD TLS", ServerControl),
            ("CLONE LOCAL DATA DIRECTORY = '/tmp/c'", FileWrite),
            ("CREATE RESOURCE GROUP g TYPE = USER", ServerSettings),
            ("RESET PERSIST", ServerSettings),
            (
                "CREATE UNDO TABLESPACE u ADD DATAFILE 'u.ibu'",
                CreateTablespace,
            ),
            ("DROP SPATIAL REFERENCE SYSTEM 4120", DropTable),
            ("IMPORT TABLE FROM '/tmp/t.sdi'", CreateTable),
            ("SET PASSWORD = 'x'", AlterRole),
            ("ALTER FUNCTION f COMMENT 'c'", CreateFunction),
            ("CREATE INDEX i ON t (a) ALGORITHM = INPLACE", AlterTable),
        ] {
            assert_eq!(mysql(sql), write(&[kind]), "{sql}");
        }
        assert_eq!(mysql("BINLOG 'abc'"), StatementKind::Forbidden);
    }

    #[test]
    fn classifies_the_objects_of_mariadb() {
        assert_eq!(mariadb("CREATE SEQUENCE s"), write(&[CreateTable]));
        assert_eq!(
            mariadb("CREATE OR REPLACE TEMPORARY SEQUENCE s"),
            write(&[CreateTemporaryTable, DropTemporaryTable])
        );
        assert_eq!(mariadb("ALTER SEQUENCE s RESTART"), write(&[AlterTable]));
        assert_eq!(
            mariadb("CREATE PACKAGE k PROCEDURE p(); END"),
            write(&[CreateFunction, CreateProcedure])
        );
        assert_eq!(
            mariadb("DROP PACKAGE k"),
            write(&[DropFunction, DropProcedure])
        );
        assert_eq!(
            mariadb("CREATE OR REPLACE DATABASE db"),
            write(&[CreateSchema, DropSchema])
        );
        assert_eq!(mariadb("BACKUP STAGE START"), write(&[ServerControl]));
        assert_eq!(mariadb("KILL USER u"), write(&[Sessions]));
    }
}
