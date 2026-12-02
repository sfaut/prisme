//! Connector of DuckDB, the library embedded in Prisme (`duckdb`), with the
//! feature of the same name (`docs/TODO-DUCKDB.md`, decision 4).
//!
//! A source of DuckDB is a main database and the databases attached to it,
//! each at a location (`Settings::Files`), as for SQLite. Its engine exists
//! whether the library is compiled in or not, so that the reference tables
//! of the internal database and the types of the interface stay the same;
//! without the library, its sessions are not supported. The sessions are
//! built step by step (`docs/TODO-DUCKDB.md`, step 4): until then, the
//! driver gives the capabilities of the engine and opens nothing.

use futures_util::future::BoxFuture;
use prisme_dialects::classify::WriteKind;

use crate::api::{
    Capabilities, ConnectorError, Driver, Engine, Namespace, NamespaceLevel, OpenOptions, Session,
    SourceInfo, Target,
};
use crate::catalog::ObjectKind;

/// Driver of DuckDB.
pub static DRIVER: DuckdbDriver = DuckdbDriver;

/// Driver of DuckDB, embedded in Prisme.
pub struct DuckdbDriver;

impl Driver for DuckdbDriver {
    fn engine(&self) -> Engine {
        Engine::Duckdb
    }

    fn capabilities(&self) -> Capabilities {
        capabilities()
    }

    fn namespace(&self, _target: &Target) -> Option<Namespace> {
        None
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

/// What a session of DuckDB is, for the error of an engine that opens none.
#[cfg(feature = "duckdb")]
const UNSUPPORTED: &str = "a DuckDB session, whose connector is not complete yet,";

/// What a session of DuckDB is, for the error of an engine that opens none.
#[cfg(not(feature = "duckdb"))]
const UNSUPPORTED: &str = "a DuckDB session, in a build without the feature duckdb,";

/// What DuckDB can do. A session sees the catalogs of its instance and their
/// schemas, and changes its current namespace (`USE`). The rules of its
/// databases held in files come with its sessions: until then, no
/// connection of DuckDB is saved.
pub fn capabilities() -> Capabilities {
    use WriteKind::*;
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        switch_namespace: true,
        attachments: true,
        namespace_levels: vec![NamespaceLevel::Catalog, NamespaceLevel::Schema],
        object_kinds: vec![ObjectKind::Table, ObjectKind::View, ObjectKind::SystemTable],
        // Those the classification of DuckDB gives (`duckdb_classify.rs`):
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
            Schemas,
            Attach,
            Maintenance,
            FileWrite,
            Extensions,
            PersistentSecrets,
            SecuritySettings,
        ],
        notices: false,
        rows_estimate: true,
        session_settings: Vec::new(),
        files: None,
    }
}

/// Version of the library compiled in, without its `v` (`2.0.1`).
#[cfg(feature = "duckdb")]
pub fn version() -> &'static str {
    // SAFETY: the library returns a string of its own, static and ended by
    // a zero byte.
    let version = unsafe { std::ffi::CStr::from_ptr(::duckdb::ffi::duckdb_library_version()) };
    let version = version.to_str().unwrap_or_default();
    version.strip_prefix('v').unwrap_or(version)
}

/// Version of the library, empty in a build without it: no session opens.
#[cfg(not(feature = "duckdb"))]
pub fn version() -> &'static str {
    ""
}

#[cfg(all(test, feature = "duckdb"))]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_of_the_library() {
        let connection = ::duckdb::Connection::open_in_memory().unwrap();
        let reported: String = connection
            .query_row("SELECT version()", [], |row| row.get(0))
            .unwrap();
        assert_eq!(reported.strip_prefix('v'), Some(version()));
        assert!(version().starts_with("2."), "{}", version());
    }
}
