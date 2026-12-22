//! The tests of the contract suite, generic over the `Fixture` of an engine:
//! each one opens sessions through the driver of the registry and uses only
//! the traits of `prisme_connectors::api`.

use std::time::{Duration, Instant};

use prisme_connectors::api::{
    AttachedDatabase, ConnectorError, DatabaseStatus, ExtensionState, FileDatabase, FileFormat,
    Namespace, OpenOptions, Session, Settings, Target, TransactionState,
};
use prisme_connectors::catalog::ObjectKind;
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_dialects::verb::StatementVerb;

/// What the suite needs to know of an engine, and of one of its sources.
pub(super) trait Fixture {
    /// Name of the source in the messages of the failures.
    fn name(&self) -> String;

    /// Flavor the source must tell.
    fn flavor(&self) -> Flavor;

    /// Runs `test` on a source of its own, empty, created again for it,
    /// opened on its namespace; a second namespace, empty too, is given for
    /// the engines that change namespaces.
    async fn with_source(&self, name: &str, test: impl AsyncFnOnce(Target, Namespace));

    /// A new database `alias`, a file of `folder` that the engine opens,
    /// for an engine held in files.
    fn new_database(&self, folder: &std::path::Path, alias: &str) -> FileDatabase;

    /// Statement that runs long enough to be stopped (30 seconds at least).
    fn long_statement(&self) -> &'static str;

    /// Statement that reads and leaves a notice (a warning), for an engine
    /// that tells them (`Capabilities::notices`); `None` for another one.
    fn noticed_statement(&self) -> Option<&'static str>;

    /// Statement that computes the statistics of the table `t`, from which
    /// the catalog estimates its rows (`Capabilities::rows_estimate`).
    fn analyze_statement(&self) -> &'static str;

    /// Statement that creates the table `t`, a number `id` and a text `label`
    /// that accepts NULL.
    fn table_statement(&self) -> &'static str {
        "CREATE TABLE t (id INTEGER, label VARCHAR(20))"
    }

    /// Statement of one row: the byte strings `00`, `01`, `07`, `FF` and
    /// `abc`, then the text `abc`, of a binary collation where the engine
    /// has one; `None` for an engine without a type of bytes.
    fn bytes_statement(&self) -> Option<&'static str>;

    /// Statements that create the table `b` whose column `v`, a bit field
    /// of 8 bits, holds 7; none for an engine without bit fields.
    fn bits_table(&self) -> &'static [&'static str];
}

/// Opens a session on `target` through the driver of its engine.
async fn open(target: &Target, options: OpenOptions) -> Box<dyn Session> {
    drivers::of(target.engine)
        .open(target, options)
        .await
        .unwrap_or_else(|error| panic!("cannot open a session: {error}"))
}

/// Runs `sql` and reads its rows to the end.
async fn rows_of(session: &mut dyn Session, sql: &str) -> Vec<Vec<Option<String>>> {
    let mut stream = session.execute(sql).await.unwrap();
    let mut rows = Vec::new();
    while let Some(row) = stream.next_row().await.unwrap() {
        rows.push(row);
    }
    stream.discard().await;
    rows
}

/// Runs `sql`, a statement without rows, and returns its outcome.
async fn run(session: &mut dyn Session, sql: &str, verb: StatementVerb) -> Option<u64> {
    let mut stream = session.execute(sql).await.unwrap();
    assert!(stream.columns().is_empty(), "{sql}");
    assert_eq!(stream.next_row().await.unwrap(), None, "{sql}");
    let outcome = stream.outcome(verb);
    stream.discard().await;
    outcome.affected
}

/// Creates the table `t` with two rows.
async fn fill(fixture: &impl Fixture, session: &mut dyn Session) {
    run(session, fixture.table_statement(), StatementVerb::Other).await;
    let affected = run(
        session,
        "INSERT INTO t VALUES (1, 'clé €'), (2, NULL)",
        StatementVerb::Insert,
    )
    .await;
    assert_eq!(affected, Some(2));
}

/// The driver tests the source and tells its identity, the same as an open
/// session tells; the capabilities are those of the engine.
pub(super) async fn probes_the_source(fixture: &impl Fixture) {
    fixture
        .with_source("probes", async |target, _| {
            let driver = drivers::of(target.engine);
            let info = driver.probe(&target).await.unwrap();
            assert_eq!(info.flavor, fixture.flavor(), "{}", fixture.name());
            assert_eq!(info.capabilities, driver.capabilities());
            assert!(!info.version.is_empty());
            let session = open(&target, OpenOptions::default()).await;
            assert_eq!(session.info(), &info, "{}", fixture.name());
            session.close().await;
        })
        .await;
}

