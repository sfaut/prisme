//! SQLite as an engine of the family held in files (`files::FileEngine`):
//! what it can do, the rules of its databases, and the opening of its main
//! database. The driver, the session and the catalog reader are those of
//! the family (`files::FilesDriver`), over the traits its connection
//! implements in `session`, `databases` and `catalog`.

use std::path::Path;

use prisme_dialects::Dialect;
use prisme_dialects::sqlite::pragmas::SESSION_PRAGMAS;
use prisme_dialects::write_kinds::kinds_of;
use rusqlite::Connection;

use super::MAIN_SCHEMA;
use super::databases::{connect, file_name};
use super::folder_files;
use super::statistics;
use crate::api::{
    Capabilities, ConnectorError, DialectOptions, Engine, FileDatabase, FileFormat, FilesAccess,
    FilesRules, Namespace, NamespaceLevel, OpenOptions, Settings, Target,
};
use crate::catalog::ObjectKind;
use crate::failure::ConnectFailure;
use crate::files::{FileEngine, FilesDriver};
use crate::flavor::Flavor;
use crate::location::Local;

/// Driver of SQLite.
pub(crate) static DRIVER: SqliteDriver = FilesDriver::new();

/// Driver of SQLite, embedded in Prisme.
pub(crate) type SqliteDriver = FilesDriver<SqliteFiles>;

/// Lexical settings of every SQLite session: double quotes delimit names,
/// and the backslash escapes nothing (`docs/reference/SQL-COMPARISON.md`,
/// section 6). The interface quotes names and writes its literals (CTE, `IN`
/// clause) accordingly.
const DIALECT_OPTIONS: DialectOptions = DialectOptions {
    ansi_quotes: true,
    no_backslash_escapes: true,
};

/// What SQLite can do. A session sees only the schemas of its connection,
/// without changing its current one: `main` stays first for the names it
/// does not qualify, after `temp`.
pub fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        cancellation: true,
        parallel_sessions: true,
        shared_mode: false,
        switch_namespace: false,
        reopened_levels: 0,
        attachments: true,
        namespace_levels: vec![NamespaceLevel::Schema],
        object_kinds: vec![ObjectKind::Table, ObjectKind::View, ObjectKind::SystemTable],
        object_depths: vec![1],
        server_kinds: Vec::new(),
        foreign_keys: true,
        triggers: true,
        case_sensitive_types: false,
        // The switches of the statements of the catalog in its dialects
        // (`prisme_dialects::write_kinds`, `crates/dialects/write_kinds.yaml`).
        write_kinds: kinds_of(&[Dialect::Sqlite]),
        notices: false,
        rows_estimate: true,
        execution_progress: false,
        session_settings: SESSION_PRAGMAS.map(String::from).to_vec(),
        files: Some(files_rules()),
        server: None,
        extensions: false,
    }
}

/// Rules of the databases of SQLite: the limit of the library
/// (`SQLITE_MAX_ATTACHED`), names compared without their case (ASCII),
/// `temp` holding the temporary tables. Its statements read CSV files,
/// through the module `csv` (decision 49).
fn files_rules() -> FilesRules {
    FilesRules {
        reserved_names: vec!["temp".to_string()],
        attached_max: Some(10),
        names_ignore_case: true,
        statistics: true,
        file_formats: vec![FileFormat::Csv],
        database_extensions: ["db", "sqlite", "sqlite3"].map(String::from).to_vec(),
    }
}

/// SQLite, an engine of the family held in files.
pub(crate) struct SqliteFiles;

impl FileEngine for SqliteFiles {
    type Connection = Connection;

    const ENGINE: Engine = Engine::Sqlite;
    const THREAD: &'static str = "prisme-sqlite";

    fn capabilities() -> Capabilities {
        capabilities()
    }

    fn rules() -> FilesRules {
        files_rules()
    }

