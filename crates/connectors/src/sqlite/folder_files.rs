//! Files of the allowed folders, read on a SQLite connection: the columns of
//! a file (`docs/TODO-DUCKDB.md`, decisions 49 to 51).
//!
//! SQLite reads a CSV file through the module `csv` (`csv_table`), as a
//! virtual table whose columns are named by its header and all hold text
//! (rule 6 of `CLAUDE.md`). The columns of a file are read the same way,
//! from its first row, without a table: the navigator shows them before any
//! statement runs. A `.tsv` file is separated by tabs, which its reading
//! gives the module (`delimiter = '\t'`). SQLite needs no extension.

use std::path::Path;

use rusqlite::Connection;

use crate::api::{ConnectorError, FileFormat};
use crate::catalog::ColumnInfo;
use crate::failure::FailureCause;
use crate::files::BlockingFiles;

/// Separator of the values of the file at `path`: a tab for a `.tsv` file,
/// a comma otherwise.
fn delimiter_of(path: &Path) -> u8 {
    let tsv = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("tsv"));
    if tsv { b'\t' } else { b',' }
}

/// Failure to read a file: the message of the system (a file absent, out
/// of reach), or that of the CSV reader.
fn unread(error: &csv::Error) -> ConnectorError {
    ConnectorError::Query(FailureCause::System {
        message: error.to_string(),
    })
}

impl BlockingFiles for Connection {
    fn file_columns(
        &mut self,
        path: &Path,
        format: FileFormat,
    ) -> Result<Vec<ColumnInfo>, ConnectorError> {
        if format != FileFormat::Csv {
            return Err(ConnectorError::Unsupported(
                "the columns of a file other than CSV, on a SQLite session,",
            ));
        }
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .delimiter(delimiter_of(path))
            .flexible(true)
            .from_path(path)
            .map_err(|error| unread(&error))?;
        let headers = reader.headers().map_err(|error| unread(&error))?;
        Ok(headers
            .iter()
            .map(|name| ColumnInfo {
                name: name.to_string(),
                column_type: "TEXT".to_string(),
                nullable: true,
                key: String::new(),
                auto_increment: false,
                comment: String::new(),
            })
            .collect())
    }

    fn missing_extension(&mut self, _format: FileFormat) -> Result<Option<String>, ConnectorError> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_header_of_a_csv_file() {
        let folder = tempfile::tempdir().unwrap();
        let tsv = folder.path().join("ventes.TSV");
        std::fs::write(&tsv, "id\t\"prix, TTC\"\n1\t2\n").unwrap();
        let mut connection = Connection::open_in_memory().unwrap();
        let columns = connection.file_columns(&tsv, FileFormat::Csv).unwrap();
        let read: Vec<(&str, &str)> = columns
            .iter()
            .map(|column| (column.name.as_str(), column.column_type.as_str()))
            .collect();
        assert_eq!(read, [("id", "TEXT"), ("prix, TTC", "TEXT")]);
        assert!(
            connection
                .file_columns(&folder.path().join("absent.csv"), FileFormat::Csv)
                .is_err()
        );
        assert!(matches!(
            connection.file_columns(&tsv, FileFormat::Parquet),
            Err(ConnectorError::Unsupported(_))
        ));
    }
}