/// The main database of a source held in files takes the name its engine
/// gives it, the first level of the namespace of its sessions, whatever its
/// settings say (`docs/ROADMAP-DUCKDB.md`, decision 39).
pub(super) async fn names_the_main_database_by_its_engine(fixture: &impl Fixture) {
    fixture
        .with_source("main_name", async |mut target, _| {
            let driver = drivers::of(target.engine);
            let Settings::Files(files) = &mut target.settings else {
                return;
            };
            files.databases[0].alias = "typed_by_the_user".to_string();
            let expected = driver.namespace(&target).unwrap().0[0].clone();
            let info = driver.probe(&target).await.unwrap();
            let main = &info.databases[0];
            assert_eq!(main.alias, expected, "{}", fixture.name());
        })
        .await;
}

/// A write tells its rows; a read gives its columns and its rows, text and
/// NULL as they are.
pub(super) async fn streams_rows_and_reports_writes(fixture: &impl Fixture) {
    fixture
        .with_source("streams", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            fill(fixture, session.as_mut()).await;
            let mut stream = session
                .execute("SELECT id, label FROM t ORDER BY id")
                .await
                .unwrap();
            let names: Vec<&str> = stream
                .columns()
                .iter()
                .map(|column| column.name.as_str())
                .collect();
            assert_eq!(names, ["id", "label"], "{}", fixture.name());
            assert!(stream.columns()[0].right_aligned);
            assert!(!stream.columns()[1].right_aligned);
            let mut rows = Vec::new();
            while let Some(row) = stream.next_row().await.unwrap() {
                rows.push(row);
            }
            stream.discard().await;
            assert_eq!(
                rows,
                [
                    [Some("1".to_string()), Some("clé €".to_string())],
                    [Some("2".to_string()), None],
                ]
            );
            session.close().await;
        })
        .await;
}

/// Bytes and bits come in the neutral forms of their column, whatever their
/// value (`prisme_connectors::columns`): bytes always in hexadecimal, even
/// those that read as UTF-8, bits as binary digits at the width of their
/// type; a text of a binary collation stays a text.
pub(super) async fn writes_bytes_and_bits_alike(fixture: &impl Fixture) {
    fixture
        .with_source("bytes", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            if let Some(sql) = fixture.bytes_statement() {
                assert_eq!(
                    rows_of(session.as_mut(), sql).await,
                    [["0x00", "0x01", "0x07", "0xFF", "0x616263", "abc"]
                        .map(|text| Some(text.into()))],
                    "{}",
                    fixture.name()
                );
            }
            if !fixture.bits_table().is_empty() {
                for sql in fixture.bits_table() {
                    rows_of(session.as_mut(), sql).await;
                }
                let rows = rows_of(session.as_mut(), "SELECT v FROM b").await;
                assert_eq!(rows, [[Some("00000111".to_string())]], "{}", fixture.name());
            }
            session.close().await;
        })
        .await;
}

/// A failed statement gives the text of the source, and the session goes on.
pub(super) async fn fails_a_statement_and_stays_usable(fixture: &impl Fixture) {
    fixture
        .with_source("fails", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let failed = match session.execute("SELECT * FROM missing_table").await {
                Ok(_) => panic!("{}: a missing table is read", fixture.name()),
                Err(error) => error,
            };
            assert!(
                matches!(failed, ConnectorError::Query(_)),
                "{}: {failed:?}",
                fixture.name()
            );
            assert!(failed.cause().to_string().contains("missing_table"));
            assert_eq!(
                rows_of(session.as_mut(), "SELECT 1").await,
                [[Some("1".to_string())]]
            );
            session.close().await;
        })
        .await;
}

