//! DuckDB as an engine of the family held in files (`files::FileEngine`):
//! what it can do, the rules of its databases, and the opening of its main
//! database in the instance of its key (`instances`). The driver, the
//! session and the catalog reader are those of the family
//! (`files::FilesDriver`), over the traits its connection implements in
//! `session`, `databases` and `catalog`.

use super::databases::{main_catalog, open_instance};
use super::instances;
use super::session::DuckdbConnection;
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, FileDatabase, FilesRules, Namespace,
    OpenOptions, Settings, Target,
};
use crate::failure::ConnectFailure;
use crate::files::{FileEngine, FilesDriver};
use crate::flavor::Flavor;
use crate::location::Local;

/// Driver of DuckDB.
pub static DRIVER: DuckdbDriver = FilesDriver::new();

/// Driver of DuckDB, embedded in Prisme.
pub type DuckdbDriver = FilesDriver<DuckdbFiles>;

/// Schema a catalog of DuckDB opens on.
const MAIN_SCHEMA: &str = "main";

/// Lexical settings of every DuckDB session: double quotes delimit names,
/// and the backslash escapes nothing in a string (`docs/SQL-COMPARISON.md`,
/// section 7).
const DIALECT_OPTIONS: DialectOptions = DialectOptions {
    ansi_quotes: true,
    no_backslash_escapes: true,
};

/// DuckDB, an engine of the family held in files.
pub struct DuckdbFiles;

impl FileEngine for DuckdbFiles {
    type Connection = DuckdbConnection;

    const ENGINE: Engine = Engine::Duckdb;
    const THREAD: &'static str = "prisme-duckdb";

    fn capabilities() -> Capabilities {
        super::capabilities()
    }

    fn rules() -> FilesRules {
        super::files_rules()
    }

    /// The schema `main` of the catalog of the main database.
    fn namespace(target: &Target) -> Option<Namespace> {
        let Settings::Files(files) = &target.settings else {
            return None;
        };
        let main = files.databases.first()?;
        Some(Namespace(vec![
            main_catalog(&main.location),
            MAIN_SCHEMA.to_string(),
        ]))
    }

    fn flavor() -> Flavor {
        Flavor::Duckdb
    }

    fn version() -> String {
        super::version().to_string()
    }

    fn dialect_options() -> DialectOptions {
        DIALECT_OPTIONS
    }

    /// A connection of the instance of the main database in its mode,
    /// opened with it if no session holds it: a file is held by one instance
    /// of the process, whatever the session (`instances`); a database in
    /// memory is that of the key `key`.
    fn connect(
        main: &FileDatabase,
        local: &Local,
        read_only: bool,
        key: &str,
    ) -> Result<DuckdbConnection, ConnectorError> {
        let name = main_catalog(&main.location);
        let key = match local {
            Local::File { path, .. } => {
                let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                format!("file:{}", path.display())
            }
            Local::Memory => key.to_string(),
        };
        let (instance, connection) = instances::connect(&key, read_only, |environment| {
            open_instance(environment, local, &name, read_only)
        })
        .map_err(|error| {
            ConnectorError::Connect(ConnectFailure::opening(&main.location, &error))
        })?;
        Ok(DuckdbConnection {
            connection,
            _instance: instance,
            main: name,
        })
    }

    fn opened(_target: &Target, _options: &OpenOptions) {
        //
    }
}
