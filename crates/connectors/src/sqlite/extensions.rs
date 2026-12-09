//! Extensions of SQLite, for the navigator: none. SQLite loads extensions
//! from shared libraries (`load_extension`), which Prisme leaves off, and
//! keeps no list of them.

use rusqlite::Connection;

use crate::api::{ConnectorError, ExtensionInfo, NO_EXTENSIONS};
use crate::files::BlockingExtensions;

impl BlockingExtensions for Connection {
    fn extensions(&mut self) -> Result<Vec<ExtensionInfo>, ConnectorError> {
        Err(NO_EXTENSIONS)
    }
}