/// The session of an engine with transactions tells when a transaction
/// opens and ends, and a rollback undoes its writes.
pub(super) async fn follows_the_transaction(fixture: &impl Fixture) {
    fixture
        .with_source("transaction", async |target, _| {
            if !drivers::of(target.engine).capabilities().transactions {
                return;
            }
            let mut session = open(&target, OpenOptions::default()).await;
            fill(fixture, session.as_mut()).await;
            let state = async |session: &mut dyn Session, check| {
                session.transaction_state(check).await.unwrap()
            };
            assert_eq!(state(session.as_mut(), false).await, TransactionState::None);
            run(session.as_mut(), "BEGIN", StatementVerb::Other).await;
            run(session.as_mut(), "DELETE FROM t", StatementVerb::Delete).await;
            assert_eq!(state(session.as_mut(), false).await, TransactionState::Open);
            run(session.as_mut(), "ROLLBACK", StatementVerb::Other).await;
            assert_eq!(state(session.as_mut(), true).await, TransactionState::None);
            assert_eq!(
                rows_of(session.as_mut(), "SELECT COUNT(*) FROM t").await,
                [[Some("2".to_string())]]
            );
            session.close().await;
        })
        .await;
}

/// The canceller of an engine with cancellation stops a long statement from
/// another task; the session goes on. Interrupted, a statement may end with
/// an error or with a result, depending on the moment: only the duration
/// counts. Another engine refuses the stop with `Unsupported`.
pub(super) async fn interrupts_a_statement_and_stays_usable(fixture: &impl Fixture) {
    fixture
        .with_source("interrupts", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let canceller = session.canceller();
            if !session.info().capabilities.cancellation {
                let refused = canceller.interrupt().await;
                assert!(
                    matches!(refused, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
                session.close().await;
                return;
            }
            let stopping = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                canceller.interrupt().await.unwrap();
            });
            let started = Instant::now();
            if let Ok(mut stream) = session.execute(fixture.long_statement()).await {
                while let Ok(Some(_)) = stream.next_row().await {}
                stream.discard().await;
            }
            stopping.await.unwrap();
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{}",
                fixture.name()
            );
            assert_eq!(
                rows_of(session.as_mut(), "SELECT 1").await,
                [[Some("1".to_string())]]
            );
            session.close().await;
        })
        .await;
}

/// The canceller of an engine with cancellation ends the session: a long
/// statement stops, and the next one fails; ended before its statement,
/// the session runs it no more. Another engine refuses with `Unsupported`.
pub(super) async fn terminates_the_session(fixture: &impl Fixture) {
    fixture
        .with_source("terminates", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let canceller = session.canceller();
            if !session.info().capabilities.cancellation {
                let refused = canceller.terminate().await;
                assert!(
                    matches!(refused, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
                session.close().await;
                return;
            }

            // During the statement.
            let stopping = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                canceller.terminate().await.unwrap();
            });
            let started = Instant::now();
            if let Ok(mut stream) = session.execute(fixture.long_statement()).await {
                while let Ok(Some(_)) = stream.next_row().await {}
                stream.discard().await;
            }
            stopping.await.unwrap();
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{}",
                fixture.name()
            );
            assert!(
                session.execute("SELECT 1").await.is_err(),
                "{}",
                fixture.name()
            );
            session.close().await;

            // Before the statement.
            let mut session = open(&target, OpenOptions::default()).await;
            session.canceller().terminate().await.unwrap();
            assert!(
                session.execute(fixture.long_statement()).await.is_err(),
                "{}",
                fixture.name()
            );
            session.close().await;
        })
        .await;
}

/// The progress reader of an engine with `execution_progress` tells how
/// far a long statement has gone while it runs (a share from 0 to 1, a
/// stage, what it read), and nothing once it has ended; that of another engine
/// never tells anything.
pub(super) async fn tells_the_progress_of_a_statement(fixture: &impl Fixture) {
    fixture
        .with_source("progress", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let told = session.info().capabilities.execution_progress;
            let reader = session.progress_reader();
            let canceller = session.canceller();
            let watching = tokio::spawn(async move {
                let mut readings = Vec::new();
                for _ in 0..8 {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    readings.push(reader.read().await);
                }
                // A stop of the engine ends the statement sooner.
                let _ = canceller.interrupt().await;
                readings
            });
            if let Ok(mut stream) = session.execute(fixture.long_statement()).await {
                while let Ok(Some(_)) = stream.next_row().await {}
                stream.discard().await;
            }
            let readings = watching.await.unwrap();
            let name = fixture.name();
            if told {
                assert!(readings.iter().any(Option::is_some), "{name}: {readings:?}");
            } else {
                assert!(readings.iter().all(Option::is_none), "{name}: {readings:?}");
            }
            for progress in readings.iter().flatten() {
                assert!(
                    progress.fraction.is_some()
                        || progress.stage.is_some()
                        || progress.read.is_some(),
                    "{name}: {progress:?}"
                );
                if let Some(share) = progress.fraction {
                    assert!((0.0..=1.0).contains(&share), "{name}: {progress:?}");
                }
            }
            assert_eq!(
                session.progress_reader().read().await,
                None,
                "{name}: the statement ended"
            );
            session.close().await;
        })
        .await;
}

