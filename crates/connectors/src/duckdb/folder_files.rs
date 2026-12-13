//! Files of the allowed folders, read on a DuckDB connection: the columns of
//! a file, and what DuckDB lacks to read it (`docs/ROADMAP-DUCKDB.md`,
//! decisions 49 to 51).
//!
//! A file is read as the navigator writes its reading, `FROM '<path>'`:
//! DuckDB chooses its reader by the extension of its name (`read_parquet`,
//! `read_csv`, `read_json`, `read_xlsx`), and reaches it only in the allowed
//! folders of the connection, which it checks itself (decision 2). Its
//! columns are those `DESCRIBE` gives: the schema of a Parquet file, a
//! sample for a CSV or JSON file.
//!
//! Excel files need the extension `excel`, which the library does not
//! bundle. An instance restricted to its allowed folders can neither install
//! nor load an extension (measured on DuckDB 2.0.1, `docs/SQL-COMPARISON.md`,
//! section 7): it loads `excel` when it opens, before its restriction,
//! installing it first under the switch **Extensions** (decision 52). An
//! extension is missing while its reading function is absent from the
//! catalog of the instance, which the restriction does not hide, where
//! `duckdb_extensions()` reads the folder of the extensions.

use std::path::Path;

use super::session::DuckdbConnection;
use super::values::{text, texts};
use crate::api::{ConnectorError, FileFormat};
use crate::catalog::ColumnInfo;
use crate::files::BlockingFiles;
use crate::quoting::literal;

/// Extension DuckDB needs for a format it does not read by itself.
struct NeededExtension {
    /// Format of the files.
    format: FileFormat,
    /// Name of the extension.
    name: &'static str,
    /// Function of the extension that reads the files, present in the
    /// catalog once it is loaded.
    reader: &'static str,
}

/// Extensions DuckDB needs to read files.
const EXTENSIONS: [NeededExtension; 1] = [NeededExtension {
    format: FileFormat::Excel,
    name: "excel",
    reader: "read_xlsx",
}];

impl DuckdbConnection {
    /// Is the extension `extension` loaded, its reading function in the
    /// catalog?
    fn loaded(&self, extension: &NeededExtension) -> Result<bool, ConnectorError> {
        let found = texts(
            &self.connection,
            "SELECT count(*) FROM duckdb_functions() WHERE function_name = ?",
            &[extension.reader],
        )?;
        Ok(found.first().is_some_and(|row| text(row, 0) != "0"))
    }

    /// Loads the extensions that read files, before the instance is
    /// restricted; installs first one not installed if `install` (switch
    /// **Extensions**), from the repository `core`. A failure (no network,
    /// an extension of another version) leaves the extension missing, its
    /// files marked in the navigator: the session opens all the same.
    pub(super) fn prepare_extensions(&self, install: bool) {
        for extension in &EXTENSIONS {
            if self.loaded(extension).unwrap_or(false) {
                continue;
            }
            let name = extension.name;
            let load = format!("LOAD {name}");
            let loaded = texts(&self.connection, &load, &[]).is_ok()
                || (install
                    && texts(&self.connection, &format!("INSTALL {name}"), &[]).is_ok()
                    && texts(&self.connection, &load, &[]).is_ok());
            if !loaded {
                tracing::warn!(
                    extension = extension.name,
                    "extension not loaded at the opening"
                );
            }
        }
    }
}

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
        let path = literal(&path.to_string_lossy());
        let described = texts(&self.connection, &format!("DESCRIBE FROM {path}"), &[])?;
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
        let Some(extension) = EXTENSIONS.iter().find(|needed| needed.format == format) else {
            return Ok(None);
        };
        Ok((!self.loaded(extension)?).then(|| extension.name.to_string()))
    }
}
