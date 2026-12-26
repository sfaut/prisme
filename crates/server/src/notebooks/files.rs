//! Files of the notebooks (`docs/roadmaps/NOTEBOOK.md`, decisions 8, 11, 12,
//! 14 and 40): one DuckDB database per notebook, in the folder `notebooks` of
//! the data, named `<name of the notebook> (§<id>).duckdb`.
//!
//! The name is there to be read; the id alone finds the file. A file is
//! created by the first result of its notebook, opened by the first need of
//! it, and closed with its notebook: it then takes the name of the notebook,
//! if this one changed.
//!
//! The internal database is written first, so that a cut leaves at worst a
//! useless table or file, or a replacement to finish. Both are put back in
//! agreement when the file opens (`reconcile`) and when Prisme starts
//! (`bring_up_to_date`), which also migrates every file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use prisme_connectors::api::ConnectorError;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::results::{ResultFile, ResultFileError};
use rusqlite::{Connection, OptionalExtension, params};

use super::runs::RunOutcome;
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::documents::DocumentsError;

/// Engine of the files: the one place that names it for the rest of the server
/// and, through `GET /api/engines`, for the interface.
pub(crate) const FLAVOR: Flavor = Flavor::Duckdb;

/// Folder of the files, in the data folder.
pub(crate) const FOLDER: &str = "notebooks";

/// Extension of the files.
const EXTENSION: &str = "duckdb";

/// Migrations of the files, in order. A published migration is never
/// modified again: any change goes through a new one at the end of the list.
pub(crate) const MIGRATIONS: [&str; 1] =
    [include_str!("../../migrations/notebooks/0001_results.sql")];

/// Tries of a rename or a deletion of a file whose last session is closing.
const CLOSING_TRIES: u32 = 20;

/// Wait between two of these tries.
const CLOSING_WAIT: Duration = Duration::from_millis(250);

/// Error of the file of a notebook.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FileError {
    /// Two files bear the id of the notebook.
    #[error("several files for one notebook: {}", .0.join(", "))]
    Several(Vec<String>),
    /// The folder or the file cannot be read or changed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The file does not open.
    #[error(transparent)]
    File(#[from] ResultFileError),
}

/// Files of the notebooks, those open included.
pub(crate) struct NotebookFiles {
    /// Folder of the files, created with the first one.
    folder: PathBuf,
    /// Place of each notebook: its file when it is open. The lock of a place
    /// is held while its file opens, without holding back the others.
    places: Mutex<HashMap<i64, Place>>,
}

/// File of a notebook, `None` while it is closed.
type Place = Arc<Mutex<Option<ResultFile>>>;

/// Run the tables of a file are compared with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct KnownRun {
    /// Its number.
    id: i64,
    /// Present name of its cell.
    cell: String,
    /// How it ended.
    outcome: RunOutcome,
}

/// Name of the file of the notebook `id`, named `name`.
fn file_name(id: i64, name: &str) -> String {
    format!("{name} (§{id}).{EXTENSION}")
}

/// Id of the notebook of the file `name`, `None` for another file.
fn notebook_of(name: &str) -> Option<i64> {
    let stem = name.strip_suffix(EXTENSION)?.strip_suffix(").")?;
    let (_, id) = stem.rsplit_once(" (§")?;
    id.parse().ok().filter(|id| *id > 0)
}

/// `path` followed by `suffix`: what DuckDB writes beside a file.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Deletes the file `path` and what DuckDB may have left beside it.
fn delete(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)?;
    let journal = beside(path, ".wal");
    if journal.exists() {
        std::fs::remove_file(journal)?;
    }
    let temporary = beside(path, ".tmp");
    if temporary.exists() {
        std::fs::remove_dir_all(temporary)?;
    }
    Ok(())
}

