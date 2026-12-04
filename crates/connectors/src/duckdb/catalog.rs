//! Catalog of a DuckDB session, read on the thread of its connection by the
//! functions of the library (`docs/TODO-DUCKDB.md`, decision 19): the
//! catalogs of its instance and their schemas (`duckdb_schemas()`), the
//! tables and views of a schema (`duckdb_tables()`, `duckdb_views()`), then
//! their columns (`duckdb_columns()`), keys (`duckdb_constraints()`),
//! indexes (`duckdb_indexes()`, whose expressions DuckDB gives as the text
//! of a list) and triggers (`duckdb_triggers()`, DuckDB 2.0).
//!
//! A namespace is a catalog and a schema (decision 9). The main database
//! comes first, then the databases attached, in their order; `temp` and
//! `system`, and the schemas `information_schema` and `pg_catalog`, are of
//! the system. The comments are those of `COMMENT ON`; the rows of a table,
//! the estimate DuckDB keeps (`estimated_size`).
//!
//! The catalog takes the neutral forms of `crate::catalog`, those of MySQL
//! as a model: the primary key is an index named `PRIMARY`, a unique
//! constraint an index of its name, and a column filled by a sequence
//! (`DEFAULT nextval(...)`) is `auto_increment`.

use duckdb_neo::connection::Connection;

use super::session::DuckdbConnection;
use super::values::texts;
use crate::api::{ConnectorError, Namespace};
use crate::catalog::{
    ColumnInfo, ForeignKeyInfo, IndexInfo, NamespaceInfo, ObjectInfo, ObjectKind, PRIMARY,
    TableDetails, TableDetailsBuilder, TriggerInfo, mark_index_keys,
};
use crate::columns::Cell;
use crate::files::BlockingCatalog;

/// Catalogs of the system: that of the functions and types of DuckDB, and
/// that of the temporary objects of a connection.
const SYSTEM_CATALOGS: [&str; 2] = ["system", "temp"];

/// Schemas of the system, in every catalog.
const SYSTEM_SCHEMAS: [&str; 2] = ["information_schema", "pg_catalog"];

/// Text of the cell `index` of `row`, empty for NULL.
fn text(row: &[Cell], index: usize) -> String {
    row.get(index).cloned().flatten().unwrap_or_default()
}

/// Is the cell `index` of `row` true?
fn flag(row: &[Cell], index: usize) -> bool {
    row.get(index).and_then(Option::as_deref) == Some("true")
}

/// Catalog and schema of `namespace`.
fn parts(namespace: &Namespace) -> Result<(&str, &str), ConnectorError> {
    match namespace.0.as_slice() {
        [catalog, schema] => Ok((catalog, schema)),
        _ => Err(ConnectorError::Unsupported(
            "a namespace of DuckDB other than a catalog and a schema",
        )),
    }
}

/// Schemas of every catalog of the instance, the main catalog `main` first,
/// then the others in the order they were attached, those of the system
/// last; in a catalog, `main` first, then by name.
pub(super) fn namespaces(
    connection: &Connection,
    main: &str,
) -> duckdb_neo::Result<Vec<NamespaceInfo>> {
    let rows = texts(
        connection,
        "SELECT s.database_name, s.schema_name, coalesce(s.comment, '') \
         FROM duckdb_schemas() s JOIN duckdb_databases() d USING (database_oid) \
         ORDER BY d.database_name IN ('system', 'temp'), d.database_name <> $1, \
                  d.database_oid, s.schema_name <> 'main', s.schema_name",
        &[main],
    )?;
    let mut namespaces: Vec<NamespaceInfo> = rows
        .iter()
        .map(|row| {
            let (catalog, schema) = (text(row, 0), text(row, 1));
            NamespaceInfo {
                system: SYSTEM_CATALOGS.contains(&catalog.as_str())
                    || SYSTEM_SCHEMAS.contains(&schema.as_str()),
                namespace: Namespace(vec![catalog, schema]),
                comment: text(row, 2),
            }
        })
        .collect();
    // The schemas of the system last, in the order of their catalog.
    namespaces.sort_by_key(|namespace| namespace.system);
    Ok(namespaces)
}

