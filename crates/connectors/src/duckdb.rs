//! Connector of DuckDB, the library embedded in Prisme through its C
//! interface v2 (`duckdb-neo`, `docs/ROADMAP-DUCKDB.md`, decision 38), with the
//! feature `duckdb` (decision 4).
//!
//! A source of DuckDB is a main database and the databases attached to it,
//! each at a location (`Settings::Files`), as for SQLite. Its engine exists
//! whether the library is compiled in or not, so that the reference tables
//! of the internal database and the types of the interface stay the same;
//! without the library, its sessions are not supported. With it, its
//! sessions are those of the family held in files (`files`), each on a
//! connection of the instance its key shares (`instances`).

use std::path::Path;

use prisme_dialects::classify::WriteKind;

use crate::api::{Capabilities, ConnectorError, FileFormat, FilesRules, NamespaceLevel};
use crate::catalog::ObjectKind;
use crate::quoting::literal;

#[cfg(feature = "duckdb")]
mod catalog;
#[cfg(feature = "duckdb")]
mod databases;
#[cfg(feature = "duckdb")]
mod driver;
#[cfg(feature = "duckdb")]
mod extensions;
#[cfg(feature = "duckdb")]
mod failure;
#[cfg(feature = "duckdb")]
mod folder_files;
#[cfg(feature = "duckdb")]
mod instances;
#[cfg(all(test, feature = "duckdb"))]
mod library;
#[cfg(feature = "duckdb")]
mod outcome;
#[cfg(feature = "duckdb")]
mod progress;
#[cfg(feature = "duckdb")]
mod session;
#[cfg(feature = "duckdb")]
mod statement;
#[cfg(feature = "duckdb")]
mod values;

#[cfg(feature = "duckdb")]
pub(crate) use driver::DRIVER;
#[cfg(not(feature = "duckdb"))]
pub(crate) use unsupported::DRIVER;

/// The engine in a build without its library: its capabilities, and no
/// session.
#[cfg(not(feature = "duckdb"))]
mod unsupported {
    use std::path::Path;

    use futures_util::future::BoxFuture;

    use crate::api::{
        Capabilities, ConnectorError, Driver, Engine, FileFormat, Namespace, OpenOptions, Session,
        SourceInfo, Target,
    };

    /// Driver of DuckDB.
    pub(crate) static DRIVER: DuckdbDriver = DuckdbDriver;

    /// Driver of DuckDB, without its library.
    pub(crate) struct DuckdbDriver;

    /// What a session of DuckDB is, for the error of an engine that opens
    /// none.
    const UNSUPPORTED: &str = "a DuckDB session, in a build without the feature duckdb,";

    impl Driver for DuckdbDriver {
        fn engine(&self) -> Engine {
            Engine::Duckdb
        }

        fn capabilities(&self) -> Capabilities {
            super::capabilities()
        }

        fn namespace(&self, _target: &Target) -> Option<Namespace> {
            None
        }

        fn file_reading(
            &self,
            path: &Path,
            format: FileFormat,
        ) -> Result<Vec<String>, ConnectorError> {
            super::file_reading(path, format)
        }

        fn probe<'a>(
            &'a self,
            _target: &'a Target,
        ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>> {
            Box::pin(async { Err(ConnectorError::Unsupported(UNSUPPORTED)) })
        }

        fn open<'a>(
            &'a self,
            _target: &'a Target,
            _options: OpenOptions,
        ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
            Box::pin(async { Err(ConnectorError::Unsupported(UNSUPPORTED)) })
        }
    }
}

/// What DuckDB can do. A session sees the catalogs of its instance and their
/// schemas, and changes its current namespace (`USE`).
pub(crate) fn capabilities() -> Capabilities {
    use WriteKind::*;
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        switch_namespace: true,
        reopened_levels: 0,
        attachments: true,
        namespace_levels: vec![NamespaceLevel::Catalog, NamespaceLevel::Schema],
        object_kinds: vec![
            ObjectKind::Table,
            ObjectKind::View,
            ObjectKind::SystemTable,
            ObjectKind::Sequence,
            ObjectKind::Macro,
            ObjectKind::TableMacro,
            ObjectKind::Type,
        ],
        object_depths: vec![2],
        // Those the classification of DuckDB gives (`duckdb/classify.rs`):
        // neither `RENAME TABLE`, nor procedures, nor events.
        write_kinds: vec![
            Insert,
            Update,
            Delete,
            TruncateTable,
            CreateTable,
            AlterTable,
            DropTable,
            CreateTemporaryTable,
            AlterTemporaryTable,
            DropTemporaryTable,
            CreateView,
            DropView,
            CreateFunction,
            DropFunction,
            Call,
            CreateSchema,
            AlterSchema,
            DropSchema,
            Attach,
            Maintenance,
            FileWrite,
            Extensions,
            PersistentSecrets,
            SecuritySettings,
            ServerSettings,
        ],
        notices: false,
        rows_estimate: true,
        execution_progress: true,
        session_settings: Vec::new(),
        files: Some(files_rules()),
        server: None,
        extensions: true,
    }
}