/// A read-only session reads, and the source refuses its writes.
pub(super) async fn refuses_writes_when_read_only(fixture: &impl Fixture) {
    fixture
        .with_source("read_only", async |target, _| {
            let mut writer = open(&target, OpenOptions::default()).await;
            fill(fixture, writer.as_mut()).await;
            writer.close().await;

            let read_only = OpenOptions {
                read_only: true,
                ..OpenOptions::default()
            };
            let mut reader = open(&target, read_only).await;
            assert_eq!(
                rows_of(reader.as_mut(), "SELECT COUNT(*) FROM t").await,
                [[Some("2".to_string())]]
            );
            let refused = reader.execute("DELETE FROM t WHERE id > 0").await.is_err();
            assert!(refused, "{}: a write passes", fixture.name());
            reader.close().await;
        })
        .await;
}

/// A closed session has released its source: a session of the other mode
/// opens on it at once. DuckDB opens one instance per file and mode, and
/// refuses a file another instance of the process holds: a close that
/// returned before its thread dropped the instance failed the next opening
/// now and then. Repeated, so that the race would show.
pub(super) async fn releases_the_source_when_closed(fixture: &impl Fixture) {
    fixture
        .with_source("released", async |target, _| {
            let mut writer = open(&target, OpenOptions::default()).await;
            fill(fixture, writer.as_mut()).await;
            writer.close().await;
            let read_only = OpenOptions {
                read_only: true,
                ..OpenOptions::default()
            };
            for _ in 0..20 {
                let mut reader = open(&target, read_only.clone()).await;
                assert_eq!(
                    rows_of(reader.as_mut(), "SELECT COUNT(*) FROM t").await,
                    [[Some("2".to_string())]]
                );
                reader.close().await;
                let mut writer = open(&target, OpenOptions::default()).await;
                assert_eq!(
                    rows_of(writer.as_mut(), "SELECT COUNT(*) FROM t").await,
                    [[Some("2".to_string())]]
                );
                writer.close().await;
            }
        })
        .await;
}

