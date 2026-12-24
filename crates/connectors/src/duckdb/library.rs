//! Tests of the lists of the DuckDB dialect (`crates/dialects`) against the
//! library Prisme ships: its keywords, its pragma functions, its settings
//! and its functions. A new version of DuckDB that changes one of them fails
//! here, and its list is reviewed (`docs/roadmaps/DUCKDB.md`, decision 29).

use std::collections::{BTreeMap, BTreeSet};

use duckdb_neo::connection::Connection;
use duckdb_neo::environment::{Environment, StorageLocation};
use prisme_dialects::Dialect;
use prisme_dialects::duckdb::functions::library_functions;
use prisme_dialects::duckdb::pragmas::{library_pragmas, security_settings};
use prisme_dialects::keywords::keywords;

use super::values::texts;

/// A connection on a database in memory.
fn connection() -> Connection {
    Environment::new()
        .unwrap()
        .open(StorageLocation::InMemory)
        .unwrap()
        .connect()
        .unwrap()
}

/// First column of the rows of `sql`, all of them text.
fn column(connection: &Connection, sql: &str) -> BTreeSet<String> {
    texts(connection, sql, &[])
        .unwrap()
        .into_iter()
        .map(|row| row[0].clone().unwrap())
        .collect()
}

#[test]
fn keywords_are_those_of_the_library() {
    let connection = connection();
    let mut library: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in texts(
        &connection,
        "SELECT upper(keyword_name), keyword_category FROM duckdb_keywords()",
        &[],
    )
    .unwrap()
    {
        library
            .entry(row[0].clone().unwrap())
            .or_default()
            .insert(row[1].clone().unwrap());
    }
    let all: BTreeSet<String> = library.keys().cloned().collect();
    let reserved_category: BTreeSet<String> = library
        .iter()
        .filter(|(_, categories)| categories.contains("reserved"))
        .map(|(word, _)| word.clone())
        .collect();
    let file = keywords(Dialect::Duckdb, None);
    let of = |words: &[String]| words.iter().cloned().collect::<BTreeSet<String>>();
    let values = &of(&file.literals) & &all;
    let types = &of(&file.types) & &all;
    // A reserved word is one of the category `reserved`, values apart.
    assert_eq!(of(&file.reserved), &reserved_category - &values);
    // Any other keyword, unless it names a type or a value.
    assert_eq!(
        of(&file.keywords),
        &(&(&all - &reserved_category) - &types) - &values
    );
    // Every type of the file is a type of the library.
    let library_types = column(
        &connection,
        "SELECT DISTINCT upper(type_name) FROM duckdb_types()",
    );
    let unknown = &of(&file.types) - &library_types;
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn pragmas_are_those_of_the_library() {
    let library = column(
        &connection(),
        "SELECT DISTINCT function_name FROM duckdb_functions() WHERE function_type = 'pragma'",
    );
    let listed: BTreeSet<String> = library_pragmas().into_iter().map(str::to_string).collect();
    assert_eq!(listed, library);
    assert_eq!(
        listed.len(),
        library_pragmas().len(),
        "a pragma in two lists"
    );
}

#[test]
fn security_settings_are_settings_of_the_library() {
    let connection = connection();
    for setting in security_settings() {
        assert!(
            texts(&connection, "SELECT current_setting(?)", &[setting]).is_ok(),
            "{setting}"
        );
    }
}

#[test]
fn functions_are_functions_of_the_library() {
    let library = column(
        &connection(),
        "SELECT DISTINCT function_name FROM duckdb_functions()",
    );
    let unknown: Vec<&str> = library_functions()
        .filter(|name| !library.contains(*name))
        .collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}