impl NotebookFiles {
    /// Files of the folder `folder`.
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            places: Mutex::default(),
        }
    }

    /// Files of the folder, by notebook.
    fn listed(&self) -> std::io::Result<HashMap<i64, Vec<PathBuf>>> {
        let mut files: HashMap<i64, Vec<PathBuf>> = HashMap::new();
        let entries = match std::fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(files),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            if let Some(id) = entry.file_name().to_str().and_then(notebook_of) {
                files.entry(id).or_default().push(entry.path());
            }
        }
        Ok(files)
    }

    /// File of the notebook `id`, `None` as long as it has none.
    fn find(&self, id: i64) -> Result<Option<PathBuf>, FileError> {
        let mut files = self.listed()?.remove(&id).unwrap_or_default();
        if files.len() > 1 {
            files.sort();
            return Err(FileError::Several(
                files
                    .iter()
                    .filter_map(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .collect(),
            ));
        }
        Ok(files.pop())
    }

    /// Place of the notebook `id`.
    fn place(&self, id: i64) -> Place {
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(places.entry(id).or_default())
    }

    /// The open file of the notebook `id`, opened if it is closed, then
    /// migrated and put in agreement with `runs`. Without a file, creates it
    /// under `name` when one is given, else gives `None`.
    fn open(
        &self,
        id: i64,
        name: Option<&str>,
        runs: &[KnownRun],
    ) -> Result<Option<ResultFile>, FileError> {
        let place = self.place(id);
        let mut open = place.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(file) = open.as_ref() {
            return Ok(Some(file.clone()));
        }
        let path = match (self.find(id)?, name) {
            (Some(path), _) => path,
            (None, Some(name)) => {
                std::fs::create_dir_all(&self.folder)?;
                self.folder.join(file_name(id, name))
            }
            (None, None) => return Ok(None),
        };
        let file = ResultFile::open(&path, &MIGRATIONS)?;
        reconcile(&file, runs).map_err(ResultFileError::from)?;
        *open = Some(file.clone());
        Ok(Some(file))
    }

    /// Puts the file of the notebook `id` in agreement with `runs`, if it has
    /// one, after a change of its cells or of their runs. The lock of its
    /// place keeps two changes from crossing.
    fn agree(&self, id: i64, runs: &[KnownRun]) -> Result<(), FileError> {
        let Some(file) = self.open(id, None, runs)? else {
            return Ok(());
        };
        let place = self.place(id);
        let _held = place.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(reconcile(&file, runs).map_err(ResultFileError::from)?)
    }

    /// Lets go of the file of the notebook `id`: it closes with the last
    /// session that holds it.
    fn release(&self, id: i64) {
        *self
            .place(id)
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Gives the closed file of the notebook `id` the name `name`. A journal
    /// beside the file means that it is still open, or was cut: its file
    /// keeps its name until it opens again.
    fn rename(&self, id: i64, name: &str) -> Result<(), FileError> {
        let place = self.place(id);
        let open = place.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(path) = self.find(id)?.filter(|_| open.is_none()) else {
            return Ok(());
        };
        let wanted = self.folder.join(file_name(id, name));
        if path == wanted {
            return Ok(());
        }
        if beside(&path, ".wal").exists() {
            return Err(std::io::Error::other("the file is still open").into());
        }
        Ok(std::fs::rename(path, wanted)?)
    }

    /// Deletes the files of the notebook `id`.
    fn delete(&self, id: i64) -> Result<(), FileError> {
        self.release(id);
        for path in self.listed()?.remove(&id).unwrap_or_default() {
            delete(&path)?;
        }
        Ok(())
    }
}

/// Puts the tables of `file` in agreement with `runs`, those of its notebook,
/// as the internal database is always written first: the table of a run that
/// succeeded takes the place of the former one, a table without its run or
/// of a failed one goes, and one whose cell was renamed follows it. The table
/// of a stopped run stays, as the page shows it, and that of a run going on
/// is left alone.
fn reconcile(file: &ResultFile, runs: &[KnownRun]) -> Result<(), ConnectorError> {
    let outcome = |run_id: i64| {
        runs.iter()
            .find(|run| run.id == run_id)
            .map(|run| run.outcome)
    };
    for (run_id, table) in file.tables()? {
        match outcome(run_id) {
            Some(RunOutcome::Success) if table.partial => file.replace(&table.cell)?,
            Some(RunOutcome::Error) if table.partial => file.discard(&table)?,
            _ => {}
        }
    }
    let (kept, orphans): (Vec<_>, Vec<_>) = file
        .tables()?
        .into_iter()
        .partition(|(run_id, _)| outcome(*run_id).is_some());
    for (_, table) in orphans {
        file.discard(&table)?;
    }
    for (run_id, table) in kept {
        let renamed = runs
            .iter()
            .find(|run| run.id == run_id && run.cell != table.cell)
            .filter(|run| run.outcome != RunOutcome::Running);
        if let Some(run) = renamed {
            file.rename(&table, &run.cell)?;
        }
    }
    Ok(())
}

/// Name of the notebook `id`, and its runs, `None` if it does not exist.
fn notebook(db: &Connection, id: i64) -> Result<Option<(String, Vec<KnownRun>)>, DocumentsError> {
    let name = db
        .query_row(
            "SELECT name FROM documents JOIN notebooks USING (id) WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(name) = name else {
        return Ok(None);
    };
    let runs = db
        .prepare(
            "SELECT runs.id, cells.name, runs.outcome
             FROM notebook_runs AS runs JOIN notebook_cells AS cells ON cells.id = runs.cell_id
             WHERE cells.notebook_id = ?1 ORDER BY runs.id",
        )?
        .query_map(params![id], |row| {
            Ok(KnownRun {
                id: row.get(0)?,
                cell: row.get(1)?,
                outcome: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Some((name, runs)))
}

/// Runs `task`, which works on files, outside the threads of `tokio`.
pub(crate) async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, FileError> + Send + 'static,
) -> Result<T, FileError> {
    match tokio::task::spawn_blocking(task).await {
        Ok(done) => done,
        Err(error) => Err(std::io::Error::other(error).into()),
    }
}

/// The open file of the notebook `id`, opened if needed; without a file,
/// created if `create`, else `None`.
///
/// # Errors
///
/// `NotFound` if the notebook does not exist; the detail of the failure if
/// the file does not open.
pub(crate) async fn open(
    state: &AppState,
    id: i64,
    create: bool,
) -> Result<Option<ResultFile>, ApiError> {
    let (name, runs) = state
        .with_db(move |db, _| notebook(db, id))
        .await?
        .ok_or(ApiError::NotFound)?;
    let files = Arc::clone(&state.notebooks);
    blocking(move || files.open(id, create.then_some(name.as_str()), &runs))
        .await
        .map_err(|error| {
            tracing::error!("file of notebook {id}: {error}");
            error.into()
        })
}

/// Puts the file of the notebook `id` in agreement with its cells and their
/// runs, which just changed in the internal database. A failure is logged:
/// the next change, or the next opening of the file, tries again.
pub(crate) async fn agree(state: &AppState, id: i64) {
    let Ok(Some((_, runs))) = state.with_db(move |db, _| notebook(db, id)).await else {
        return;
    };
    let files = Arc::clone(&state.notebooks);
    if let Err(error) = blocking(move || files.agree(id, &runs)).await {
        tracing::error!("file of notebook {id}: {error}");
    }
}

/// Closes the file of the notebook `id`, closed or deleted: the file then
/// takes the name of the notebook, or goes away with it. Its last session may
/// still be closing: tried again for a few seconds, then at the next start.
pub(crate) fn close(state: &AppState, id: i64) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut failure = None;
        for _ in 0..CLOSING_TRIES {
            let files = Arc::clone(&state.notebooks);
            // Read at each try: the notebook may have been opened again.
            let read = state.with_db(move |db, _| {
                let open: Option<bool> = db
                    .query_row(
                        "SELECT closed_at = '' FROM documents WHERE id = ?1",
                        params![id],
                        |row| row.get(0),
                    )
                    .optional()?;
                Ok::<_, DocumentsError>((open, notebook(db, id)?))
            });
            let Ok((open, notebook)) = read.await else {
                return;
            };
            if open == Some(true) {
                return;
            }
            let done = blocking(move || {
                files.release(id);
                match notebook {
                    Some((name, _)) => files.rename(id, &name),
                    None => files.delete(id),
                }
            });
            match done.await {
                Ok(()) => return,
                Err(error) => failure = Some(error),
            }
            tokio::time::sleep(CLOSING_WAIT).await;
        }
        if let Some(error) = failure {
            tracing::warn!("file of notebook {id} left as it is until the next start: {error}");
        }
    });
}

