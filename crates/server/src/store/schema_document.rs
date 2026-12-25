//! `docs/reference/DATABASE-SCHEMA.md`, checked against the real schema of
//! the internal database (`docs/roadmaps/NOTEBOOK.md`, decision 7). The
//! document is written by hand, as the meaning of a column is not in the
//! database; everything the database knows is compared: tables, columns in
//! their order, types, keys, default values, and the relations of the diagram.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::Connection;

/// Columns of the tables, by table: for each one, the cells of its row in
/// the document, its content left out.
type Tables = BTreeMap<String, Vec<String>>;

/// Rows of a query of a single text column.
fn texts(db: &Connection, sql: &str) -> Vec<String> {
    db.prepare(sql)
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Default value of a column, as the document writes it.
fn default_text(value: &str) -> String {
    match value {
        "" => String::new(),
        "''" => "empty".to_string(),
        date if date.starts_with("strftime") => "`now`".to_string(),
        value => format!("`{value}`"),
    }
}

/// Tables of the database, and the relations of its foreign keys as Mermaid
/// writes them.
fn real_schema(db: &Connection) -> (Tables, BTreeSet<String>) {
    let mut tables = Tables::new();
    let mut relations = BTreeSet::new();
    for table in texts(
        db,
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
    ) {
        let mut statement = db
            .prepare(
                "SELECT columns.name, type, \"notnull\" = 0 AND pk = 0, ifnull(dflt_value, ''),
                        pk > 0, ifnull(keys.\"table\", ''), ifnull(on_delete, ''),
                        SUM(pk > 0) OVER () = 1
                 FROM pragma_table_info(?1) AS columns
                 LEFT JOIN pragma_foreign_key_list(?1) AS keys ON keys.\"from\" = columns.name
                 ORDER BY cid",
            )
            .unwrap();
        let columns = statement
            .query_map([&table], |row| {
                let name: String = row.get(0)?;
                let kind: String = row.get(1)?;
                let nullable: bool = row.get(2)?;
                let default: String = row.get(3)?;
                let primary: bool = row.get(4)?;
                let parent: String = row.get(5)?;
                let on_delete: String = row.get(6)?;
                let alone: bool = row.get(7)?;
                let mut keys = Vec::new();
                if primary {
                    keys.push("primary".to_string());
                }
                if !parent.is_empty() {
                    keys.push(format!("`{parent}`, `{on_delete}`"));
                    let from = if nullable { "|o" } else { "||" };
                    let to = if primary && alone { "o|" } else { "o{" };
                    relations.insert(format!("{parent} {from}--{to} {table} : {name}"));
                }
                let null = if nullable { " or `NULL`" } else { "" };
                Ok(format!(
                    "`{name}` | `{kind}`{null} | {} | {}",
                    keys.join("; "),
                    default_text(&default)
                ))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        tables.insert(table, columns);
    }
    (tables, relations)
}

/// Tables and relations of a section of the document. A column without
/// content fails: the document exists to tell it.
fn documented_schema(section: &str) -> (Tables, BTreeSet<String>) {
    let mut tables = Tables::new();
    let mut relations = BTreeSet::new();
    let mut table = String::new();
    for line in section.lines() {
        if let Some(name) = line.strip_prefix("#### ") {
            table = name.trim_matches('`').to_string();
            tables.insert(table.clone(), Vec::new());
        } else if line.starts_with("| `") {
            let row = line.trim_start_matches("| ").trim_end_matches(" |");
            let (cells, content) = row.rsplit_once(" | ").unwrap();
            assert!(!content.trim().is_empty(), "{table}, no content: {line}");
            tables.get_mut(&table).unwrap().push(cells.to_string());
        } else if line.contains("--o") {
            relations.insert(line.trim().to_string());
        }
    }
    (tables, relations)
}

#[test]
fn the_document_of_the_schema_follows_the_internal_database() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/DATABASE-SCHEMA.md");
    let document = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let section = document
        .split("\n## ")
        .find(|section| section.starts_with("Internal database (SQLite)"))
        .expect("section of the internal database");

    let (tables, relations) = documented_schema(section);
    let (real_tables, real_relations) = real_schema(&super::open_in_memory());

    let update = "docs/reference/DATABASE-SCHEMA.md differs from the internal database";
    assert_eq!(
        tables.keys().collect::<Vec<_>>(),
        real_tables.keys().collect::<Vec<_>>(),
        "{update}: tables"
    );
    for (table, columns) in &real_tables {
        assert_eq!(&tables[table], columns, "{update}: table {table}");
    }
    assert_eq!(relations, real_relations, "{update}: diagram");
}