    fn namespace(_target: &Target) -> Option<Namespace> {
        // The main database is the schema `main`, whatever its file.
        Some(Namespace::single(MAIN_SCHEMA))
    }

    fn flavor() -> Flavor {
        Flavor::Sqlite
    }

    fn version() -> String {
        rusqlite::version().to_string()
    }

    fn dialect_options() -> DialectOptions {
        DIALECT_OPTIONS
    }

    fn file_reading(path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError> {
        folder_files::file_reading(path, format)
    }

    /// SQLite keeps no time zone: only the mode counts.
    fn connect(
        main: &FileDatabase,
        local: &Local,
        _access: &FilesAccess,
        options: &OpenOptions,
        key: &str,
    ) -> Result<Connection, ConnectorError> {
        connect(&file_name(local, MAIN_SCHEMA, key), options.read_only).map_err(|error| {
            ConnectorError::Connect(ConnectFailure::opening(&main.location, &error))
        })
    }

    /// An empty file is an empty SQLite database.
    fn initialize(_path: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Refreshes the statistics of the local files of a query session whose
    /// settings ask for it (`FilesSettings::optimize`).
    fn opened(target: &Target, options: &OpenOptions) {
        if let Settings::Files(files) = &target.settings
            && options.refresh_statistics
            && files.optimize
        {
            statistics::refresh(files.databases.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use prisme_dialects::sqlite::files::file_uri;

    use super::*;
    use crate::api::TransactionState;
    use crate::api::{
        AttachedDatabase, DatabaseStatus, Driver, FileDatabase, FilesSettings, Session,
    };
    use crate::columns::Cell;
    use crate::location::LocationError;
    use crate::location::{Location, Remote, RemoteLimits, Scheme};

    /// Database `schema` of the file at `path`.
    fn file(schema: &str, path: &Path) -> FileDatabase {
        FileDatabase {
            alias: schema.to_string(),
            location: Location {
                scheme: Scheme::File,
                address: path.to_string_lossy().into_owned(),
            },
        }
    }

    /// Database `schema` in memory.
    fn memory(schema: &str) -> FileDatabase {
        FileDatabase {
            alias: schema.to_string(),
            location: Location {
                scheme: Scheme::Memory,
                address: String::new(),
            },
        }
    }

    /// Source of the databases `databases`, initialised by `init_statements`.
    fn target(databases: Vec<FileDatabase>, init_statements: &[&str]) -> Target {
        Target {
            engine: Engine::Sqlite,
            settings: Settings::Files(FilesSettings {
                databases,
                optimize: false,
                access: crate::api::FilesAccess::default(),
                remote: Remote {
                    cache_dir: std::env::temp_dir(),
                    limits: RemoteLimits::default(),
                },
            }),
            init_statements: init_statements.iter().map(ToString::to_string).collect(),
        }
    }

    /// Creates a database at `path` holding a table `t` of one row.
    fn create(path: &Path) {
        Connection::open(path)
            .unwrap()
            .execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES (1)")
            .unwrap();
    }

    /// Rows of `sql` on `session`.
    async fn rows_of(
        session: &mut dyn Session,
        sql: &str,
    ) -> Result<Vec<Vec<Cell>>, ConnectorError> {
        let mut rows = session.execute(sql).await?;
        let mut read = Vec::new();
        while let Some(row) = rows.next_row().await? {
            read.push(row);
        }
        Ok(read)
    }

    /// One cell of text.
    fn cell(text: &str) -> Cell {
        Some(text.to_string())
    }

    #[tokio::test]
    async fn attaches_the_databases_it_can_open_and_tells_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let main = folder.path().join("main.db");
        std::fs::File::create(&main).unwrap();
        let other = folder.path().join("other.db");
        create(&other);
        let text = folder.path().join("text.db");
        std::fs::write(&text, "x".repeat(200)).unwrap();
        let missing = folder.path().join("missing.db");
        let target = target(
            vec![
                file("main", &main),
                file("other", &other),
                file("gone", &missing),
                file("text", &text),
                memory("scratch"),
            ],
            &["PRAGMA foreign_keys = 1"],
        );
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        let info = session.info().clone();
        assert_eq!(info.flavor, Flavor::Sqlite);
        assert_eq!(info.version, rusqlite::version());
        assert_eq!(info.dialect_options, DIALECT_OPTIONS);
        let open = |bytes, journal: &str| DatabaseStatus::Open {
            bytes,
            journal_mode: journal.to_string(),
            read_only: false,
        };
        let statuses: Vec<(&str, &DatabaseStatus)> = info
            .databases
            .iter()
            .map(|state| (state.alias.as_str(), &state.status))
            .collect();
        assert_eq!(statuses[0], ("main", &open(0, "delete")));
        assert_eq!(statuses[1], ("other", &open(8192, "delete")));
        let not_found = DatabaseStatus::Unavailable {
            failure: ConnectFailure::FileNotFound {
                location: missing.to_string_lossy().into_owned(),
            },
        };
        assert_eq!(statuses[2], ("gone", &not_found));
        assert!(matches!(
            statuses[3].1,
            DatabaseStatus::Unavailable {
                failure: ConnectFailure::NotADatabase { .. }
            }
        ));
        assert_eq!(statuses[4], ("scratch", &open(0, "memory")));
        assert!(!missing.exists());

        let joined = "SELECT (SELECT count(*) FROM other.t), \
                      (SELECT count(*) FROM pragma_database_list WHERE name = 'text')";
        assert_eq!(
            rows_of(session.as_mut(), joined).await.unwrap(),
            [[cell("1"), cell("0")]]
        );
        assert_eq!(
            rows_of(session.as_mut(), "PRAGMA foreign_keys")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        session.close().await;
    }

    #[tokio::test]
    async fn refreshes_the_statistics_when_a_session_opens_if_asked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("main.db");
        create(&path);
        let analyzed = || {
            Connection::open(&path)
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name = 'sqlite_stat1'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap()
                == 1
        };
        let mut source = target(vec![file("main", &path)], &[]);
        let read_only = OpenOptions {
            read_only: true,
            ..OpenOptions::default()
        };
        let session = OpenOptions {
            refresh_statistics: true,
            ..read_only.clone()
        };

        // Asked by the opening only, or by the settings only: nothing.
        DRIVER
            .open(&source, session.clone())
            .await
            .unwrap()
            .close()
            .await;
        if let Settings::Files(files) = &mut source.settings {
            files.optimize = true;
        }
        DRIVER.open(&source, read_only).await.unwrap().close().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!analyzed());

        // Both: the statistics are written, the session being read-only.
        DRIVER.open(&source, session).await.unwrap().close().await;
        let started = std::time::Instant::now();
        while !analyzed() && started.elapsed() < Duration::from_secs(10) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(analyzed());
    }

    #[tokio::test]
    async fn tests_each_database_when_the_main_one_cannot_be_opened() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("missing.db");
        let other = folder.path().join("other.db");
        create(&other);
        let absent = folder.path().join("absent.db");
        let info = DRIVER
            .probe(
                &target(
                    vec![
                        file("main", &missing),
                        file("other", &other),
                        file("absent", &absent),
                    ],
                    &["PRAGMA foreign_keys = ON"],
                ),
                OpenOptions::default(),
            )
            .await
            .unwrap();
        let states: Vec<_> = info
            .databases
            .iter()
            .map(|state| (state.alias.as_str(), &state.location, &state.status))
            .collect();
        assert!(matches!(
            states[0],
            (
                "main",
                Location {
                    scheme: Scheme::File,
                    ..
                },
                DatabaseStatus::Unavailable {
                    failure: ConnectFailure::FileNotFound { .. }
                }
            )
        ));
        assert_eq!(
            states[0].1.address,
            missing.to_string_lossy(),
            "the main database keeps its own location"
        );
        assert!(matches!(
            states[1],
            ("other", _, DatabaseStatus::Open { .. })
        ));
        assert!(matches!(
            states[2],
            (
                "absent",
                _,
                DatabaseStatus::Unavailable {
                    failure: ConnectFailure::FileNotFound { .. }
                }
            )
        ));
        assert!(!missing.exists() && !absent.exists(), "nothing is created");
        assert!(matches!(
            DRIVER
                .probe(
                    &target(vec![file("main", &missing)], &["SELECT * FROM t"]),
                    OpenOptions::default()
                )
                .await,
            Err(ConnectorError::Init { .. })
        ));
    }

    #[tokio::test]
    async fn fails_to_open_when_the_main_database_cannot_be_read() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("missing.db");
        let open = async |databases, init: &[&str]| {
            DRIVER
                .open(&target(databases, init), OpenOptions::default())
                .await
                .err()
        };
        assert!(matches!(
            open(vec![file("main", &missing)], &[]).await,
            Some(ConnectorError::Connect(ConnectFailure::FileNotFound { .. }))
        ));
        let text = folder.path().join("text.db");
        std::fs::write(&text, "x".repeat(200)).unwrap();
        assert!(matches!(
            open(vec![file("main", &text)], &[]).await,
            Some(ConnectorError::Connect(ConnectFailure::NotADatabase { .. }))
        ));
        assert!(matches!(
            open(vec![memory("main")], &["SELECT * FROM missing"]).await,
            Some(ConnectorError::Init { .. })
        ));
    }

    #[tokio::test]
    async fn a_read_only_session_writes_in_none_of_its_databases() {
        let folder = tempfile::tempdir().unwrap();
        let main = folder.path().join("main.db");
        create(&main);
        let other = folder.path().join("other.db");
        create(&other);
        let target = target(vec![file("main", &main), file("other", &other)], &[]);
        let read_only = OpenOptions {
            read_only: true,
            ..OpenOptions::default()
        };
        let mut session = DRIVER.open(&target, read_only).await.unwrap();
        assert!(session.info().databases.iter().all(|state| matches!(
            state.status,
            DatabaseStatus::Open {
                read_only: true,
                ..
            }
        )));
        for sql in ["INSERT INTO t VALUES (2)", "INSERT INTO other.t VALUES (2)"] {
            assert!(session.execute(sql).await.is_err(), "{sql}");
        }
        session.close().await;
    }

    #[tokio::test]
    async fn opens_a_remote_database_read_only_from_its_copy() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("served.db");
        create(&path);
        let bytes = std::fs::read(&path).unwrap();
        let app = axum::Router::new().route(
            "/r.db",
            axum::routing::get(move || {
                let bytes = bytes.clone();
                async move { bytes }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let remote = FileDatabase {
            alias: "remote".to_string(),
            location: Location::parse(&format!("http://{address}/r.db")).unwrap(),
        };
        // A file attached to a main database in memory is read from the disk.
        let mut target = target(
            vec![memory("main"), remote.clone(), file("local", &path)],
            &[],
        );
        if let Settings::Files(files) = &mut target.settings {
            files.remote.cache_dir = folder.path().join("cache");
        }
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert!(matches!(
            session.info().databases[1].status,
            DatabaseStatus::Open {
                read_only: true,
                ..
            }
        ));
        assert_eq!(
            rows_of(session.as_mut(), "SELECT count(*) FROM remote.t")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        assert!(
            session
                .execute("INSERT INTO remote.t VALUES (2)")
                .await
                .is_err()
        );
        assert_eq!(
            rows_of(session.as_mut(), "SELECT count(*) FROM local.t")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        session.close().await;

        // The main database itself can be remote.
        if let Settings::Files(files) = &mut target.settings {
            files.databases = vec![FileDatabase {
                alias: "main".to_string(),
                ..remote
            }];
        }
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert!(session.execute("INSERT INTO t VALUES (2)").await.is_err());
        session.close().await;
    }

    #[tokio::test]
    async fn the_connections_of_a_session_share_its_databases_in_memory() {
        let target = target(vec![memory("main"), memory("scratch")], &[]);
        let shared = OpenOptions {
            session_key: Some("shared".to_string()),
            ..OpenOptions::default()
        };
        let mut first = DRIVER.open(&target, shared.clone()).await.unwrap();
        rows_of(first.as_mut(), "CREATE TABLE scratch.m (x)")
            .await
            .unwrap();
        let mut second = DRIVER.open(&target, shared).await.unwrap();
        assert!(
            rows_of(second.as_mut(), "SELECT x FROM scratch.m")
                .await
                .is_ok()
        );
        let mut alone = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        assert!(
            rows_of(alone.as_mut(), "SELECT x FROM scratch.m")
                .await
                .is_err()
        );
        for session in [first, second, alone] {
            session.close().await;
        }
    }

    #[tokio::test]
    async fn reaches_only_the_allowed_folders_and_its_databases() {
        let root = tempfile::tempdir().unwrap();
        let [databases, allowed, other] = ["databases", "allowed", "other"].map(|name| {
            let folder = root.path().join(name);
            std::fs::create_dir(&folder).unwrap();
            folder
        });
        for folder in [&allowed, &other] {
            std::fs::write(folder.join("t.csv"), "a\n1\n").unwrap();
            create(&folder.join("t.db"));
        }
        let [main, sales] = ["main.db", "sales.db"].map(|name| databases.join(name));
        create(&main);
        create(&sales);
        let mut restricted = target(
            vec![
                file("main", &main),
                file("sales", &sales),
                memory("scratch"),
            ],
            &[],
        );
        let Settings::Files(files) = &mut restricted.settings else {
            unreachable!()
        };
        files.access.allowed_folders = Some(vec![allowed.clone()]);
        let csv = |name: &str, folder: &Path| {
            format!(
                "CREATE VIRTUAL TABLE temp.{name} USING csv(filename = '{}', header = yes)",
                folder.join("t.csv").display()
            )
        };
        let attach = |name: &str, folder: &Path| {
            format!("ATTACH '{}' AS {name}", folder.join("t.db").display())
        };

        let mut session = DRIVER
            .open(&restricted, OpenOptions::default())
            .await
            .unwrap();
        // Its databases, in memory or out of the allowed folders, are open.
        assert_eq!(
            rows_of(session.as_mut(), "SELECT count(*) FROM sales.t")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        rows_of(session.as_mut(), &csv("inside", &allowed))
            .await
            .unwrap();
        assert_eq!(
            rows_of(session.as_mut(), "SELECT a FROM temp.inside")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        rows_of(session.as_mut(), &attach("near", &allowed))
            .await
            .unwrap();
        for refused in [csv("outside", &other), attach("far", &other)] {
            let error = rows_of(session.as_mut(), &refused).await;
            assert!(error.is_err(), "{refused}: {error:?}");
        }
        let state = session
            .attachments()
            .attach(&file("far", &other.join("t.db")))
            .await
            .unwrap();
        assert!(
            matches!(state.status, DatabaseStatus::Unavailable { .. }),
            "{state:?}"
        );

        // Without allowed folders, every file.
        let mut free = DRIVER
            .open(
                &target(vec![file("main", &main)], &[]),
                OpenOptions::default(),
            )
            .await
            .unwrap();
        rows_of(free.as_mut(), &csv("outside", &other))
            .await
            .unwrap();
        rows_of(free.as_mut(), &attach("far", &other))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn creates_an_empty_database() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new.db");
        let location = Location {
            scheme: Scheme::File,
            address: path.to_string_lossy().into_owned(),
        };
        DRIVER.create(&location).await.unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert!(matches!(
            DRIVER.create(&location).await,
            Err(LocationError::AlreadyExists { .. })
        ));
        let session = DRIVER
            .open(
                &target(vec![file("main", &path)], &[]),
                OpenOptions::default(),
            )
            .await;
        assert!(session.is_ok());
        assert!(matches!(
            crate::drivers::of(Engine::Mysql).create(&location).await,
            Err(LocationError::NotCreatable { .. })
        ));
    }

    #[tokio::test]
    async fn attaches_detaches_and_copies_a_database_for_the_session() {
        let folder = tempfile::tempdir().unwrap();
        let other = folder.path().join("other.db");
        create(&other);
        let mut session = DRIVER
            .open(&target(vec![memory("main")], &[]), OpenOptions::default())
            .await
            .unwrap();
        let state = session
            .attachments()
            .attach(&file("other", &other))
            .await
            .unwrap();
        assert!(matches!(state.status, DatabaseStatus::Open { .. }));
        let missing = folder.path().join("missing.db");
        let state = session
            .attachments()
            .attach(&file("gone", &missing))
            .await
            .unwrap();
        assert!(matches!(state.status, DatabaseStatus::Unavailable { .. }));
        assert_eq!(
            rows_of(session.as_mut(), "SELECT count(*) FROM other.t")
                .await
                .unwrap(),
            [[cell("1")]]
        );
        session.attachments().detach("other").await.unwrap();
        assert!(session.execute("SELECT * FROM other.t").await.is_err());
        assert!(session.attachments().detach("other").await.is_err());

        session
            .attachments()
            .attach(&memory("scratch"))
            .await
            .unwrap();
        rows_of(session.as_mut(), "CREATE TABLE scratch.m (x)")
            .await
            .unwrap();
        rows_of(session.as_mut(), "INSERT INTO scratch.m VALUES (7)")
            .await
            .unwrap();
        let copy = folder.path().join("copy.db");
        let location = Location {
            scheme: Scheme::File,
            address: copy.to_string_lossy().into_owned(),
        };
        session
            .attachments()
            .backup("scratch", &location)
            .await
            .unwrap();
        let copied: i64 = Connection::open(&copy)
            .unwrap()
            .query_row("SELECT count(*) FROM m", [], |row| row.get(0))
            .unwrap();
        assert_eq!(copied, 1);
        // A file that exists is refused, and left as it is.
        assert!(matches!(
            session.attachments().backup("scratch", &location).await,
            Err(ConnectorError::Location(
                LocationError::AlreadyExists { .. }
            ))
        ));
        assert!(
            session
                .attachments()
                .backup(
                    "nowhere",
                    &Location {
                        scheme: Scheme::File,
                        address: folder.path().join("none.db").to_string_lossy().into_owned(),
                    }
                )
                .await
                .is_err()
        );
        assert!(!folder.path().join("none.db").exists());
        session.close().await;
    }

    #[tokio::test]
    async fn follows_the_transaction_and_ends_the_session() {
        let mut session = DRIVER
            .open(&target(vec![memory("main")], &[]), OpenOptions::default())
            .await
            .unwrap();
        assert_eq!(
            session.transaction_state(false).await.unwrap(),
            TransactionState::None
        );
        rows_of(session.as_mut(), "BEGIN").await.unwrap();
        assert_eq!(
            session.transaction_state(true).await.unwrap(),
            TransactionState::Open
        );
        assert_eq!(
            session.current_namespace().await.unwrap(),
            Some(Namespace::single("main"))
        );
        session.canceller().terminate().await.unwrap();
        assert!(session.transaction_state(false).await.is_err());
        assert!(session.execute("SELECT 1").await.is_err());
        session.close().await;
    }

    #[tokio::test]
    async fn opens_only_on_the_main_schema() {
        let target = target(vec![memory("main")], &[]);
        let on = |name: &str| OpenOptions {
            namespace: Some(Namespace::single(name)),
            ..OpenOptions::default()
        };
        assert!(DRIVER.open(&target, on("main")).await.is_ok());
        assert!(matches!(
            DRIVER.open(&target, on("other")).await.err(),
            Some(ConnectorError::Unsupported(_))
        ));
    }

    #[tokio::test]
    async fn refuses_a_path_alone_on_a_main_database_in_memory() {
        let folder = tempfile::tempdir().unwrap();
        let sales = folder.path().join("sales.db");
        create(&sales);
        let path = sales.to_string_lossy().into_owned();
        let attach = format!("ATTACH '{path}' AS sales");

        // In memory: the path alone is refused, its URI reads the file.
        let in_memory = target(vec![memory("main")], &[]);
        let mut session = DRIVER
            .open(&in_memory, OpenOptions::default())
            .await
            .unwrap();
        let uri = match rows_of(session.as_mut(), &attach).await {
            Err(ConnectorError::AttachPathInMemory { path: refused, uri }) => {
                assert_eq!(refused, path);
                uri
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(uri, file_uri(&path, false));
        let attach_uri = format!("ATTACH '{uri}' AS sales");
        rows_of(session.as_mut(), &attach_uri).await.unwrap();
        let rows = rows_of(session.as_mut(), "SELECT a FROM sales.t")
            .await
            .unwrap();
        assert_eq!(rows, [[Some("1".to_string())]]);

        // On a file, the path alone reads the file.
        let main = folder.path().join("main.db");
        create(&main);
        let on_file = target(vec![file("main", &main)], &[]);
        let mut session = DRIVER.open(&on_file, OpenOptions::default()).await.unwrap();
        rows_of(session.as_mut(), &attach).await.unwrap();
        let rows = rows_of(session.as_mut(), "SELECT a FROM sales.t")
            .await
            .unwrap();
        assert_eq!(rows, [[Some("1".to_string())]]);
    }

    #[tokio::test]
    async fn lists_the_databases_attached_to_its_connection() {
        let folder = tempfile::tempdir().unwrap();
        let [main, other, extra] = ["main", "other", "extra"].map(|name| {
            let path = folder.path().join(format!("{name}.db"));
            create(&path);
            path
        });
        let target = target(
            vec![
                file("main", &main),
                file("other", &other),
                memory("scratch"),
            ],
            &[],
        );
        let mut session = DRIVER.open(&target, OpenOptions::default()).await.unwrap();
        rows_of(session.as_mut(), "ATTACH ':memory:' AS private")
            .await
            .unwrap();
        let sql = format!("ATTACH '{}' AS extra", extra.display());
        rows_of(session.as_mut(), &sql).await.unwrap();
        let listed = |databases: Vec<AttachedDatabase>| -> Vec<(String, Option<Location>)> {
            databases
                .into_iter()
                .map(|database| (database.alias, database.location))
                .collect()
        };
        let at = |database: FileDatabase| (database.alias, Some(database.location));
        assert_eq!(
            listed(session.attachments().databases().await.unwrap()),
            [
                at(file("main", &main)),
                at(file("other", &other)),
                at(memory("scratch")),
                ("private".to_string(), None),
                at(file("extra", &extra)),
            ]
        );

        // Detached by the session, then attached again in SQL on another file:
        // the location is that of the new file.
        session.attachments().detach("other").await.unwrap();
        rows_of(session.as_mut(), "DETACH extra").await.unwrap();
        let sql = format!("ATTACH '{}' AS other", extra.display());
        rows_of(session.as_mut(), &sql).await.unwrap();
        assert_eq!(
            listed(session.attachments().databases().await.unwrap()),
            [
                at(file("main", &main)),
                at(memory("scratch")),
                ("private".to_string(), None),
                at(file("other", &extra)),
            ]
        );
        session.close().await;
    }
}