/// Brings every file up to date, one by one: deletes those whose notebook no
/// longer exists, migrates and cleans the others, and gives them the name of
/// their notebook. A failure names the notebook, and the others go on: the
/// next start tries again.
pub(crate) async fn bring_up_to_date(state: AppState) {
    let files = Arc::clone(&state.notebooks);
    let listed = match blocking(move || Ok(files.listed()?)).await {
        Ok(listed) => listed,
        Err(error) => {
            tracing::error!("folder of the notebooks: {error}");
            return;
        }
    };
    let mut ids: Vec<i64> = listed.into_keys().collect();
    ids.sort_unstable();
    for id in ids {
        let read = state.with_db(move |db, _| {
            let opened: Option<bool> = db
                .query_row(
                    "SELECT closed_at = '' FROM documents WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            Ok::<_, DocumentsError>((opened == Some(true), notebook(db, id)?))
        });
        let Ok((opened, notebook)) = read.await else {
            continue;
        };
        let name = notebook.as_ref().map(|(name, _)| name.clone());
        let files = Arc::clone(&state.notebooks);
        let done = blocking(move || {
            let Some((name, runs)) = notebook else {
                return files.delete(id);
            };
            files.open(id, None, &runs)?;
            if opened {
                return Ok(());
            }
            files.release(id);
            files.rename(id, &name)
        });
        if let Err(error) = done.await {
            let name = name.map_or("deleted".to_string(), |name| format!("“{name}”"));
            tracing::error!("file of notebook {id} ({name}): {error}");
        }
    }
}

#[cfg(test)]
mod tests;