/// Objects of the schema `schema` of the catalog `catalog`, by name:
/// tables and views, those DuckDB keeps for itself being of the system;
/// sequences, macros (one per name, whatever its overloads) and types of
/// the user (`docs/TODO-DUCKDB.md`, decision 19), those of DuckDB left out
/// (`internal`).
pub(super) fn objects(
    connection: &Connection,
    catalog: &str,
    schema: &str,
) -> duckdb_neo::Result<Vec<ObjectInfo>> {
    let rows = texts(
        connection,
        "SELECT table_name, 'table', estimated_size, coalesce(comment, ''), internal \
         FROM duckdb_tables() WHERE database_name = $1 AND schema_name = $2 \
         UNION ALL \
         SELECT view_name, 'view', NULL, coalesce(comment, ''), internal \
         FROM duckdb_views() WHERE database_name = $1 AND schema_name = $2 \
         UNION ALL \
         SELECT sequence_name, 'sequence', NULL, coalesce(comment, ''), false \
         FROM duckdb_sequences() WHERE database_name = $1 AND schema_name = $2 \
         UNION ALL \
         SELECT DISTINCT function_name, function_type, NULL, coalesce(comment, ''), false \
         FROM duckdb_functions() WHERE database_name = $1 AND schema_name = $2 \
         AND NOT internal AND function_type IN ('macro', 'table_macro') \
         UNION ALL \
         SELECT type_name, 'type', NULL, coalesce(comment, ''), false \
         FROM duckdb_types() WHERE database_name = $1 AND schema_name = $2 AND NOT internal \
         ORDER BY 1, 2",
        &[catalog, schema],
    )?;
    Ok(rows
        .iter()
        .map(|row| {
            let kind = match text(row, 1).as_str() {
                _ if flag(row, 4) => ObjectKind::SystemTable,
                "view" => ObjectKind::View,
                "sequence" => ObjectKind::Sequence,
                "macro" => ObjectKind::Macro,
                "table_macro" => ObjectKind::TableMacro,
                "type" => ObjectKind::Type,
                _ => ObjectKind::Table,
            };
            ObjectInfo {
                name: text(row, 0),
                kind,
                rows: match kind {
                    ObjectKind::Table => text(row, 2).parse().ok(),
                    _ => None,
                },
                enabled: None,
                comment: text(row, 3),
            }
        })
        .collect())
}