/// Rules of the databases of DuckDB: no limit of attachments, names
/// compared without their case, the names DuckDB keeps for itself refused
/// (`docs/ROADMAP-DUCKDB.md`, decision 10). The main database is named after
/// its file (`databases::main_catalog`), `memory` in memory. Its
/// statements read Parquet, CSV, JSON and, with the extension `excel`,
/// Excel files; it attaches its own databases, and those of SQLite
/// (decision 49).
fn files_rules() -> FilesRules {
    FilesRules {
        reserved_names: ["main", "system", "temp", "memory"]
            .map(String::from)
            .to_vec(),
        attached_max: None,
        names_ignore_case: true,
        statistics: false,
        file_formats: vec![
            FileFormat::Parquet,
            FileFormat::Csv,
            FileFormat::Json,
            FileFormat::Excel,
        ],
        database_extensions: ["duckdb", "db", "sqlite"].map(String::from).to_vec(),
    }
}

/// Statements that read the file at `path`: DuckDB chooses its reader by
/// the extension of its name (`SELECT ALL * FROM 'D:\data\ventes.parquet'`),
/// an Excel file with the extension `excel`, which its instance loads when
/// it opens (`docs/ROADMAP-DUCKDB.md`, decisions 50 and 52).
///
/// # Errors
///
/// `Unsupported` for a database, attached rather than read.
fn file_reading(path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError> {
    if format == FileFormat::Database {
        return Err(ConnectorError::Unsupported(
            "the reading of a database, attached rather than read,",
        ));
    }
    Ok(vec![format!(
        "SELECT ALL * FROM {}",
        literal(&path.to_string_lossy())
    )])
}

/// Version of the library compiled in, without its `v` (`2.0.1`).
#[cfg(feature = "duckdb")]
pub(crate) fn version() -> &'static str {
    let version = duckdb_neo::library_version().unwrap_or_default();
    version.strip_prefix('v').unwrap_or(version)
}

/// Version of the library, empty in a build without it: no session opens.
#[cfg(not(feature = "duckdb"))]
pub(crate) fn version() -> &'static str {
    ""
}

#[cfg(test)]
mod reading_tests {
    use super::*;

    #[test]
    fn reads_a_file_by_its_path() {
        let parquet = Path::new("data").join("ventes d'été.parquet");
        let quoted = parquet.to_string_lossy().replace('\'', "''");
        for format in [FileFormat::Parquet, FileFormat::Excel] {
            assert_eq!(
                file_reading(&parquet, format).unwrap(),
                [format!("SELECT ALL * FROM '{quoted}'")]
            );
        }
        assert!(matches!(
            file_reading(&parquet, FileFormat::Database),
            Err(ConnectorError::Unsupported(_))
        ));
    }
}

#[cfg(all(test, feature = "duckdb"))]
mod tests {
    use super::*;

    use duckdb_neo::Parameters;
    use duckdb_neo::environment::{Environment, StorageLocation};
    use duckdb_neo::vector::Unknown;

    #[test]
    fn reads_the_version_of_the_library() {
        let environment = Environment::new().unwrap();
        let connection = environment
            .open(StorageLocation::InMemory)
            .unwrap()
            .connect()
            .unwrap();
        let mut result = connection
            .query("SELECT version()", Parameters::None)
            .unwrap();
        let chunk = result.next_chunk().unwrap().unwrap();
        let reported = chunk
            .get_vector_at::<Unknown>(0)
            .unwrap()
            .get_value_slow(0)
            .unwrap()
            .to_string();
        assert_eq!(reported.strip_prefix('v'), Some(version()));
        assert!(version().starts_with("2."), "{}", version());
    }
}
