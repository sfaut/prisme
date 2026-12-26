//! File of the results of a notebook (`docs/roadmaps/NOTEBOOK.md`, decisions
//! 8 to 14 and 40): a DuckDB database that holds one table per cell, in the
//! schema `results`, under the name of the cell.
//!
//! A run fills a table of its own, `clients (partial)`, while the other
//! cells read `clients` (`writer`). It then replaces it, in one transaction
//! (`ResultFile::replace`), or goes away (`ResultFile::discard`). The table
//! `prisme.result_tables` tells the run each table comes from: it changes in
//! the same transaction as the tables, so that a process killed at any time
//! leaves both in agreement.
//!
//! The columns take the types of DuckDB, so that the SQL of the other cells
//! computes on them, and give back the texts of their engine
//! (`conversion`).
//!
//! The file holds its version, `prisme.schema_version`; the caller gives the
//! migrations. The instance is that of the registry (`instances`): a session
//! of the notebook opened on the same file shares it.

mod conversion;
mod writer;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use duckdb_neo::Parameters;
use duckdb_neo::connection::Connection;

use self::conversion::{Conversion, VARCHAR};
pub use self::writer::ResultWriter;
use super::databases::open_instance;
use super::instances::{self, Shared};
use super::values::{text, texts};
use crate::api::{
    ConnectorError, Engine, FileDatabase, FilesAccess, FilesSettings, OpenOptions, Settings, Target,
};
use crate::columns::Cell;
use crate::location::{Local, Location, Remote, RemoteLimits, Scheme};
use crate::quoting::{literal, quoted_name};
use crate::results::{ResultColumn, ResultFileError, ResultTable};

/// Name of the database of a notebook in its instance, whatever the name of
/// its file.
const DATABASE: &str = "notebook";

impl From<duckdb_neo::error::Error> for ResultFileError {
    fn from(error: duckdb_neo::error::Error) -> Self {
        Self::Engine(error.into())
    }
}

/// End of the name of the table a run fills.
const PARTIAL: &str = " (partial)";

/// The open file of a notebook. Its instance closes with the last value
/// that holds it.
#[derive(Clone)]
pub struct ResultFile {
    /// Instance of the file.
    instance: Arc<Shared>,
    /// Its path.
    path: PathBuf,
}

impl ResultFile {
    /// Opens the file `path`, created if it does not exist, and brings it to
    /// the version of `migrations`, each a script run in its transaction.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB cannot open the file, if a migration fails, which
    /// leaves the version before it whole, if the file is newer than
    /// `migrations`, or if Prisme did not write it.
    pub fn open(path: &Path, migrations: &[&str]) -> Result<Self, ResultFileError> {
        let local = Local::File {
            path: path.to_path_buf(),
            read_only: false,
        };
        // The key of a file is its path once resolved: an absent file has
        // none, but its folder has one.
        let resolved = match (path.parent().map(Path::canonicalize), path.file_name()) {
            (Some(Ok(folder)), Some(file)) => folder.join(file),
            _ => path.to_path_buf(),
        };
        let key = format!("file:{}", resolved.display());
        let (instance, connection) = instances::connect(&key, false, |environment| {
            open_instance(
                environment,
                &local,
                DATABASE,
                false,
                &FilesAccess::default(),
            )
        })?;
        migrate(&connection, migrations)?;
        Ok(Self {
            instance,
            path: path.to_path_buf(),
        })
    }

