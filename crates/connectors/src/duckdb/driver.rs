//! DuckDB as an engine of the family held in files (`files::FileEngine`):
//! what it can do, the rules of its databases, and the opening of its main
//! database in the instance of its key (`instances`). The driver, the
//! session and the catalog reader are those of the family
//! (`files::FilesDriver`), over the traits its connection implements in
//! `session`, `databases` and `catalog`.

use super::databases::{literal, main_catalog, open_instance};
use super::instances;
use super::session::DuckdbConnection;
use super::values::texts;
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
    ///
    /// The time zone of `options` is that of the connection, else that of
    /// the system, which DuckDB takes by default.
    fn connect(
        main: &FileDatabase,
        local: &Local,
        options: &OpenOptions,
        key: &str,
    ) -> Result<DuckdbConnection, ConnectorError> {
        let read_only = options.read_only;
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
        if let Some(time_zone) = &options.time_zone {
            texts(
                &connection,
                &format!("SET SESSION TimeZone = {}", literal(time_zone)),
                &[],
            )?;
        }
        Ok(DuckdbConnection {
            connection,
            _instance: instance,
            main: name,
            zoned_text: options.zoned_text,
        })
    }

    fn opened(_target: &Target, _options: &OpenOptions) {
        //
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Driver, FilesSettings, Session};
    use crate::columns::Cell;
    use crate::location::{Location, Remote, RemoteLimits, Scheme};

    /// A source of one database in memory.
    fn in_memory() -> Target {
        Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![FileDatabase {
                    alias: "memory".to_string(),
                    location: Location {
                        scheme: Scheme::Memory,
                        address: String::new(),
                    },
                }],
                optimize: false,
                remote: Remote {
                    cache_dir: std::env::temp_dir(),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: Vec::new(),
        }
    }

    /// Rows of `sql` on `session`.
    async fn rows_of(session: &mut dyn Session, sql: &str) -> Vec<Vec<Cell>> {
        let mut rows = session.execute(sql).await.unwrap();
        let mut read = Vec::new();
        while let Some(row) = rows.next_row().await.unwrap() {
            read.push(row);
        }
        read
    }

    #[tokio::test]
    async fn opens_in_the_time_zone_asked() {
        let options = OpenOptions {
            time_zone: Some("America/New_York".to_string()),
            ..OpenOptions::default()
        };
        let mut session = DRIVER.open(&in_memory(), options).await.unwrap();
        assert_eq!(
            rows_of(
                session.as_mut(),
                "SELECT current_setting('TimeZone'), TIMESTAMPTZ '2026-12-02 13:45:30+00'"
            )
            .await,
            [[
                Some("America/New_York".to_string()),
                Some("2026-12-02 08:45:30-05".to_string())
            ]]
        );
        session.close().await;
    }
}