/// Details of the tables of the schema `schema` of the catalog `catalog`:
/// their columns, their keys and indexes, their foreign keys.
pub(super) fn details(
    connection: &Connection,
    catalog: &str,
    schema: &str,
) -> duckdb_neo::Result<Vec<TableDetails>> {
    let parameters = [catalog, schema];
    let mut builder = TableDetailsBuilder::default();
    let columns = texts(
        connection,
        "SELECT c.table_name, c.column_name, c.data_type, c.is_nullable, \
                coalesce(c.column_default, ''), coalesce(c.comment, '') \
         FROM duckdb_columns() c JOIN duckdb_tables() t USING (table_oid) \
         WHERE c.database_name = $1 AND c.schema_name = $2 \
         ORDER BY c.table_name, c.column_index",
        &parameters,
    )?;
    for row in &columns {
        builder.column(
            &text(row, 0),
            ColumnInfo {
                name: text(row, 1),
                column_type: text(row, 2),
                nullable: flag(row, 3),
                key: String::new(),
                auto_increment: text(row, 4).starts_with("nextval("),
                comment: text(row, 5),
            },
        );
    }
    let keys = texts(
        connection,
        "SELECT table_name, constraint_type, constraint_name, \
                unnest(constraint_column_names), \
                unnest(coalesce(referenced_column_names, [])), \
                coalesce(referenced_table, '') \
         FROM duckdb_constraints() \
         WHERE database_name = $1 AND schema_name = $2 \
           AND constraint_type IN ('PRIMARY KEY', 'UNIQUE', 'FOREIGN KEY') \
         ORDER BY table_name, constraint_type, constraint_name",
        &parameters,
    )?;
    for row in &keys {
        let (table, kind, name, column) = (text(row, 0), text(row, 1), text(row, 2), text(row, 3));
        match kind.as_str() {
            "FOREIGN KEY" => builder.foreign_key_part(
                &table,
                ForeignKeyInfo {
                    name,
                    columns: vec![column],
                    referenced_schema: schema.to_string(),
                    referenced_table: text(row, 5),
                    referenced_columns: vec![text(row, 4)],
                },
            ),
            primary_or_unique => builder.index_part(
                &table,
                IndexInfo {
                    name: if primary_or_unique == "PRIMARY KEY" {
                        PRIMARY.to_string()
                    } else {
                        name
                    },
                    columns: vec![column],
                    unique: true,
                    comment: String::new(),
                },
            ),
        }
    }
    let indexes = texts(
        connection,
        "SELECT table_name, index_name, is_unique, unnest(expressions::VARCHAR[]), coalesce(comment, '') \
         FROM duckdb_indexes() WHERE database_name = $1 AND schema_name = $2 \
         ORDER BY table_name, index_name",
        &parameters,
    )?;
    for row in &indexes {
        builder.index_part(
            &text(row, 0),
            IndexInfo {
                name: text(row, 1),
                columns: vec![text(row, 3)],
                unique: flag(row, 2),
                comment: text(row, 4),
            },
        );
    }
    let triggers = texts(
        connection,
        "SELECT table_name, trigger_name, action_timing, event_manipulation, \
                coalesce(comment, '') \
         FROM duckdb_triggers() WHERE database_name = $1 AND schema_name = $2 \
         ORDER BY table_name, action_timing, event_manipulation, trigger_name",
        &parameters,
    )?;
    for row in &triggers {
        builder.trigger(
            &text(row, 0),
            TriggerInfo {
                name: text(row, 1),
                timing: text(row, 2),
                event: text(row, 3),
                comment: text(row, 4),
            },
        );
    }
    let mut tables = builder.build();
    for details in &mut tables {
        let primary: Vec<String> = details
            .indexes
            .iter()
            .filter(|index| index.name == PRIMARY)
            .flat_map(|index| index.columns.clone())
            .collect();
        for column in &mut details.columns {
            if primary.contains(&column.name) {
                column.key = "PRI".to_string();
            }
        }
        mark_index_keys(details);
    }
    Ok(tables)
}

impl BlockingCatalog for DuckdbConnection {
    fn namespaces(&mut self) -> Result<Vec<NamespaceInfo>, ConnectorError> {
        Ok(namespaces(&self.connection, &self.main)?)
    }

    fn objects(&mut self, namespace: &Namespace) -> Result<Vec<ObjectInfo>, ConnectorError> {
        let (catalog, schema) = parts(namespace)?;
        Ok(objects(&self.connection, catalog, schema)?)
    }

    fn details(&mut self, namespace: &Namespace) -> Result<Vec<TableDetails>, ConnectorError> {
        let (catalog, schema) = parts(namespace)?;
        Ok(details(&self.connection, catalog, schema)?)
    }
}

#[cfg(test)]
mod tests {
    use duckdb_neo::Parameters;
    use duckdb_neo::environment::{Environment, StorageLocation};

    use super::*;