    /// Source of the sessions of the cells that read the results, to open as
    /// `options` ask: the file, in its open instance. Their names are looked
    /// up among the tables of the user, then among the results; what a cell
    /// creates goes to the former.
    pub fn source(&self, options: OpenOptions) -> (Target, OpenOptions) {
        let target = Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![FileDatabase {
                    alias: DATABASE.to_string(),
                    location: Location {
                        scheme: Scheme::File,
                        address: self.path.to_string_lossy().into_owned(),
                    },
                }],
                remote: Remote {
                    cache_dir: std::env::temp_dir(),
                    limits: RemoteLimits::default(),
                },
                optimize: false,
                access: FilesAccess::default(),
            }),
            init_statements: vec![format!(
                "SET search_path = '{DATABASE}.main,{DATABASE}.results'"
            )],
        };
        let options = OpenOptions {
            // The file is open for writing: the switches of the writes hold
            // the statements back.
            read_only: false,
            namespace: None,
            source_key: None,
            main_name: Some(DATABASE.to_string()),
            ..options
        };
        (target, options)
    }

    /// A connection to the file.
    fn connect(&self) -> Result<Connection, ConnectorError> {
        Ok(self.instance.instance.connect()?)
    }

    /// Starts the table of the run `run_id` of the cell `cell`, whose rows
    /// come from `engine`: the table a run left stopped goes away.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB refuses the table.
    pub fn write(
        &self,
        cell: &str,
        run_id: i64,
        engine: Engine,
        columns: &[ResultColumn],
    ) -> Result<ResultWriter, ConnectorError> {
        ResultWriter::start(
            Arc::clone(&self.instance),
            &ResultTable::partial(cell),
            run_id,
            engine,
            columns,
        )
    }

    /// Puts the table a run of the cell `cell` filled in the place of that of
    /// the last successful run.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB refuses it: both tables stay.
    pub fn replace(&self, cell: &str) -> Result<(), ConnectorError> {
        let whole = ResultTable::whole(cell);
        let partial = ResultTable::partial(cell);
        in_transaction(&self.connect()?, |connection| {
            drop_table(connection, &whole)?;
            rename_table(connection, &partial, &whole)
        })
    }

    /// Deletes `table`, if it exists.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB refuses it.
    pub fn discard(&self, table: &ResultTable) -> Result<(), ConnectorError> {
        in_transaction(&self.connect()?, |connection| drop_table(connection, table))
    }

    /// Gives `table` to the cell `cell`, which was renamed.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB refuses it, for instance when a table has that name:
    /// the table keeps its own.
    pub fn rename(&self, table: &ResultTable, cell: &str) -> Result<(), ConnectorError> {
        let renamed = ResultTable {
            cell: cell.to_string(),
            partial: table.partial,
        };
        in_transaction(&self.connect()?, |connection| {
            rename_table(connection, table, &renamed)
        })
    }

    /// Tables of the file, each with the run it comes from.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB cannot read them.
    pub fn tables(&self) -> Result<Vec<(i64, ResultTable)>, ConnectorError> {
        let rows = texts(
            &self.connect()?,
            "SELECT run_id, table_name FROM prisme.result_tables ORDER BY table_name",
            &[],
        )?;
        Ok(rows
            .iter()
            .map(|row| {
                (
                    text(row, 0).parse().unwrap_or(0),
                    table_named(&text(row, 1)),
                )
            })
            .collect())
    }

    /// Up to `count` rows of `table` from the row `first`, from 0, in the
    /// order they were received, their values written as `engine` does.
    /// `columns` are those the table was written with.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB cannot read them.
    pub fn rows(
        &self,
        table: &ResultTable,
        engine: Engine,
        columns: &[ResultColumn],
        first: u64,
        count: u64,
    ) -> Result<Vec<Vec<Cell>>, ConnectorError> {
        let connection = self.connect()?;
        let kept = columns_of(&connection, table)?;
        let conversions: Vec<Conversion> = columns
            .iter()
            .zip(&kept)
            .map(|(column, (_, sql_type))| {
                if sql_type == VARCHAR {
                    Conversion::text()
                } else {
                    Conversion::of(engine, &column.type_info)
                }
            })
            .collect();
        let written: Vec<String> = conversions
            .iter()
            .zip(&kept)
            .map(|(conversion, (name, _))| conversion.written(&quoted_name(name)))
            .collect();
        read_rows(
            &connection,
            &format!(
                "SELECT {} FROM {} WHERE rowid >= {first} AND rowid < {} ORDER BY rowid",
                written.join(", "),
                path(table),
                first.saturating_add(count)
            ),
            &conversions,
        )
    }

    /// Names and types of the columns of `table`, in the terms of DuckDB, in
    /// their order.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB cannot read them.
    pub fn columns(&self, table: &ResultTable) -> Result<Vec<(String, String)>, ConnectorError> {
        columns_of(&self.connect()?, table)
    }
}

/// Rows of `sql`, whose columns are the texts written by `conversions`: read
/// a vector at a time, as a result has many of them.
fn read_rows(
    connection: &Connection,
    sql: &str,
    conversions: &[Conversion],
) -> Result<Vec<Vec<Cell>>, ConnectorError> {
    let mut result = connection.query(sql, Parameters::None)?;
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    while let Some(chunk) = result.next_chunk()? {
        let start = rows.len();
        let count = chunk.row_count()?;
        rows.resize_with(start + count, || Vec::with_capacity(conversions.len()));
        for (index, conversion) in conversions.iter().enumerate() {
            let reader = chunk.get_vector_at::<String>(index)?.reader()?;
            for (offset, row) in rows[start..].iter_mut().enumerate() {
                let cell = reader.get(offset)?.map(ToString::to_string);
                row.push(conversion.finish(cell));
            }
        }
    }
    Ok(rows)
}

