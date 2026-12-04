//! Files of the allowed folders, read on a DuckDB connection: the columns of
//! a file, and what DuckDB lacks to read it (`docs/TODO-DUCKDB.md`,
//! decisions 49 to 51).
//!
//! A file is read as the navigator writes its reading, `FROM '<path>'`:
//! DuckDB chooses its reader by the extension of its name (`read_parquet`,
//! `read_csv`, `read_json`, `read_xlsx`), and reaches it only in the allowed
//! folders of the connection, which it checks itself (decision 2). Its
//! columns are those `DESCRIBE` gives: the schema of a Parquet file, a
//! sample for a CSV or JSON file. Excel files need the extension `excel`,
//! which the library does not bundle: once installed, DuckDB loads it by
//! itself on the first reading.

use std::path::Path;

use super::session::DuckdbConnection;
use super::values::{text, texts};
use crate::api::{ConnectorError, FileFormat};
use crate::catalog::ColumnInfo;
use crate::files::BlockingFiles;

/// Extension DuckDB needs for each format it does not read by itself.
const EXTENSIONS: [(FileFormat, &str); 1] = [(FileFormat::Excel, "excel")];

impl BlockingFiles for DuckdbConnection {
    fn file_columns(
        &mut self,
        path: &Path,
        format: FileFormat,
    ) -> Result<Vec<ColumnInfo>, ConnectorError> {
        if format == FileFormat::Database {
            return Err(ConnectorError::Unsupported(
                "the columns of a database, attached rather than read,",
            ));
        }
        let path = path.to_string_lossy().replace('\'', "''");
        let described = texts(&self.connection, &format!("DESCRIBE FROM '{path}'"), &[])?;
        Ok(described
            .iter()
            .map(|row| ColumnInfo {
                name: text(row, 0),
                column_type: text(row, 1),
                nullable: text(row, 2) != "NO",
                key: String::new(),
                auto_increment: false,
                comment: String::new(),
            })
            .collect())
    }

    fn missing_extension(&mut self, format: FileFormat) -> Result<Option<String>, ConnectorError> {
        let Some((_, extension)) = EXTENSIONS.iter().find(|(needing, _)| *needing == format) else {
            return Ok(None);
        };
        let installed = texts(
            &self.connection,
            "SELECT installed FROM duckdb_extensions() WHERE extension_name = ?",
            &[extension],
        )?;
        let installed = installed.first().is_some_and(|row| text(row, 0) == "true");
        Ok((!installed).then(|| extension.to_string()))
    }
}
