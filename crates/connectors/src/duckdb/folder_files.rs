//! Files of the allowed folders, read on a DuckDB connection: the columns of a
//! file, and what DuckDB lacks to read it (`docs/TODO-DUCKDB.md`, decisions
//! 49 to 51).

use std::path::Path;

use super::session::DuckdbConnection;

use crate::api::{ConnectorError, FileFormat};
use crate::catalog::ColumnInfo;
use crate::files::BlockingFiles;

/// What a DuckDB session does not read yet.
const UNREAD: &str = "the files of a folder, on a DuckDB session,";

impl BlockingFiles for DuckdbConnection {
    fn file_columns(
        &mut self,
        _path: &Path,
        _format: FileFormat,
    ) -> Result<Vec<ColumnInfo>, ConnectorError> {
        Err(ConnectorError::Unsupported(UNREAD))
    }

    fn missing_extension(&mut self, _format: FileFormat) -> Result<Option<String>, ConnectorError> {
        Err(ConnectorError::Unsupported(UNREAD))
    }
}
