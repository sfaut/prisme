//! Objects that a query drops or truncates without naming their database.
//!
//! `DROP TABLE orders` acts on the current database of the session, which the
//! user may not have in mind: the guard refuses the statement, unless it names
//! its database (`DROP TABLE shop.orders`). The user switches the guard off
//! per kind of statement in the preferences (`QualifiedKind`, the settings
//! `qualified_names`). The analysis reads the syntax tree, never the text, as
//! the classification of the writes does (`classify.rs`), and covers every
//! form that names a schema: `db.name` for MySQL and MariaDB, `schema.name`
//! and `main.name` for SQLite.
//!
//! Temporary tables are exempt: they belong to the session, and have no
//! database to name.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlparser::ast::{ObjectName, ObjectType, Statement};
use ts_rs::TS;

use crate::SessionDialect;
use crate::clickhouse::statements::{Action, ChObject, ClickhouseStatement};
use crate::mysql::statements::MySqlStatement;
use crate::parse::{Parsed, parse_statements};
use crate::temporary::{TableName, table_name};

/// Kind of statement whose objects must be named with their database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QualifiedKind {
    /// `DROP TABLE`.
    DropTable,
    /// `DROP INDEX`: the name of the index, or of its table (`DROP INDEX i ON
    /// shop.orders`) when the dialect names the table.
    DropIndex,
    /// `DROP VIEW`.
    DropView,
    /// `DROP FUNCTION`.
    DropFunction,
    /// `DROP PROCEDURE`.
    DropProcedure,
    /// `DROP EVENT`.
    DropEvent,
    /// `TRUNCATE TABLE`.
    TruncateTable,
}

impl QualifiedKind {
    /// Every kind, in the order of the settings.
    pub const ALL: [Self; 7] = [
        Self::DropTable,
        Self::DropIndex,
        Self::DropView,
        Self::DropFunction,
        Self::DropProcedure,
        Self::DropEvent,
        Self::TruncateTable,
    ];

    /// Name of the kind, as serialized (`drop_table`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DropTable => "drop_table",
            Self::DropIndex => "drop_index",
            Self::DropView => "drop_view",
            Self::DropFunction => "drop_function",
            Self::DropProcedure => "drop_procedure",
            Self::DropEvent => "drop_event",
            Self::TruncateTable => "truncate_table",
        }
    }

    /// Statement of the kind, as the user writes it, for the messages.
    pub fn statement(self) -> &'static str {
        match self {
            Self::DropTable => "DROP TABLE",
            Self::DropIndex => "DROP INDEX",
            Self::DropView => "DROP VIEW",
            Self::DropFunction => "DROP FUNCTION",
            Self::DropProcedure => "DROP PROCEDURE",
            Self::DropEvent => "DROP EVENT",
            Self::TruncateTable => "TRUNCATE TABLE",
        }
    }

    /// Kind of the given name, `None` if it is none.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }
}

/// Kinds of the statements of `sql` that name an object without its database.
/// Empty if every object is named with its database, or if the text cannot
/// be parsed (the classification of the writes refuses it anyway).
///
/// `temporary` tells whether a table named in it is a temporary table of the
/// connection, which needs no database.
pub fn unqualified_names(
    sql: &str,
    dialect: impl Into<SessionDialect>,
    temporary: &dyn Fn(&TableName) -> bool,
) -> BTreeSet<QualifiedKind> {
    let Ok(statements) = parse_statements(sql, dialect) else {
        return BTreeSet::new();
    };
    statements
        .iter()
        .flat_map(|statement| match statement {
            Parsed::Clickhouse(statement) => statement
                .each()
                .into_iter()
                .filter_map(|statement| clickhouse_kind(statement, temporary))
                .collect(),
            statement => Vec::from_iter(kind_of(statement, temporary)),
        })
        .collect()
}

/// Is the name written without a database (a single part)?
fn bare(name: &ObjectName) -> bool {
    name.0.len() < 2
}

/// Is a table named without its database, and not a temporary table?
fn bare_table(name: &ObjectName, temporary: &dyn Fn(&TableName) -> bool) -> bool {
    table_name(name).is_some_and(|table| table.schema.is_none() && !temporary(&table))
}

