//! Results of a notebook, kept in a DuckDB file of its own
//! (`docs/roadmaps/NOTEBOOK.md`, section 6): what the server names, whether
//! DuckDB is compiled in or not. `duckdb::results` writes and reads the file;
//! without the library, no file opens.

use crate::api::ConnectorError;
use crate::columns::ColumnTypeInfo;

#[cfg(feature = "duckdb")]
pub use crate::duckdb::results::{ResultFile, ResultWriter};
#[cfg(not(feature = "duckdb"))]
pub use unsupported::{ResultFile, ResultWriter};

/// Column of a result to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultColumn {
    /// Its name, as the server gave it: possibly empty, or that of another
    /// column.
    pub name: String,
    /// Its type, on the server.
    pub type_info: ColumnTypeInfo,
}

/// Table of a result: the name of its cell, and which of its two tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultTable {
    /// Name of the cell.
    pub cell: String,
    /// Is it the table a run fills, or left by a stopped one, rather than
    /// that of the last successful run?
    pub partial: bool,
}

impl ResultTable {
    /// Table of the last successful run of the cell `cell`.
    pub fn whole(cell: impl Into<String>) -> Self {
        Self {
            cell: cell.into(),
            partial: false,
        }
    }

    /// Table the run of the cell `cell` fills.
    pub fn partial(cell: impl Into<String>) -> Self {
        Self {
            cell: cell.into(),
            partial: true,
        }
    }
}

/// Error of the file of a notebook.
#[derive(Debug, thiserror::Error)]
pub enum ResultFileError {
    /// The file was written by a newer Prisme.
    #[error("the file is of version {found}, newer than version {known} of this Prisme")]
    Newer {
        /// Version of the file.
        found: usize,
        /// Newest version this Prisme knows.
        known: usize,
    },
    /// The file holds tables, but no version: Prisme did not write it.
    #[error("the file has no version: it was not written by Prisme")]
    Unversioned,
    /// DuckDB refused the file or a statement.
    #[error(transparent)]
    Engine(#[from] ConnectorError),
}

/// The file of a notebook in a build without DuckDB: none opens.
#[cfg(not(feature = "duckdb"))]
mod unsupported {
    use std::convert::Infallible;
    use std::path::Path;

    use super::{ResultColumn, ResultFileError, ResultTable};
    use crate::api::{ConnectorError, Engine, OpenOptions, Target};
    use crate::columns::Cell;

    /// File of a notebook: no value of it exists.
    #[derive(Clone)]
    pub struct ResultFile(Infallible);

    /// Table of a run: no value of it exists.
    pub struct ResultWriter(Infallible);

    impl ResultWriter {
        /// Writes rows.
        pub fn write(&mut self, _rows: &[Vec<Cell>]) -> Result<(), ConnectorError> {
            match self.0 {}
        }
    }

    impl ResultFile {
        /// Refuses the file.
        pub fn open(_path: &Path, _migrations: &[&str]) -> Result<Self, ResultFileError> {
            Err(ConnectorError::Unsupported("DuckDB is not compiled in this build").into())
        }

        /// Source of the sessions that read the results.
        pub fn source(&self, _options: OpenOptions) -> (Target, OpenOptions) {
            match self.0 {}
        }

        /// Starts the table of a run.
        pub fn write(
            &self,
            _cell: &str,
            _run_id: i64,
            _engine: Engine,
            _columns: &[ResultColumn],
        ) -> Result<ResultWriter, ConnectorError> {
            match self.0 {}
        }

        /// Replaces the result of a cell.
        pub fn replace(&self, _cell: &str) -> Result<(), ConnectorError> {
            match self.0 {}
        }

        /// Deletes a table.
        pub fn discard(&self, _table: &ResultTable) -> Result<(), ConnectorError> {
            match self.0 {}
        }

        /// Gives a table to a renamed cell.
        pub fn rename(&self, _table: &ResultTable, _cell: &str) -> Result<(), ConnectorError> {
            match self.0 {}
        }

        /// Tables of the file.
        pub fn tables(&self) -> Result<Vec<(i64, ResultTable)>, ConnectorError> {
            match self.0 {}
        }

        /// Rows of a table.
        pub fn rows(
            &self,
            _table: &ResultTable,
            _engine: Engine,
            _columns: &[ResultColumn],
            _first: u64,
            _count: u64,
        ) -> Result<Vec<Vec<Cell>>, ConnectorError> {
            match self.0 {}
        }

        /// Columns of a table.
        pub fn columns(
            &self,
            _table: &ResultTable,
        ) -> Result<Vec<(String, String)>, ConnectorError> {
            match self.0 {}
        }
    }
}
