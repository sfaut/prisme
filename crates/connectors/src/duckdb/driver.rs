//! DuckDB as an engine of the family held in files (`files::FileEngine`):
//! what it can do, the rules of its databases, and the opening of its main
//! database in the instance of its key (`instances`). The driver, the
//! session and the catalog reader are those of the family
//! (`files::FilesDriver`), over the traits its connection implements in
//! `session`, `databases` and `catalog`.

use std::path::Path;

use duckdb_neo::environment::{Environment, StorageLocation};

use super::databases::{main_catalog, open_instance};
use super::instances;
use super::session::DuckdbConnection;
use super::values::texts;
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, FileDatabase, FileFormat, FilesAccess,
    FilesRules, Namespace, OpenOptions, Settings, Target,
};
use crate::failure::ConnectFailure;
use crate::files::{FileEngine, FilesDriver};
use crate::flavor::Flavor;
use crate::location::Local;
use crate::quoting::literal;

/// Driver of DuckDB.
pub(crate) static DRIVER: DuckdbDriver = FilesDriver::new();

/// Driver of DuckDB, embedded in Prisme.
pub(super) type DuckdbDriver = FilesDriver<DuckdbFiles>;

/// Schema a catalog of DuckDB opens on.
const MAIN_SCHEMA: &str = "main";

/// Lexical settings of every DuckDB session: double quotes delimit names,
/// and the backslash escapes nothing in a string
/// (`docs/reference/SQL-COMPARISON.md`, section 7).
const DIALECT_OPTIONS: DialectOptions = DialectOptions {
    ansi_quotes: true,
    no_backslash_escapes: true,
};