/// A session opens on the namespace of its options, else on that of its
/// settings; an engine that does not change namespaces refuses another one
/// with `Unsupported`.
pub(super) async fn opens_on_a_namespace(fixture: &impl Fixture) {
    fixture
        .with_source("namespace", async |target, other| {
            let mut session = open(&target, OpenOptions::default()).await;
            assert_eq!(
                session.current_namespace().await.unwrap(),
                drivers::of(target.engine).namespace(&target),
                "{}",
                fixture.name()
            );
            session.close().await;

            let elsewhere = OpenOptions {
                namespace: Some(other.clone()),
                ..OpenOptions::default()
            };
            let driver = drivers::of(target.engine);
            if driver.capabilities().switch_namespace {
                let mut session = open(&target, elsewhere).await;
                assert_eq!(session.current_namespace().await.unwrap(), Some(other));
                session.close().await;
            } else {
                let refused = driver.open(&target, elsewhere).await;
                assert!(
                    matches!(refused, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
            }
        })
        .await;
}

/// An engine with attachments lists the databases attached to a session,
/// those of its settings, each at its location; another refuses it with
/// `Unsupported`.
pub(super) async fn lists_the_attached_databases(fixture: &impl Fixture) {
    fixture
        .with_source("attached", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let listed = session.attachments().databases().await;
            match &target.settings {
                Settings::Files(files) if drivers::of(target.engine).capabilities().attachments => {
                    let expected: Vec<AttachedDatabase> = files
                        .databases
                        .iter()
                        .map(|database| AttachedDatabase {
                            alias: database.alias.clone(),
                            location: Some(database.location.clone()),
                        })
                        .collect();
                    assert_eq!(listed.unwrap(), expected, "{}", fixture.name());
                }
                _ => assert!(
                    matches!(listed, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                ),
            }
            session.close().await;
        })
        .await;
}

/// An engine that changes namespaces does it; another refuses it with
/// `Unsupported`.
pub(super) async fn switches_the_namespace(fixture: &impl Fixture) {
    fixture
        .with_source("switch", async |target, other| {
            let mut session = open(&target, OpenOptions::default()).await;
            let switched = session.switch_namespace(&other).await;
            if session.info().capabilities.switch_namespace {
                switched.unwrap();
                assert_eq!(session.current_namespace().await.unwrap(), Some(other));
            } else {
                assert!(matches!(switched, Err(ConnectorError::Unsupported(_))));
            }
            session.close().await;
        })
        .await;
}

/// The catalog lists the namespace of the source, its table, and the columns
/// of that table.
pub(super) async fn reads_the_catalog(fixture: &impl Fixture) {
    fixture
        .with_source("catalog", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            fill(fixture, session.as_mut()).await;
            let namespace = drivers::of(target.engine)
                .namespace(&target)
                .expect("the source opens on a namespace");
            let capabilities = session.info().capabilities.clone();
            let mut catalog = session.catalog();
            let namespaces = catalog.namespaces().await.unwrap();
            let listed = namespaces.iter().find(|info| info.namespace == namespace);
            assert!(
                listed.is_some_and(|info| !info.system),
                "{}",
                fixture.name()
            );

            let objects = catalog.objects(&namespace).await.unwrap();
            let table = objects
                .iter()
                .find(|object| object.name == "t")
                .unwrap_or_else(|| panic!("{}: no table t", fixture.name()));
            assert_eq!(table.kind, ObjectKind::Table);
            assert!(
                capabilities.object_kinds.contains(&ObjectKind::Table),
                "{}",
                fixture.name()
            );
            let depth = u8::try_from(namespace.0.len()).unwrap();
            assert!(
                capabilities.object_depths.contains(&depth),
                "{}",
                fixture.name()
            );
            // An object shown under another one finds it in the same list.
            for object in &objects {
                if let Some(parent) = &object.parent {
                    assert!(
                        objects.iter().any(|other| other.name == *parent),
                        "{}: {} under {parent}",
                        fixture.name(),
                        object.name
                    );
                }
            }

            let details = catalog.details(&namespace).await.unwrap();
            let columns: Vec<&str> = details
                .iter()
                .find(|details| details.table == "t")
                .map(|details| {
                    details
                        .columns
                        .iter()
                        .map(|column| column.name.as_str())
                        .collect()
                })
                .unwrap_or_default();
            assert_eq!(columns, ["id", "label"], "{}", fixture.name());
            drop(catalog);
            session.close().await;
        })
        .await;
}

/// Two sessions of an engine with parallel sessions are open at once on the
/// same source: each sees what the other wrote, once written.
pub(super) async fn runs_parallel_sessions(fixture: &impl Fixture) {
    fixture
        .with_source("parallel", async |target, _| {
            if !drivers::of(target.engine).capabilities().parallel_sessions {
                return;
            }
            let mut writer = open(&target, OpenOptions::default()).await;
            let mut reader = open(&target, OpenOptions::default()).await;
            fill(fixture, writer.as_mut()).await;
            assert_eq!(
                rows_of(reader.as_mut(), "SELECT COUNT(*) FROM t").await,
                [[Some("2".to_string())]],
                "{}",
                fixture.name()
            );
            run(
                reader.as_mut(),
                "DELETE FROM t WHERE id > 0",
                StatementVerb::Delete,
            )
            .await;
            assert_eq!(
                rows_of(writer.as_mut(), "SELECT COUNT(*) FROM t").await,
                [[Some("0".to_string())]],
                "{}",
                fixture.name()
            );
            reader.close().await;
            writer.close().await;
        })
        .await;
}

/// An engine with notices tells those of the last statement; another one
/// tells none.
pub(super) async fn tells_the_notices(fixture: &impl Fixture) {
    fixture
        .with_source("notices", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let declared = session.info().capabilities.notices;
            assert_eq!(
                declared,
                fixture.noticed_statement().is_some(),
                "{}",
                fixture.name()
            );
            let sql = fixture.noticed_statement().unwrap_or("SELECT 1");
            rows_of(session.as_mut(), sql).await;
            let notices = session.notices().await.unwrap();
            assert_eq!(!notices.is_empty(), declared, "{}", fixture.name());
            session.close().await;
        })
        .await;
}