/// Kind of a statement that names an object without its database.
fn kind_of(statement: &Parsed, temporary: &dyn Fn(&TableName) -> bool) -> Option<QualifiedKind> {
    use QualifiedKind::*;
    match statement {
        Parsed::Sql(Statement::Drop {
            object_type,
            names,
            temporary: drop_temporary,
            table,
            ..
        }) => match object_type {
            ObjectType::Table => (!drop_temporary
                && names.iter().any(|name| bare_table(name, temporary)))
            .then_some(DropTable),
            ObjectType::View => names.iter().any(bare).then_some(DropView),
            // MySQL names the table (`DROP INDEX i ON t`), SQLite and the others the index.
            ObjectType::Index => match table {
                Some(table) => bare_table(table, temporary).then_some(DropIndex),
                None => names.iter().any(bare).then_some(DropIndex),
            },
            _ => None,
        },
        Parsed::Sql(Statement::DropFunction(drop)) => drop
            .func_desc
            .iter()
            .any(|function| bare(&function.name))
            .then_some(DropFunction),
        Parsed::Sql(Statement::DropProcedure { proc_desc, .. }) => proc_desc
            .iter()
            .any(|procedure| bare(&procedure.name))
            .then_some(DropProcedure),
        Parsed::Sql(Statement::Truncate(truncate)) => truncate
            .table_names
            .iter()
            .any(|target| bare_table(&target.name, temporary))
            .then_some(TruncateTable),
        Parsed::MySql(MySqlStatement::DropEvent { name }) => bare(name).then_some(DropEvent),
        _ => None,
    }
}