    fn connection() -> Connection {
        let connection = Environment::new()
            .unwrap()
            .open(StorageLocation::InMemory)
            .unwrap()
            .connect()
            .unwrap();
        for sql in [
            "CREATE SCHEMA sales",
            "CREATE SEQUENCE sales.ids",
            "CREATE TABLE sales.customers (id INTEGER PRIMARY KEY DEFAULT nextval('sales.ids'), \
                 email VARCHAR UNIQUE, name VARCHAR NOT NULL)",
            "COMMENT ON TABLE sales.customers IS 'Clients'",
            "COMMENT ON COLUMN sales.customers.name IS 'Nom'",
            "CREATE TABLE sales.orders (id INTEGER, customer INTEGER REFERENCES sales.customers (id), \
                 total DECIMAL(10, 2), PRIMARY KEY (id, customer))",
            "CREATE INDEX orders_total ON sales.orders (total)",
            "CREATE INDEX orders_doubled ON sales.orders ((total * 2))",
            "CREATE VIEW sales.big AS SELECT * FROM sales.orders WHERE total > 100",
            "CREATE MACRO sales.plus(x) AS x + 1, (x, y) AS x + y",
            "COMMENT ON MACRO sales.plus IS 'Plus'",
            "CREATE MACRO sales.first(n) AS TABLE SELECT * FROM range(n)",
            "CREATE TYPE sales.mood AS ENUM ('sad', 'happy')",
            "COMMENT ON SEQUENCE sales.ids IS 'Identifiants'",
            "INSERT INTO sales.customers (email, name) VALUES ('a@b', 'A'), ('c@d', 'C')",
        ] {
            connection.execute(sql, Parameters::None).unwrap();
        }
        connection
    }

    #[test]
    fn lists_the_schemas_of_each_catalog() {
        let namespaces = namespaces(&connection(), "memory").unwrap();
        let paths: Vec<(String, bool)> = namespaces
            .iter()
            .map(|info| (info.namespace.0.join("."), info.system))
            .collect();
        assert_eq!(
            &paths[..2],
            [
                ("memory.main".to_string(), false),
                ("memory.sales".to_string(), false)
            ]
        );
        assert!(paths.iter().skip(2).all(|(_, system)| *system), "{paths:?}");
        assert!(paths.contains(&("system.information_schema".to_string(), true)));
    }

    #[test]
    fn lists_the_objects_of_a_schema() {
        let objects = objects(&connection(), "memory", "sales").unwrap();
        let listed: Vec<(&str, ObjectKind, Option<u64>, &str)> = objects
            .iter()
            .map(|object| {
                (
                    object.name.as_str(),
                    object.kind,
                    object.rows,
                    object.comment.as_str(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                ("big", ObjectKind::View, None, ""),
                ("customers", ObjectKind::Table, Some(2), "Clients"),
                ("first", ObjectKind::TableMacro, None, ""),
                ("ids", ObjectKind::Sequence, None, "Identifiants"),
                ("mood", ObjectKind::Type, None, ""),
                ("orders", ObjectKind::Table, Some(0), ""),
                // Two overloads, one macro.
                ("plus", ObjectKind::Macro, None, "Plus"),
            ]
        );
    }

    #[test]
    fn details_the_tables_of_a_schema() {
        let tables = details(&connection(), "memory", "sales").unwrap();
        let customers = &tables[0];
        assert_eq!(customers.table, "customers");
        let columns: Vec<(&str, &str, bool, &str, bool, &str)> = customers
            .columns
            .iter()
            .map(|column| {
                (
                    column.name.as_str(),
                    column.column_type.as_str(),
                    column.nullable,
                    column.key.as_str(),
                    column.auto_increment,
                    column.comment.as_str(),
                )
            })
            .collect();
        assert_eq!(
            columns,
            [
                ("id", "INTEGER", false, "PRI", true, ""),
                ("email", "VARCHAR", true, "UNI", false, ""),
                ("name", "VARCHAR", false, "", false, "Nom"),
            ]
        );
        let orders = &tables[1];
        assert_eq!(orders.indexes[0].name, PRIMARY);
        assert_eq!(orders.indexes[0].columns, ["id", "customer"]);
        assert_eq!(orders.indexes[1].name, "orders_doubled");
        assert_eq!(orders.indexes[1].columns, ["((total * 2))"]);
        assert_eq!(orders.indexes[2].name, "orders_total");
        assert_eq!(orders.indexes[2].columns, ["total"]);
        assert_eq!(orders.foreign_keys.len(), 1);
        assert_eq!(orders.foreign_keys[0].columns, ["customer"]);
        assert_eq!(orders.foreign_keys[0].referenced_table, "customers");
        assert_eq!(orders.foreign_keys[0].referenced_columns, ["id"]);
    }
}