/// Table of the schema `results` named `name`.
fn table_named(name: &str) -> ResultTable {
    match name.strip_suffix(PARTIAL) {
        Some(cell) => ResultTable::partial(cell),
        None => ResultTable::whole(name),
    }
}

/// Name of `table` in the schema `results`.
fn name_of(table: &ResultTable) -> String {
    let end = if table.partial { PARTIAL } else { "" };
    format!("{}{end}", table.cell)
}

/// Name of `table` in a statement.
fn path(table: &ResultTable) -> String {
    format!("results.{}", quoted_name(&name_of(table)))
}

/// Runs `work` in a transaction of `connection`, undone if it fails.
fn in_transaction<T, E: From<duckdb_neo::error::Error>>(
    connection: &Connection,
    work: impl FnOnce(&Connection) -> Result<T, E>,
) -> Result<T, E> {
    texts(connection, "BEGIN", &[])?;
    match work(connection) {
        Ok(value) => {
            texts(connection, "COMMIT", &[])?;
            Ok(value)
        }
        Err(error) => {
            // The error of the work says what happened; a transaction left
            // open goes with its connection.
            let _ = texts(connection, "ROLLBACK", &[]);
            Err(error)
        }
    }
}

/// Brings the database of `connection` to the version of `migrations`.
fn migrate(connection: &Connection, migrations: &[&str]) -> Result<(), ResultFileError> {
    let version = version(connection)?;
    if version > migrations.len() {
        return Err(ResultFileError::Newer {
            found: version,
            known: migrations.len(),
        });
    }
    for (index, script) in migrations.iter().enumerate().skip(version) {
        in_transaction(connection, |connection| {
            for statement in connection.parse(script)? {
                connection.execute(statement?, Parameters::None)?;
            }
            texts(
                connection,
                &format!("UPDATE prisme.schema_version SET version = {}", index + 1),
                &[],
            )?;
            Ok::<_, ResultFileError>(())
        })?;
    }
    Ok(())
}

/// Version of the database of `connection`, 0 when it is empty: the first
/// migration creates the table of the version.
fn version(connection: &Connection) -> Result<usize, ResultFileError> {
    let tables = texts(
        connection,
        "SELECT count(*), count(*) FILTER (schema_name = 'prisme' AND table_name = 'schema_version') \
         FROM duckdb_tables() WHERE database_name = current_database()",
        &[],
    )?;
    let count = |index| tables.first().map(|row| text(row, index));
    match (count(0).as_deref(), count(1).as_deref()) {
        (Some("0"), _) => Ok(0),
        (_, Some("1")) => {
            let rows = texts(connection, "SELECT version FROM prisme.schema_version", &[])?;
            rows.first()
                .and_then(|row| text(row, 0).parse().ok())
                .ok_or(ResultFileError::Unversioned)
        }
        _ => Err(ResultFileError::Unversioned),
    }
}

/// Deletes `table` and its line, if they exist.
fn drop_table(connection: &Connection, table: &ResultTable) -> Result<(), ConnectorError> {
    texts(
        connection,
        &format!("DROP TABLE IF EXISTS {}", path(table)),
        &[],
    )?;
    texts(
        connection,
        "DELETE FROM prisme.result_tables WHERE table_name = $1",
        &[&name_of(table)],
    )?;
    Ok(())
}

/// Gives the table `from` the name of `to`, in its line too.
fn rename_table(
    connection: &Connection,
    from: &ResultTable,
    to: &ResultTable,
) -> Result<(), ConnectorError> {
    texts(
        connection,
        &format!(
            "ALTER TABLE {} RENAME TO {}",
            path(from),
            quoted_name(&name_of(to))
        ),
        &[],
    )?;
    texts(
        connection,
        "UPDATE prisme.result_tables SET table_name = $1 WHERE table_name = $2",
        &[&name_of(to), &name_of(from)],
    )?;
    Ok(())
}

/// Names and types of the columns of `table`, in their order.
fn columns_of(
    connection: &Connection,
    table: &ResultTable,
) -> Result<Vec<(String, String)>, ConnectorError> {
    let rows = texts(
        connection,
        &format!(
            "SELECT column_name, data_type FROM duckdb_columns() \
             WHERE database_name = current_database() AND schema_name = 'results' \
             AND table_name = {} ORDER BY column_index",
            literal(&name_of(table))
        ),
        &[],
    )?;
    Ok(rows
        .iter()
        .map(|row| (text(row, 0), text(row, 1)))
        .collect())
}

#[cfg(test)]
mod tests;