/// DuckDB, an engine of the family held in files.
pub(crate) struct DuckdbFiles;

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

    fn file_reading(path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError> {
        super::file_reading(path, format)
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
        access: &FilesAccess,
        options: &OpenOptions,
        key: &str,
    ) -> Result<DuckdbConnection, ConnectorError> {
        let read_only = options.read_only;
        let name = main.alias.clone();
        let key = match local {
            Local::File { path, .. } => {
                let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                format!("file:{}", path.display())
            }
            Local::Memory => options.source_key.as_deref().unwrap_or(key).to_string(),
        };
        let (instance, connection) = instances::connect(&key, read_only, |environment| {
            open_instance(environment, local, &name, read_only, access)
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
            instance,
            main: name,
            zoned_text: options.zoned_text,
        })
    }

    fn opened(_target: &Target, _options: &OpenOptions) {
        //
    }

    /// An empty file is not a DuckDB database
    /// (`docs/reference/SQL-COMPARISON.md`, section 7): it gives way to the
    /// database DuckDB writes there, at once checkpointed and closed.
    fn initialize(path: &Path) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|error| error.to_string())?;
        let environment = Environment::new().map_err(|error| error.to_string())?;
        environment
            .open(StorageLocation::OnDisk(path.to_string_lossy().into_owned()))
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Driver, ExtensionState, FileFormat, FilesSettings, Session};
    use crate::catalog::ColumnInfo;
    use crate::columns::Cell;
    use crate::location::{Location, LocationError, Remote, RemoteLimits, Scheme};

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
                access: FilesAccess::default(),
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

    /// Rows of `sql` on `session`, or the message of its error.
    async fn outcome_of(session: &mut dyn Session, sql: &str) -> Result<Vec<Vec<Cell>>, String> {
        let mut rows = session
            .execute(sql)
            .await
            .map_err(|error| error.to_string())?;
        let mut read = Vec::new();
        while let Some(row) = rows.next_row().await.map_err(|error| error.to_string())? {
            read.push(row);
        }
        Ok(read)
    }

    #[tokio::test]
    async fn creates_a_database_that_a_session_opens() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("shop.duckdb");
        let location = Location {
            scheme: Scheme::File,
            address: path.to_string_lossy().into_owned(),
        };
        DRIVER.create(&location).await.unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
        // A file that exists is refused, and left as it is.
        assert!(matches!(
            DRIVER.create(&location).await,
            Err(LocationError::AlreadyExists { .. })
        ));
        let target = Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![FileDatabase {
                    alias: "shop".to_string(),
                    location: location.clone(),
                }],
                optimize: false,
                access: FilesAccess::default(),
                remote: Remote {
                    cache_dir: folder.path().join("cache"),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: Vec::new(),
        };
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert_eq!(
            outcome_of(session.as_mut(), "SELECT current_database()").await,
            Ok(vec![vec![Some("shop".to_string())]])
        );
        session.close().await;
        // A missing folder: nothing is left.
        let lost = Location {
            scheme: Scheme::File,
            address: folder
                .path()
                .join("missing")
                .join("x.duckdb")
                .to_string_lossy()
                .into_owned(),
        };
        assert!(DRIVER.create(&lost).await.is_err());
    }

    #[tokio::test]
    async fn reaches_only_the_allowed_folders_and_its_databases() {
        let root = tempfile::tempdir().unwrap();
        let [databases, allowed, other, extensions, secrets] =
            ["databases", "allowed", "other", "extensions", "secrets"].map(|name| {
                let folder = root.path().join(name);
                std::fs::create_dir(&folder).unwrap();
                folder
            });
        std::fs::write(allowed.join("in.csv"), "a\n1\n").unwrap();
        std::fs::write(other.join("out.csv"), "a\n2\n").unwrap();
        let path = databases.join("shop.duckdb");
        drop(
            duckdb_neo::environment::Environment::new()
                .unwrap()
                .open(duckdb_neo::environment::StorageLocation::OnDisk(
                    path.to_string_lossy().into_owned(),
                ))
                .unwrap(),
        );
        let target = Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![FileDatabase {
                    alias: "shop".to_string(),
                    location: Location {
                        scheme: Scheme::File,
                        address: path.to_string_lossy().into_owned(),
                    },
                }],
                optimize: false,
                access: FilesAccess {
                    extensions_dir: Some(extensions.clone()),
                    secrets_dir: Some(secrets.clone()),
                    allowed_folders: Some(vec![allowed.clone()]),
                    install_extensions: false,
                },
                remote: Remote {
                    cache_dir: root.path().join("cache"),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: Vec::new(),
        };
        let csv = |folder: &std::path::Path, file: &str| {
            format!(
                "SELECT a FROM read_csv('{}')",
                folder.join(file).to_string_lossy()
            )
        };
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        outcome_of(session.as_mut(), "CREATE TABLE t AS SELECT 1 AS a")
            .await
            .unwrap();
        assert_eq!(
            outcome_of(session.as_mut(), &csv(&allowed, "in.csv")).await,
            Ok(vec![vec![Some("1".to_string())]])
        );
        let refused = outcome_of(session.as_mut(), &csv(&other, "out.csv")).await;
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(
            outcome_of(
                session.as_mut(),
                "SELECT current_setting('extension_directory'), \
                 current_setting('secret_directory'), \
                 current_setting('autoinstall_known_extensions')"
            )
            .await,
            Ok(vec![vec![
                Some(extensions.to_string_lossy().into_owned()),
                Some(secrets.to_string_lossy().into_owned()),
                Some("false".to_string())
            ]])
        );
        // A second session on the file shares the instance, restricted.
        let mut second = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert_eq!(
            outcome_of(second.as_mut(), "SELECT count(*) FROM t").await,
            Ok(vec![vec![Some("1".to_string())]])
        );
        second.close().await;
        session.close().await;
    }

    #[tokio::test]
    async fn shares_a_database_in_memory_between_the_sessions_of_a_source() {
        let on = |session: &str, source: Option<&str>| OpenOptions {
            session_key: Some(session.to_string()),
            source_key: source.map(str::to_string),
            ..OpenOptions::default()
        };
        let mut first = DRIVER
            .open(&in_memory(), on("one", Some("source-shared")))
            .await
            .unwrap();
        outcome_of(first.as_mut(), "CREATE TABLE t AS SELECT 1 AS a")
            .await
            .unwrap();
        // Another session of the same source sees the table.
        let mut second = DRIVER
            .open(&in_memory(), on("two", Some("source-shared")))
            .await
            .unwrap();
        assert_eq!(
            outcome_of(second.as_mut(), "SELECT a FROM t").await,
            Ok(vec![vec![Some("1".to_string())]])
        );
        // A session without the key of the source has its own database.
        let mut alone = DRIVER.open(&in_memory(), on("three", None)).await.unwrap();
        assert!(outcome_of(alone.as_mut(), "SELECT a FROM t").await.is_err());
        for session in [first, second, alone] {
            session.close().await;
        }
    }

    #[tokio::test]
    async fn opens_databases_in_memory_in_a_read_only_session() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("shop.duckdb");
        std::fs::File::create(&path).unwrap();
        DuckdbFiles::initialize(&path).unwrap();
        let file = Location::parse(&path.to_string_lossy()).unwrap();
        let mut target = in_memory();
        let Settings::Files(files) = &mut target.settings else {
            unreachable!("a source held in files");
        };
        let database = |alias: &str, location: &Location| FileDatabase {
            alias: alias.to_string(),
            location: location.clone(),
        };
        let memory = files.databases[0].location.clone();
        files.databases.push(database("scratch", &memory));
        files.databases.push(database("shop", &file));
        let mut writer = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        outcome_of(writer.as_mut(), "CREATE TABLE shop.t AS SELECT 1 AS a")
            .await
            .unwrap();
        writer.close().await;

        let read_only = OpenOptions {
            read_only: true,
            ..OpenOptions::default()
        };
        let mut reader = DRIVER.open(&target, read_only).await.unwrap();
        assert_eq!(
            rows_of(
                reader.as_mut(),
                "SELECT database_name, readonly FROM duckdb_databases() WHERE NOT internal \
                 ORDER BY database_name"
            )
            .await,
            [
                [Some("memory".to_string()), Some("false".to_string())],
                [Some("scratch".to_string()), Some("false".to_string())],
                [Some("shop".to_string()), Some("true".to_string())],
            ]
        );
        assert!(
            outcome_of(reader.as_mut(), "INSERT INTO shop.t VALUES (2)")
                .await
                .is_err()
        );
        reader.close().await;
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

    #[tokio::test]
    async fn tells_the_share_of_a_running_query() {
        let mut session = DRIVER
            .open(&in_memory(), OpenOptions::default())
            .await
            .unwrap();
        assert!(session.info().capabilities.execution_progress);
        let reader = session.progress_reader();
        assert_eq!(reader.read().await, None, "nothing runs yet");
        let watcher = tokio::spawn(async move {
            let mut shares = Vec::new();
            for _ in 0..40 {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                if let Some(progress) = reader.read().await {
                    shares.push(progress);
                }
            }
            shares
        });
        rows_of(
            session.as_mut(),
            "SELECT count(*) FROM range(100000000) WHERE range % 7 = 0",
        )
        .await;
        let shares = watcher.await.unwrap();
        assert!(
            shares.iter().any(|progress| progress
                .fraction
                .is_some_and(|share| share > 0.0 && share < 1.0)
                && progress.stage.is_none()),
            "{shares:?}"
        );
        assert_eq!(
            session.progress_reader().read().await,
            None,
            "the query ended"
        );
        session.close().await;
    }

    /// A source in memory whose extensions are those of `folder`.
    fn with_extensions(folder: &Path) -> Target {
        let mut target = in_memory();
        if let Settings::Files(files) = &mut target.settings {
            files.access.extensions_dir = Some(folder.to_path_buf());
        }
        target
    }

    #[tokio::test]
    async fn reads_the_columns_of_the_files_it_reads() {
        let folder = tempfile::tempdir().unwrap();
        let csv = folder.path().join("ventes d'été.csv");
        std::fs::write(&csv, "id,produit\n1,pomme\n2,poire\n").unwrap();
        let parquet = folder.path().join("ventes.parquet");
        let mut session = DRIVER
            .open(&with_extensions(folder.path()), OpenOptions::default())
            .await
            .unwrap();
        rows_of(
            session.as_mut(),
            &format!(
                "COPY (SELECT 1::INTEGER AS id, 'a' AS nom) TO '{}'",
                parquet.display()
            ),
        )
        .await;
        let mut files = session.files();
        let columns = |columns: Vec<ColumnInfo>| -> Vec<(String, String)> {
            columns
                .into_iter()
                .map(|column| (column.name, column.column_type))
                .collect()
        };
        assert_eq!(
            columns(files.columns(&csv, FileFormat::Csv).await.unwrap()),
            [("id", "BIGINT"), ("produit", "VARCHAR")].map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert_eq!(
            columns(files.columns(&parquet, FileFormat::Parquet).await.unwrap()),
            [("id", "INTEGER"), ("nom", "VARCHAR")].map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert!(
            files
                .columns(&folder.path().join("absent.csv"), FileFormat::Csv)
                .await
                .is_err()
        );
        // Read as they are; Excel needs its extension, absent from a new
        // folder of extensions.
        assert_eq!(
            files.missing_extension(FileFormat::Csv).await.unwrap(),
            None
        );
        assert_eq!(
            files.missing_extension(FileFormat::Excel).await.unwrap(),
            Some("excel".to_string())
        );
        drop(files);
        session.close().await;
    }

    /// A source of one database file in `root`, restricted to its folder
    /// `data`, its extensions in its folder `extensions`, installed at the
    /// opening if `install`.
    fn restricted(root: &Path, install: bool) -> Target {
        let data = root.join("data");
        std::fs::create_dir_all(&data).unwrap();
        let path = root.join("main.duckdb");
        drop(
            Environment::new()
                .unwrap()
                .open(StorageLocation::OnDisk(path.to_string_lossy().into_owned()))
                .unwrap(),
        );
        Target {
            engine: Engine::Duckdb,
            settings: Settings::Files(FilesSettings {
                databases: vec![FileDatabase {
                    alias: "main".to_string(),
                    location: Location {
                        scheme: Scheme::File,
                        address: path.to_string_lossy().into_owned(),
                    },
                }],
                optimize: false,
                access: FilesAccess {
                    extensions_dir: Some(root.join("extensions")),
                    secrets_dir: Some(root.join("secrets")),
                    allowed_folders: Some(vec![data]),
                    install_extensions: install,
                },
                remote: Remote {
                    cache_dir: root.join("cache"),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: Vec::new(),
        }
    }

    #[tokio::test]
    async fn tells_a_missing_extension_of_a_restricted_source_without_installing_it() {
        let root = tempfile::tempdir().unwrap();
        let target = restricted(root.path(), false);
        let csv = root.path().join("data").join("ventes.csv");
        std::fs::write(&csv, "id\n1\n").unwrap();
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        let mut files = session.files();
        // The restriction hides the folder of the extensions, not the
        // catalog: the answer comes all the same.
        assert_eq!(
            files.missing_extension(FileFormat::Excel).await.unwrap(),
            Some("excel".to_string())
        );
        assert_eq!(
            files.missing_extension(FileFormat::Csv).await.unwrap(),
            None
        );
        assert_eq!(files.columns(&csv, FileFormat::Csv).await.unwrap().len(), 1);
        drop(files);
        session.close().await;
        assert!(
            !root.path().join("extensions").exists(),
            "nothing installed"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn restricts_a_shared_instance_once_when_its_sessions_open_together() {
        for _ in 0..10 {
            let root = tempfile::tempdir().unwrap();
            let target = restricted(root.path(), false);
            let opened = futures_util::future::join_all(
                (0..4).map(|_| DRIVER.open(&target, OpenOptions::default())),
            )
            .await;
            for session in opened {
                session.unwrap().close().await;
            }
        }
    }

    #[tokio::test]
    async fn lists_the_extensions_of_a_restricted_instance() {
        let root = tempfile::tempdir().unwrap();
        let target = restricted(root.path(), false);
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        // duckdb_extensions() itself is refused once restricted: the list
        // comes from the instance.
        assert!(
            outcome_of(session.as_mut(), "SELECT * FROM duckdb_extensions()")
                .await
                .is_err()
        );
        let listed = session.extensions().list().await.unwrap();
        let state_of = |name: &str| {
            listed
                .iter()
                .find(|extension| extension.name == name)
                .map(|extension| (extension.state, extension.built_in))
        };
        assert_eq!(state_of("json"), Some((ExtensionState::Loaded, true)));
        assert_eq!(state_of("excel"), Some((ExtensionState::Available, false)));
        // A second session of the instance finds the same list.
        let mut second = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert_eq!(second.extensions().list().await.unwrap(), listed);
        second.close().await;
        session.close().await;
    }

    #[tokio::test]
    #[ignore = "downloads the extension excel from the repository of DuckDB"]
    async fn installs_and_loads_excel_before_the_restriction() {
        let root = tempfile::tempdir().unwrap();
        // Switch Extensions on: installed, then loaded, at the opening.
        let mut session = DRIVER
            .open(&restricted(root.path(), true), OpenOptions::default())
            .await
            .unwrap();
        let workbook = root.path().join("data").join("budget.xlsx");
        rows_of(
            session.as_mut(),
            &format!(
                "COPY (SELECT 1 AS id, 'Ada' AS nom) TO '{}' (FORMAT xlsx, HEADER true)",
                workbook.display()
            ),
        )
        .await;
        let mut files = session.files();
        assert_eq!(
            files.missing_extension(FileFormat::Excel).await.unwrap(),
            None
        );
        let names: Vec<String> = files
            .columns(&workbook, FileFormat::Excel)
            .await
            .unwrap()
            .into_iter()
            .map(|column| column.name)
            .collect();
        assert_eq!(names, ["id", "nom"]);
        drop(files);
        session.close().await;

        // Switch off, the extension installed: loaded all the same.
        let other = tempfile::tempdir().unwrap();
        let mut target = restricted(other.path(), false);
        if let Settings::Files(files) = &mut target.settings {
            files.access.extensions_dir = Some(root.path().join("extensions"));
        }
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert_eq!(
            session
                .files()
                .missing_extension(FileFormat::Excel)
                .await
                .unwrap(),
            None
        );
        session.close().await;
    }
}