/// The catalog of an engine with rows estimates gives one for a table with
/// statistics; another one gives none.
pub(super) async fn estimates_the_rows(fixture: &impl Fixture) {
    fixture
        .with_source("estimates", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            fill(fixture, session.as_mut()).await;
            rows_of(session.as_mut(), fixture.analyze_statement()).await;
            let declared = session.info().capabilities.rows_estimate;
            let namespace = drivers::of(target.engine)
                .namespace(&target)
                .expect("the source opens on a namespace");
            let mut catalog = session.catalog();
            let objects = catalog.objects(&namespace).await.unwrap();
            let table = objects.iter().find(|object| object.name == "t");
            assert_eq!(
                table.and_then(|table| table.rows).is_some(),
                declared,
                "{}",
                fixture.name()
            );
            drop(catalog);
            session.close().await;
        })
        .await;
}

/// The catalog lists only the kinds of objects the engine declares, a view
/// as a view.
pub(super) async fn lists_the_object_kinds(fixture: &impl Fixture) {
    fixture
        .with_source("kinds", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            fill(fixture, session.as_mut()).await;
            let kinds = session.info().capabilities.object_kinds.clone();
            if kinds.contains(&ObjectKind::View) {
                run(
                    session.as_mut(),
                    "CREATE VIEW v AS SELECT id FROM t",
                    StatementVerb::Other,
                )
                .await;
            }
            let namespace = drivers::of(target.engine)
                .namespace(&target)
                .expect("the source opens on a namespace");
            let mut catalog = session.catalog();
            let objects = catalog.objects(&namespace).await.unwrap();
            for object in &objects {
                assert!(
                    kinds.contains(&object.kind),
                    "{}: {} is a {:?}",
                    fixture.name(),
                    object.name,
                    object.kind
                );
            }
            if kinds.contains(&ObjectKind::View) {
                let view = objects.iter().find(|object| object.name == "v");
                assert_eq!(view.map(|view| view.kind), Some(ObjectKind::View));
            }
            drop(catalog);
            session.close().await;
        })
        .await;
}

/// Each namespace has a name per level the engine declares: the one a
/// session opens on, the current one, and those of the catalog.
pub(super) async fn names_the_namespaces_by_level(fixture: &impl Fixture) {
    fixture
        .with_source("levels", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let levels = session.info().capabilities.namespace_levels.len();
            assert!(levels > 0, "{}", fixture.name());
            let opened = drivers::of(target.engine).namespace(&target);
            let current = session.current_namespace().await.unwrap();
            let mut catalog = session.catalog();
            let listed = catalog.namespaces().await.unwrap();
            let namespaces = listed
                .iter()
                .map(|info| &info.namespace)
                .chain(opened.iter())
                .chain(current.iter());
            for namespace in namespaces {
                assert_eq!(
                    namespace.0.len(),
                    levels,
                    "{}: {namespace:?}",
                    fixture.name()
                );
            }
            drop(catalog);
            session.close().await;
        })
        .await;
}

