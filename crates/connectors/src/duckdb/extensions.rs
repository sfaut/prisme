//! Extensions of DuckDB, for the navigator (`docs/roadmaps/DUCKDB.md`,
//! decision 53): every extension it knows, read in `duckdb_extensions()`,
//! those installed first, built in or from the repository `core`.
//!
//! An instance restricted to its allowed folders cannot run
//! `duckdb_extensions()`, which reads the folder of the extensions
//! (`docs/reference/SQL-COMPARISON.md`, section 7): its list is read when it is
//! restricted, before its external access goes off, and kept with the
//! instance (`Shared::keep_extensions`). It stays exact for the life of the
//! instance, which can then neither install nor load an extension.

use duckdb_neo::connection::Connection;

use super::session::DuckdbConnection;
use super::values::{text, texts};
use crate::api::{ConnectorError, ExtensionInfo, ExtensionState};
use crate::files::BlockingExtensions;

/// Extensions DuckDB knows, those installed first, then by name.
const EXTENSIONS: &str = "SELECT extension_name, loaded, installed, install_mode, \
     extension_version, description FROM duckdb_extensions() \
     ORDER BY installed DESC, extension_name";

/// Reads the extensions on `connection`.
///
/// # Errors
///
/// Fails if DuckDB refuses `duckdb_extensions()`, as on a restricted
/// instance.
pub(super) fn read(connection: &Connection) -> Result<Vec<ExtensionInfo>, ConnectorError> {
    Ok(texts(connection, EXTENSIONS, &[])?
        .iter()
        .map(|row| {
            let state = if text(row, 1) == "true" {
                ExtensionState::Loaded
            } else if text(row, 2) == "true" {
                ExtensionState::Installed
            } else {
                ExtensionState::Available
            };
            let version = text(row, 4);
            ExtensionInfo {
                name: text(row, 0),
                state,
                built_in: text(row, 3) == "STATICALLY_LINKED",
                version: (!version.is_empty()).then_some(version),
                description: text(row, 5),
            }
        })
        .collect())
}

impl BlockingExtensions for DuckdbConnection {
    fn extensions(&mut self) -> Result<Vec<ExtensionInfo>, ConnectorError> {
        match self.instance.kept_extensions() {
            Some(kept) => Ok(kept),
            None => read(&self.connection),
        }
    }
}
