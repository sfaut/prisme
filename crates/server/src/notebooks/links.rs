//! Links between the cells of a notebook (`docs/roadmaps/NOTEBOOK.md`,
//! decisions 25 and 26): a cell whose source is the notebook reads the results
//! of the others by their names, found in its SQL (`prisme_dialects::relations`),
//! and a chart cell that of the cell its text names.
//!
//! | Method and path                 | Role                                    |
//! |---------------------------------|-----------------------------------------|
//! | `GET /api/notebooks/{id}/links` | What each cell of the notebook reads.   |
//!
//! They tell which run is out of date, and in which order the notebook runs.
//! A run is refused, before anything starts, when its text would change the
//! result of a cell, or when the cell reads itself through others.

use std::collections::{HashMap, HashSet};

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use prisme_connectors::api::Engine;
use prisme_connectors::flavor::Flavor;
use prisme_dialects::Dialect;
use prisme_dialects::classify::{StatementKind, WriteKind, classify};
use prisme_dialects::relations::{Relations, TablePath, relations};
use prisme_splitter::split;
use rusqlite::{Connection, params};
use serde::Serialize;
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::documents::DocumentsError;
use crate::error_detail::ErrorDetail;
use crate::notebooks::files::FLAVOR;

/// Schema of the results in the file of a notebook.
const RESULTS: &str = "results";

/// Schema of the file that Prisme keeps for itself.
const PRISME: &str = "prisme";

/// What a cell reads.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct CellLinks {
    /// The cell.
    pub cell_id: i64,
    /// Cells whose results it reads, in their order in the notebook.
    pub reads: Vec<i64>,
    /// Does it write out of the notebook: in the database of its connection,
    /// or, for a cell on the notebook, in a file or in a database it attaches?
    pub writes: bool,
}

/// SQL cell, for its links.
struct LinkedCell {
    /// Its id.
    id: i64,
    /// Its name.
    name: String,
    /// Its text.
    text: String,
    /// Dialect of its connection, that of its last session; `None` for a cell
    /// that runs on the notebook.
    dialect: Option<Dialect>,
}

impl LinkedCell {
    /// Tables that it reads, none on a connection, whose server knows no cell.
    fn read(&self) -> Vec<TablePath> {
        match self.dialect {
            Some(_) => Vec::new(),
            None => tables_of(&self.text).read,
        }
    }

    /// Does it write out of the notebook?
    fn writes(&self) -> bool {
        let dialect = self.dialect.unwrap_or(FLAVOR.dialect());
        split(&self.text, dialect.lexical_rules())
            .iter()
            .any(|statement| match classify(&statement.sql, dialect) {
                StatementKind::Write(kinds) => {
                    self.dialect.is_some()
                        || kinds.contains(&WriteKind::Attach)
                        || kinds.contains(&WriteKind::FileWrite)
                }
                StatementKind::Forbidden => true,
                _ => false,
            })
    }
}

/// Tables that the statements of `text` read and change, in the dialect of the
/// file of a notebook.
fn tables_of(text: &str) -> Relations {
    let mut found = Relations::default();
    for statement in split(text, FLAVOR.dialect().lexical_rules()) {
        let tables = relations(&statement.sql, FLAVOR.dialect());
        found.read.extend(tables.read);
        found.written.extend(tables.written);
    }
    found
}

/// Name of the cell that a table named `path` designates, if one has it: its
/// name alone, or in the schema of the results.
fn cell_name(path: &[String]) -> Option<&str> {
    match path {
        [name] => Some(name),
        [.., schema, name] if schema.eq_ignore_ascii_case(RESULTS) => Some(name),
        _ => None,
    }
}

