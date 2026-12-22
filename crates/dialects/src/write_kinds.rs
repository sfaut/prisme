//! Catalog of the statements under each write switch (`WriteKind`), read
//! from `crates/dialects/write_kinds.yaml`, embedded at compile time: the
//! statement as the settings show it, a query of it, the dialects that have
//! it, and the switches it needs. The settings of the interface build the
//! tooltip of each switch from it (`GET /api/write-kinds`), and the drivers
//! declare the switches of their engine from it
//! (`Capabilities::write_kinds`), so that a statement, its switches and its
//! engines are written once. The test of this module checks each query
//! against the classification (`classify.rs`). The format is described at
//! the top of the file.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::Dialect;
use crate::classify::WriteKind;

/// A statement under one write switch or more.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindStatement {
    /// Statement, as the settings show it (`COPY … FROM`).
    pub statement: String,
    /// Query of the statement, classified by the test of this module.
    pub example: String,
    /// Dialects that have the statement.
    pub dialects: Vec<Dialect>,
    /// Switches the statement needs, all of them.
    pub kinds: Vec<WriteKind>,
    /// Is the statement named by the title of its switch already?
    #[serde(default)]
    pub title: bool,
    /// Context of an entry whose classification is not obvious.
    #[serde(default)]
    pub comment: String,
}

/// The statements of the catalog, in the order of the file.
///
/// # Panics
///
/// When the file does not read, which its test catches.
pub fn catalog() -> &'static [KindStatement] {
    static CATALOG: OnceLock<Vec<KindStatement>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        yaml_serde::from_str(include_str!("../write_kinds.yaml"))
            .expect("unreadable write_kinds.yaml")
    })
}

/// Switches that a statement of `dialects` needs, in the order of
/// `WriteKind::ALL`: those of an engine, from its dialects.
pub fn kinds_of(dialects: &[Dialect]) -> Vec<WriteKind> {
    let kinds: BTreeSet<WriteKind> = catalog()
        .iter()
        .filter(|entry| {
            entry
                .dialects
                .iter()
                .any(|dialect| dialects.contains(dialect))
        })
        .flat_map(|entry| entry.kinds.iter().copied())
        .collect();
    WriteKind::ALL
        .into_iter()
        .filter(|kind| kinds.contains(kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::{StatementKind, classify_with};

    #[test]
    fn catalog_matches_the_classification() {
        let mut wrong = Vec::new();
        for entry in catalog() {
            let expected = StatementKind::Write(entry.kinds.iter().copied().collect());
            for &dialect in &entry.dialects {
                let kind = classify_with(&entry.example, dialect, &|table| table.name == "tmp");
                if kind != expected {
                    wrong.push(format!("{dialect:?}: {} gives {kind:?}", entry.example));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_switch_has_its_statements() {
        let kinds = kinds_of(&[
            Dialect::MySql,
            Dialect::MariaDb,
            Dialect::Postgresql,
            Dialect::Sqlite,
            Dialect::Duckdb,
            Dialect::Clickhouse,
        ]);
        assert_eq!(kinds, WriteKind::ALL);
    }
}
