//! Extensions of SQLite, for the navigator: none. SQLite loads extensions
//! from shared libraries (`load_extension`), which Prisme leaves off, and
//! keeps no list of them.

use rusqlite::Connection;

use crate::api::{ConnectorError, ExtensionInfo};
use crate::files::BlockingExtensions;

impl BlockingExtensions for Connection {
    fn extensions(&mut self) -> Result<Vec<ExtensionInfo>, ConnectorError> {
        Err(ConnectorError::Unsupported(
            "the extensions, on an engine that has none,",
        ))
    }
}