/// Cells that draw a chart, by their id, with the name of the cell each one
/// draws, those of the notebook `id`, in order.
fn charts(db: &Connection, id: i64) -> Result<Vec<(i64, String)>, DocumentsError> {
    Ok(db
        .prepare(
            "SELECT id, text FROM notebook_cells
             WHERE notebook_id = ?1 AND kind = 'chart' ORDER BY position, id",
        )?
        .query_map(params![id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// SQL cells of the notebook `id`, in order.
fn linked_cells(db: &Connection, id: i64) -> Result<Vec<LinkedCell>, DocumentsError> {
    let cells = db
        .prepare(
            "SELECT cells.id, cells.name, text, source, engine, flavor
             FROM notebook_cells AS cells
             JOIN notebook_sql_cells AS sql_cells USING (id)
             LEFT JOIN connections ON connections.id = sql_cells.connection_id
             LEFT JOIN connection_probes AS probes
                 ON probes.connection_id = sql_cells.connection_id
             WHERE notebook_id = ?1 ORDER BY position, cells.id",
        )?
        .query_map(params![id], |row| {
            let source: String = row.get(3)?;
            let engine: Option<String> = row.get(4)?;
            let flavor: Option<String> = row.get(5)?;
            let of_flavor = flavor.and_then(|key| Flavor::from_key(&key));
            let of_engine = engine.and_then(|key| Engine::from_key(&key));
            let dialect = of_flavor
                .map(Flavor::dialect)
                .or(of_engine.map(Engine::dialect))
                // A cell without a connection yet does not run.
                .unwrap_or(Dialect::MySql);
            Ok(LinkedCell {
                id: row.get(0)?,
                name: row.get(1)?,
                text: row.get(2)?,
                dialect: (source == "connection").then_some(dialect),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(cells)
}

/// Cells among `cells` that the tables `read` designate.
fn designated(cells: &[LinkedCell], read: &[TablePath]) -> Vec<i64> {
    let names: HashSet<String> = read
        .iter()
        .filter_map(|path| cell_name(path))
        .map(str::to_lowercase)
        .collect();
    cells
        .iter()
        .filter(|cell| names.contains(&cell.name.to_lowercase()))
        .map(|cell| cell.id)
        .collect()
}

/// What each cell of the notebook `id` reads, the SQL cells then the charts.
fn links(db: &Connection, id: i64) -> Result<Vec<CellLinks>, DocumentsError> {
    let cells = linked_cells(db, id)?;
    let of_sql = cells.iter().map(|cell| CellLinks {
        cell_id: cell.id,
        reads: designated(&cells, &cell.read()),
        writes: cell.writes(),
    });
    let drawn = charts(db, id)?;
    let of_charts = drawn.into_iter().map(|(cell_id, name)| CellLinks {
        cell_id,
        reads: designated(&cells, &[vec![name]]),
        writes: false,
    });
    Ok(of_sql.chain(of_charts).collect())
}

/// Cells of the notebook `id` that `text` reads, when it runs on the results.
pub(super) fn read_by(db: &Connection, id: i64, text: &str) -> Result<Vec<i64>, DocumentsError> {
    Ok(designated(&linked_cells(db, id)?, &tables_of(text).read))
}

/// Why the cell `cell_id` cannot run `text` on the results of its notebook: it would change that of a cell, or it reads itself, through the
/// cells named from it to it.
pub(crate) fn refusal(
    db: &Connection,
    cell_id: i64,
    text: &str,
) -> Result<Option<ErrorDetail>, DocumentsError> {
    let id = db.query_row(
        "SELECT notebook_id FROM notebook_cells WHERE id = ?1",
        params![cell_id],
        |row| row.get(0),
    )?;
    let mut cells = linked_cells(db, id)?;
    let of_prisme = |name: &str| {
        [RESULTS, PRISME]
            .iter()
            .any(|kept| kept.eq_ignore_ascii_case(name))
    };
    let of_cell = |name: &str| {
        let is = |cell: &LinkedCell| cell.name.to_lowercase() == name.to_lowercase();
        cells.iter().any(is)
    };
    let changed = tables_of(text)
        .written
        .into_iter()
        .find(|path| match path.as_slice() {
            [name] => of_prisme(name) || of_cell(name),
            [schemas @ .., _] => schemas.iter().any(|schema| of_prisme(schema)),
            [] => false,
        });
    if let Some(path) = changed {
        let name = path.join(".");
        return Ok(Some(ErrorDetail::ResultProtected { name }));
    }
    // The text that runs may not be saved yet.
    if let Some(cell) = cells.iter_mut().find(|cell| cell.id == cell_id) {
        cell.text = text.to_string();
        cell.dialect = None;
    }
    Ok(cycle(&cells, cell_id).map(|cells| ErrorDetail::CellCycle { cells }))
}

/// Names of the cells from `start` back to it, each reading the next one;
/// `None` if it does not read itself.
fn cycle(cells: &[LinkedCell], start: i64) -> Option<Vec<String>> {
    let reads: HashMap<i64, Vec<i64>> = cells
        .iter()
        .map(|cell| (cell.id, designated(cells, &cell.read())))
        .collect();
    let name = |id: i64| {
        let cell = cells.iter().find(|cell| cell.id == id);
        cell.map_or_else(String::new, |cell| cell.name.clone())
    };
    let mut seen = HashSet::new();
    let mut paths = vec![vec![start]];
    while let Some(path) = paths.pop() {
        for next in path
            .last()
            .and_then(|last| reads.get(last))
            .into_iter()
            .flatten()
        {
            let longer: Vec<i64> = path.iter().copied().chain([*next]).collect();
            if *next == start {
                return Some(longer.into_iter().map(name).collect());
            }
            if seen.insert(*next) {
                paths.push(longer);
            }
        }
    }
    None
}

/// Routes of the links.
pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/api/notebooks/{id}/links", get(list_links))
}

/// `GET /api/notebooks/{id}/links`: what each cell of the notebook reads.
async fn list_links(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Vec<CellLinks>>, ApiError> {
    state
        .with_db(move |db, _| {
            if !super::cells::is_open(db, user.id, id)? {
                return Ok(None);
            }
            links(db, id).map(Some)
        })
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells of the given names, each with its text on the notebook, `None` on
    /// a connection; their ids follow their ranks, from 1.
    fn cells(texts: &[(&str, Option<&str>)]) -> Vec<LinkedCell> {
        (1..)
            .zip(texts)
            .map(|(id, (name, text))| LinkedCell {
                id,
                name: (*name).to_string(),
                text: text.unwrap_or_default().to_string(),
                dialect: text.is_none().then_some(Dialect::MySql),
            })
            .collect()
    }

    #[test]
    fn finds_the_cells_read_by_their_names() {
        let cells = cells(&[("clients", None), ("Ventes 2026", None), ("autre", None)]);
        let read = |text| designated(&cells, &tables_of(text).read);
        assert_eq!(read("SELECT * FROM CLIENTS, clients"), [1]);
        assert_eq!(
            read("SELECT 1; SELECT * FROM results.clients JOIN \"ventes 2026\" USING (id)"),
            [1, 2]
        );
        // A table of the user has its schema.
        assert_eq!(read("SELECT * FROM main.clients"), Vec::<i64>::new());
    }

    #[test]
    fn a_chart_reads_the_cell_that_its_text_names() {
        let db = crate::store::open_in_memory();
        db.execute_batch(
            "INSERT INTO users (id, email) VALUES (1, 'test@example.com');
             INSERT INTO documents (id, user_id, name) VALUES (1, 1, 'Ventes');
             INSERT INTO notebooks (id) VALUES (1);
             INSERT INTO notebook_cells (id, notebook_id, position, kind, name, text) VALUES
                 (1, 1, 0, 'chart', 'courbe', 'VENTES'), (2, 1, 1, 'sql', 'ventes', ''),
                 (3, 1, 2, 'sql', 'lecture', 'SELECT * FROM courbe'),
                 (4, 1, 3, 'chart', 'vide', '');
             INSERT INTO notebook_sql_cells (id, source) VALUES (2, 'notebook'), (3, 'notebook');",
        )
        .unwrap();
        let read: Vec<_> = links(&db, 1)
            .unwrap()
            .into_iter()
            .map(|link| (link.cell_id, link.reads))
            .collect();
        // A chart has no result to read.
        assert_eq!(read, [(2, vec![]), (3, vec![]), (1, vec![2]), (4, vec![])]);
    }

    #[test]
    fn tells_the_cells_that_write_out_of_the_notebook() {
        let writes = |text: &str, dialect| {
            let cell = LinkedCell {
                id: 1,
                name: String::new(),
                text: text.to_string(),
                dialect,
            };
            cell.writes()
        };
        let mysql = Some(Dialect::MySql);
        assert!(writes("SELECT 1; DELETE FROM t", mysql));
        assert!(!writes("SET @a = 1; SELECT 1", mysql));
        assert!(!writes("CREATE TABLE t AS SELECT 1", None));
        assert!(writes("COPY t TO 'x.csv'", None));
    }

    #[test]
    fn finds_a_cycle_through_the_cells_read() {
        let book = [
            ("a", Some("SELECT * FROM c")),
            ("b", Some("SELECT * FROM a")),
            ("c", Some("SELECT * FROM b, d")),
            ("d", None),
            ("e", Some("SELECT * FROM e")),
        ];
        let cells = cells(&book);
        assert_eq!(cycle(&cells, 1).unwrap(), ["a", "c", "b", "a"]);
        assert_eq!(cycle(&cells, 5).unwrap(), ["e", "e"]);
        assert_eq!(cycle(&cells, 4), None);
    }
}
