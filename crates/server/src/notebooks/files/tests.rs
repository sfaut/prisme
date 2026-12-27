use std::path::PathBuf;

use prisme_connectors::api::Engine;
use prisme_connectors::columns::{ColumnTypeInfo, TypeFamily};
use prisme_connectors::results::{ResultColumn, ResultTable};

use super::*;

/// Folder of a test, deleted with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("prisme-notebooks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// Names of the files, sorted.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(id: i64, cell: &str, outcome: RunOutcome) -> KnownRun {
    KnownRun {
        id,
        cell: cell.to_string(),
        outcome,
    }
}

/// Fills the table of the run `id` of `cell` with one row.
fn fill(file: &ResultFile, cell: &str, id: i64) {
    let column = ResultColumn {
        name: "id".to_string(),
        type_info: ColumnTypeInfo {
            family: TypeFamily::Integer,
            name: "INT".to_string(),
            origin: None,
        },
    };
    file.write(cell, id, Engine::Mysql, &[column])
        .unwrap()
        .write(&[vec![Some(id.to_string())]])
        .unwrap();
}

#[test]
fn reads_the_notebook_of_a_file_in_its_name() {
    let name = "Ventes (§7) 2026";
    assert_eq!(file_name(42, name), "Ventes (§7) 2026 (§42).duckdb");
    assert_eq!(notebook_of(&file_name(42, name)), Some(42));
    for other in [
        "a.duckdb",
        "a (§42).db",
        "a (§x).duckdb",
        "a (§0).duckdb",
        "a§42.duckdb",
    ] {
        assert_eq!(notebook_of(other), None, "{other}");
    }
}

#[test]
fn creates_renames_and_deletes_the_file_of_a_notebook() {
    let folder = Folder::new("life");
    let files = NotebookFiles::new(folder.0.clone());
    assert!(files.open(42, None, &[]).unwrap().is_none());
    assert!(!folder.0.exists());

    // The file closes at the end of each block: without DuckDB, its type has nothing to drop.
    {
        let file = files.open(42, Some("Ventes 2026"), &[]).unwrap().unwrap();
        fill(&file, "clients", 1);
        files.rename(42, "Achats").unwrap();
    }
    assert!(
        folder
            .names()
            .contains(&"Ventes 2026 (§42).duckdb".to_string())
    );

    files.release(42);
    files.rename(42, "Achats").unwrap();
    assert_eq!(folder.names(), ["Achats (§42).duckdb"]);
    {
        let runs = [run(1, "clients", RunOutcome::Success)];
        let file = files.open(42, Some("Ignored"), &runs).unwrap().unwrap();
        assert_eq!(file.tables().unwrap(), [(1, ResultTable::whole("clients"))]);
    }

    files.delete(42).unwrap();
    assert!(folder.names().is_empty());
}

#[test]
fn names_the_files_that_bear_the_same_id() {
    let folder = Folder::new("several");
    std::fs::create_dir_all(&folder.0).unwrap();
    for name in ["b", "a"] {
        std::fs::write(folder.0.join(file_name(42, name)), "").unwrap();
    }
    let files = NotebookFiles::new(folder.0.clone());
    let Err(FileError::Several(names)) = files.open(42, None, &[]) else {
        panic!("two files expected")
    };
    assert_eq!(names, ["a (§42).duckdb", "b (§42).duckdb"]);
}

#[test]
fn puts_the_tables_in_agreement_with_the_runs() {
    let folder = Folder::new("agree");
    let files = NotebookFiles::new(folder.0.clone());
    let file = files.open(1, Some("n"), &[]).unwrap().unwrap();
    for (cell, id) in [("replaced", 1), ("renamed", 2), ("orphan", 3)] {
        fill(&file, cell, id);
        file.replace(cell).unwrap();
    }
    for (cell, id) in [
        ("replaced", 4),
        ("failed", 5),
        ("stopped", 6),
        ("running", 7),
    ] {
        fill(&file, cell, id);
    }
    // The runs as they are once written first: 4 succeeded, 1 is gone.
    let runs = [
        run(2, "new name", RunOutcome::Success),
        run(4, "replaced", RunOutcome::Success),
        run(5, "failed", RunOutcome::Error),
        run(6, "stopped", RunOutcome::Stopped),
        run(7, "renamed while it runs", RunOutcome::Running),
    ];
    for _ in 0..2 {
        files.agree(1, &runs).unwrap();
        assert_eq!(
            file.tables().unwrap(),
            [
                (2, ResultTable::whole("new name")),
                (4, ResultTable::whole("replaced")),
                (7, ResultTable::partial("running")),
                (6, ResultTable::partial("stopped")),
            ]
        );
    }
}