/// Kind of a statement of ClickHouse that names an object without its
/// database. Its functions have none: they belong to the server.
fn clickhouse_kind(
    statement: &ClickhouseStatement,
    temporary: &dyn Fn(&TableName) -> bool,
) -> Option<QualifiedKind> {
    use QualifiedKind::*;
    match statement {
        ClickhouseStatement::Object(object) if object.action == Action::Drop => {
            let names = &object.names;
            match object.object {
                ChObject::Table => (!object.temporary
                    && names.iter().any(|name| bare_table(name, temporary)))
                .then_some(DropTable),
                ChObject::Dictionary => names.iter().any(bare).then_some(DropTable),
                ChObject::View => names.iter().any(bare).then_some(DropView),
                ChObject::Index => names
                    .iter()
                    .any(|name| bare_table(name, temporary))
                    .then_some(DropIndex),
                _ => None,
            }
        }
        ClickhouseStatement::TruncateTable(Some(name)) => {
            bare_table(name, temporary).then_some(TruncateTable)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;
    use QualifiedKind::*;

    /// Kinds that `sql` leaves without a database, in `dialect`.
    fn kinds(sql: &str, dialect: Dialect) -> Vec<QualifiedKind> {
        unqualified_names(sql, dialect, &|_| false)
            .into_iter()
            .collect()
    }

    #[test]
    fn refuses_a_table_dropped_without_its_database() {
        assert_eq!(kinds("DROP TABLE orders", Dialect::MySql), [DropTable]);
        assert_eq!(
            kinds("DROP TABLE IF EXISTS orders", Dialect::MariaDb),
            [DropTable]
        );
        assert_eq!(kinds("DROP TABLE shop.orders", Dialect::MySql), []);
        assert_eq!(kinds("DROP TABLE `shop`.`orders`", Dialect::MySql), []);
        // One name without database is enough.
        assert_eq!(kinds("DROP TABLE shop.a, b", Dialect::MySql), [DropTable]);
        assert_eq!(kinds("DROP TABLE shop.a, shop.b", Dialect::MySql), []);
    }

    #[test]
    fn refuses_a_table_truncated_without_its_database() {
        assert_eq!(
            kinds("TRUNCATE TABLE orders", Dialect::MySql),
            [TruncateTable]
        );
        assert_eq!(kinds("TRUNCATE orders", Dialect::MySql), [TruncateTable]);
        assert_eq!(kinds("TRUNCATE TABLE shop.orders", Dialect::MySql), []);
    }

    #[test]
    fn follows_the_schema_of_sqlite() {
        assert_eq!(kinds("DROP TABLE t", Dialect::Sqlite), [DropTable]);
        assert_eq!(kinds("DROP TABLE main.t", Dialect::Sqlite), []);
    }

    #[test]
    fn refuses_an_index_dropped_without_its_database() {
        // MySQL and MariaDB name the table of the index, SQLite the index.
        assert_eq!(kinds("DROP INDEX i ON orders", Dialect::MySql), [DropIndex]);
        assert_eq!(
            kinds("DROP INDEX i ON orders", Dialect::MariaDb),
            [DropIndex]
        );
        assert_eq!(kinds("DROP INDEX i ON shop.orders", Dialect::MySql), []);
        assert_eq!(kinds("DROP INDEX i", Dialect::Sqlite), [DropIndex]);
        assert_eq!(kinds("DROP INDEX main.i", Dialect::Sqlite), []);
    }

    #[test]
    fn refuses_a_view_dropped_without_its_database() {
        assert_eq!(kinds("DROP VIEW v", Dialect::MySql), [DropView]);
        assert_eq!(kinds("DROP VIEW IF EXISTS v", Dialect::MariaDb), [DropView]);
        assert_eq!(kinds("DROP VIEW shop.v", Dialect::MySql), []);
        assert_eq!(kinds("DROP VIEW `shop`.`v`", Dialect::MySql), []);
        assert_eq!(kinds("DROP VIEW v", Dialect::Sqlite), [DropView]);
        assert_eq!(kinds("DROP VIEW main.v", Dialect::Sqlite), []);
    }

    #[test]
    fn refuses_a_function_dropped_without_its_database() {
        assert_eq!(kinds("DROP FUNCTION f", Dialect::MySql), [DropFunction]);
        assert_eq!(
            kinds("DROP FUNCTION IF EXISTS f", Dialect::MariaDb),
            [DropFunction]
        );
        assert_eq!(kinds("DROP FUNCTION shop.f", Dialect::MySql), []);
        assert_eq!(kinds("DROP FUNCTION `shop`.`f`", Dialect::MariaDb), []);
    }

    #[test]
    fn refuses_a_procedure_dropped_without_its_database() {
        assert_eq!(kinds("DROP PROCEDURE p", Dialect::MySql), [DropProcedure]);
        assert_eq!(
            kinds("DROP PROCEDURE IF EXISTS p", Dialect::MariaDb),
            [DropProcedure]
        );
        assert_eq!(kinds("DROP PROCEDURE shop.p", Dialect::MySql), []);
        assert_eq!(kinds("DROP PROCEDURE `shop`.`p`", Dialect::MariaDb), []);
    }

    #[test]
    fn refuses_an_event_dropped_without_its_database() {
        assert_eq!(kinds("DROP EVENT e", Dialect::MySql), [DropEvent]);
        assert_eq!(
            kinds("DROP EVENT IF EXISTS e", Dialect::MariaDb),
            [DropEvent]
        );
        assert_eq!(kinds("DROP EVENT shop.e", Dialect::MySql), []);
        assert_eq!(kinds("DROP EVENT `shop`.`e`", Dialect::MariaDb), []);
    }

    #[test]
    fn gives_every_kind_of_a_batch() {
        assert_eq!(
            kinds("DROP TABLE a; TRUNCATE shop.b; DROP VIEW c", Dialect::MySql),
            [DropTable, DropView]
        );
    }

    #[test]
    fn leaves_the_temporary_tables_alone() {
        assert_eq!(kinds("DROP TEMPORARY TABLE t", Dialect::MySql), []);
        let known = |table: &TableName| table.name == "tmp";
        let of = |sql| {
            unqualified_names(sql, Dialect::MySql, &known)
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(of("DROP TABLE tmp"), []);
        assert_eq!(of("TRUNCATE TABLE tmp"), []);
        assert_eq!(of("DROP TABLE tmp, other"), [DropTable]);
    }

    #[test]
    fn ignores_what_is_neither_a_drop_nor_a_truncate() {
        assert_eq!(kinds("SELECT * FROM orders", Dialect::MySql), []);
        assert_eq!(kinds("DELETE FROM orders", Dialect::MySql), []);
        assert_eq!(kinds("CREATE TABLE orders (a INT)", Dialect::MySql), []);
        assert_eq!(kinds("not sql at all (", Dialect::MySql), []);
    }

    #[test]
    fn names_its_kinds_as_the_settings_do() {
        for kind in QualifiedKind::ALL {
            assert_eq!(QualifiedKind::from_name(kind.as_str()), Some(kind));
        }
        assert_eq!(QualifiedKind::from_name("drop_database"), None);
    }

    #[test]
    fn reads_the_statements_of_clickhouse() {
        let kinds = |sql| kinds(sql, Dialect::Clickhouse);
        assert_eq!(kinds("DROP TABLE orders SYNC"), [DropTable]);
        assert_eq!(kinds("DETACH TABLE orders"), [DropTable]);
        assert_eq!(kinds("DROP DICTIONARY d"), [DropTable]);
        assert_eq!(kinds("TRUNCATE orders"), [TruncateTable]);
        assert_eq!(kinds("DROP INDEX i ON orders"), [DropIndex]);
        assert_eq!(
            kinds("DROP TABLE shop.a PARALLEL WITH DROP VIEW v"),
            [DropView]
        );
        assert_eq!(kinds("DROP TABLE shop.a, shop.b"), []);
        assert_eq!(kinds("DROP TEMPORARY TABLE t"), []);
        assert_eq!(kinds("DROP FUNCTION f"), []);
    }
}