/// An engine with attachments takes as many databases as its rules allow,
/// the main one first under its name, and refuses a reserved name, or a
/// name taken when the names ignore their case; it detaches them. Another
/// engine refuses attaching, detaching and copying with `Unsupported`.
pub(super) async fn attaches_by_the_rules_of_its_files(fixture: &impl Fixture) {
    fixture
        .with_source("rules", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let capabilities = session.info().capabilities.clone();
            let (Settings::Files(files), Some(rules), true) = (
                &target.settings,
                &capabilities.files,
                capabilities.attachments,
            ) else {
                assert!(capabilities.files.is_none(), "{}", fixture.name());
                let folder = tempfile::tempdir().unwrap();
                let database = fixture.new_database(folder.path(), "extra");
                assert!(matches!(
                    session.attachments().attach(&database).await,
                    Err(ConnectorError::Unsupported(_))
                ));
                assert!(matches!(
                    session.attachments().detach("extra").await,
                    Err(ConnectorError::Unsupported(_))
                ));
                assert!(matches!(
                    session
                        .attachments()
                        .backup("extra", &database.location)
                        .await,
                    Err(ConnectorError::Unsupported(_))
                ));
                session.close().await;
                return;
            };

            // The main database comes first, under the name its engine gives
            // it: that of the first level of the namespace of the target.
            let listed = session.attachments().databases().await.unwrap();
            let main = drivers::of(target.engine).namespace(&target).unwrap();
            assert_eq!(listed[0].alias, main.0[0], "{}", fixture.name());

            let folder = tempfile::tempdir().unwrap();
            let attached = files.databases.len() - 1;
            // An engine without limit attaches two more.
            let limit = rules.attached_max.map(|max| usize::try_from(max).unwrap());
            let room = limit.map_or(2, |max| max - attached);
            for index in 0..room {
                let database = fixture.new_database(folder.path(), &format!("extra{index}"));
                let state = session.attachments().attach(&database).await.unwrap();
                assert!(
                    matches!(state.status, DatabaseStatus::Open { .. }),
                    "{}: {state:?}",
                    fixture.name()
                );
            }
            let listed = session.attachments().databases().await.unwrap();
            assert_eq!(listed.len(), attached + room + 1, "{}", fixture.name());
            if limit.is_some() {
                let over = fixture.new_database(folder.path(), "over");
                assert!(
                    !opened(session.attachments().attach(&over).await),
                    "{}",
                    fixture.name()
                );
            }
            session.attachments().detach("extra0").await.unwrap();

            for name in &rules.reserved_names {
                let reserved = FileDatabase {
                    alias: name.clone(),
                    ..fixture.new_database(folder.path(), "reserved")
                };
                assert!(
                    !opened(session.attachments().attach(&reserved).await),
                    "{}: {name}",
                    fixture.name()
                );
            }
            if rules.names_ignore_case {
                let taken = FileDatabase {
                    alias: files.databases[1].alias.to_ascii_uppercase(),
                    ..fixture.new_database(folder.path(), "taken")
                };
                assert!(
                    !opened(session.attachments().attach(&taken).await),
                    "{}",
                    fixture.name()
                );
            }
            session.close().await;
        })
        .await;
}

/// Did an attachment open its database?
fn opened(attached: Result<prisme_connectors::api::DatabaseState, ConnectorError>) -> bool {
    attached.is_ok_and(|state| matches!(state.status, DatabaseStatus::Open { .. }))
}

/// An engine whose statements read CSV files gives the columns of one,
/// with nothing to install first; another refuses with `Unsupported`.
pub(super) async fn reads_the_columns_of_a_file(fixture: &impl Fixture) {
    let folder = tempfile::tempdir().unwrap();
    let csv = folder.path().join("ventes.csv");
    std::fs::write(&csv, "id,produit\n1,pomme\n").unwrap();
    fixture
        .with_source("files", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let reads_csv = session
                .info()
                .capabilities
                .files
                .as_ref()
                .is_some_and(|rules| rules.format_of(&csv) == Some(FileFormat::Csv));
            let mut files = session.files();
            let columns = files.columns(&csv, FileFormat::Csv).await;
            let missing = files.missing_extension(FileFormat::Csv).await;
            if reads_csv {
                let names: Vec<String> = columns
                    .unwrap()
                    .into_iter()
                    .map(|column| column.name)
                    .collect();
                assert_eq!(names, ["id", "produit"], "{}", fixture.name());
                assert_eq!(missing.unwrap(), None, "{}", fixture.name());
            } else {
                assert!(
                    matches!(columns, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
                assert!(
                    matches!(missing, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
            }
            drop(files);
            session.close().await;
        })
        .await;
}

/// The extensions of an engine that has some: those installed first, a
/// built-in one loaded; the others refuse the request.
pub(super) async fn lists_the_extensions(fixture: &impl Fixture) {
    fixture
        .with_source("extensions", async |target, _| {
            let mut session = open(&target, OpenOptions::default()).await;
            let has_extensions = session.info().capabilities.extensions;
            let listed = session.extensions().list().await;
            if has_extensions {
                let listed = listed.unwrap();
                let installed = listed
                    .iter()
                    .take_while(|extension| extension.state != ExtensionState::Available)
                    .count();
                assert!(
                    listed[installed..]
                        .iter()
                        .all(|extension| extension.state == ExtensionState::Available),
                    "{}: installed first",
                    fixture.name()
                );
                assert!(
                    listed
                        .iter()
                        .any(|extension| extension.built_in
                            && extension.state == ExtensionState::Loaded),
                    "{}: a built-in extension, loaded: {listed:?}",
                    fixture.name()
                );
            } else {
                assert!(
                    matches!(listed, Err(ConnectorError::Unsupported(_))),
                    "{}",
                    fixture.name()
                );
            }
            session.close().await;
        })
        .await;
}
