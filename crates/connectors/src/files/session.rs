//! Driver, session and catalog of every engine held in files, written once
//! over its `FileEngine`: what differs between SQLite and DuckDB is the
//! library behind that trait, not the way a session opens, attaches its
//! databases, runs its statements or reads its catalog.
//!
//! A session opens on the thread of its connection (`blocking`): the main
//! database, which fails the opening if it cannot be read, then the
//! attached ones, each with its state, then the statements of the target,
//! then the namespace asked for. It keeps the databases it attached itself
//! (`KnownDatabases`), and its canceller interrupts the running statement;
//! ending the session (`terminate`) also makes the orders still waiting
//! fail (`blocking::Guarded`).

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::{
    BlockingCatalog, BlockingExtensions, BlockingFiles, BlockingSession, FileDatabases, FileEngine,
    KnownDatabases, Planned, plan, private_key, probe,
};
use crate::api::{
    AttachedDatabase, Attachments, Canceller, Capabilities, CatalogReader, ConnectorError,
    DatabaseState, Driver, Engine, ExtensionInfo, ExtensionReader, FileDatabase, FileFormat,
    FileReader, Namespace, OpenOptions, ProgressReader, Rows, Session, Settings, SourceInfo,
    Target, TransactionState,
};
use crate::blocking::{BlockingCanceller, Guarded, Worker};
use crate::catalog::{ColumnInfo, NamespaceInfo, ObjectInfo, TableDetails};
use crate::location::{Local, Location, LocationError, Remote, Scheme, locations};
use crate::outcome::Notice;

/// Driver of the engine `E`, held in files.
pub(crate) struct FilesDriver<E> {
    /// The engine, known by its type only.
    engine: PhantomData<fn() -> E>,
}

impl<E> FilesDriver<E> {
    /// Driver of the engine `E`, for the registry (`drivers::of`).
    pub(crate) const fn new() -> Self {
        Self {
            engine: PhantomData,
        }
    }
}

impl<E> Default for FilesDriver<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: FileEngine> Driver for FilesDriver<E> {
    fn engine(&self) -> Engine {
        E::ENGINE
    }

    fn capabilities(&self) -> Capabilities {
        E::capabilities()
    }

    fn namespace(&self, target: &Target) -> Option<Namespace> {
        E::namespace(target)
    }

    fn file_reading(&self, path: &Path, format: FileFormat) -> Result<Vec<String>, ConnectorError> {
        E::file_reading(path, format)
    }

    /// Reserves the file (`create_new`), then lets the engine make it a
    /// database; a failure removes it.
    fn create<'a>(&'a self, location: &'a Location) -> BoxFuture<'a, Result<(), LocationError>> {
        Box::pin(async move {
            locations::of(location.scheme).create(location).await?;
            if location.scheme != Scheme::File {
                return Ok(());
            }
            let path = PathBuf::from(&location.address);
            let initialized = {
                let path = path.clone();
                tokio::task::spawn_blocking(move || E::initialize(&path)).await
            };
            let message = match initialized {
                Ok(Ok(())) => return Ok(()),
                Ok(Err(message)) => message,
                Err(error) => error.to_string(),
            };
            remove_created(&path);
            Err(LocationError::Unreachable {
                address: location.address.clone(),
                message,
            })
        })
    }

    fn probe<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<SourceInfo, ConnectorError>> {
        Box::pin(probe(target, move |target| {
            let options = options.clone();
            async move { Ok(open::<E>(&target, options).await?.info) }
        }))
    }

    fn open<'a>(
        &'a self,
        target: &'a Target,
        options: OpenOptions,
    ) -> BoxFuture<'a, Result<Box<dyn Session>, ConnectorError>> {
        Box::pin(async move {
            let session = open::<E>(target, options.clone()).await?;
            E::opened(target, &options);
            let session: Box<dyn Session> = Box::new(session);
            Ok(session)
        })
    }
}

/// Removes the file at `path`, created for a database that could not be
/// written.
fn remove_created(path: &Path) {
    if let Err(error) = std::fs::remove_file(path) {
        tracing::warn!("cannot remove {}: {error}", path.display());
    }
}

/// Opens a session on the databases of `target`.
///
/// # Errors
///
/// Fails if the target is not held in files, if its main database cannot be
/// read, if a statement of the target fails, or if the namespace asked for
/// cannot be reached.
async fn open<E: FileEngine>(
    target: &Target,
    options: OpenOptions,
) -> Result<FilesSession<E>, ConnectorError> {
    let Settings::Files(files) = &target.settings else {
        return Err(ConnectorError::Unsupported("a source on a server"));
    };
    let mut main_namespace = E::namespace(target);
    if let (Some(name), Some(Namespace(path))) = (&options.main_name, &mut main_namespace)
        && let Some(first) = path.first_mut()
    {
        first.clone_from(name);
    }
    let switches = E::capabilities().switch_namespace;
    let namespace = options
        .namespace
        .clone()
        .filter(|namespace| Some(namespace) != main_namespace.as_ref());
    if namespace.is_some() && !switches {
        return Err(ConnectorError::Unsupported(
            "a session opened on another namespace than that of its main database",
        ));
    }
    let mut planned = plan(files).await;
    if planned.is_empty() {
        return Err(ConnectorError::Unsupported(
            "a source without a main database",
        ));
    }
    let main = planned.remove(0);
    let local = main.local.map_err(ConnectorError::Connect)?;
    // The files of its databases, which the statements reach whatever the
    // allowed folders.
    let files_of_databases: Vec<PathBuf> = std::iter::once(&local)
        .chain(
            planned
                .iter()
                .filter_map(|planned| planned.local.as_ref().ok()),
        )
        .filter_map(|local| match local {
            Local::File { path, .. } => Some(path.clone()),
            Local::Memory => None,
        })
        .collect();
    let key = options.session_key.clone().unwrap_or_else(private_key);
    // The main database takes the name its engine gives it, whatever the
    // settings say (`docs/roadmaps/DUCKDB.md`, decision 39).
    let mut database = main.database;
    if let Some(name) = main_namespace
        .as_ref()
        .and_then(|namespace| namespace.0.first())
    {
        database.alias.clone_from(name);
    }
    let access = files.access.clone();
    let (connect_key, connect_database, connect_options, connect_access) = (
        key.clone(),
        database.clone(),
        options.clone(),
        access.clone(),
    );
    let worker = Worker::spawn(E::THREAD, move || {
        E::connect(
            &connect_database,
            &local,
            &connect_access,
            &connect_options,
            &connect_key,
        )
    })
    .await??;
    let init_statements = target.init_statements.clone();
    let order_key = key.clone();
    let (databases, handle, progress) = worker
        .run(move |connection| {
            let databases = prepare::<E>(connection, &database, &planned, &order_key)?;
            connection.restrict(&access, &files_of_databases)?;
            for statement in &init_statements {
                connection
                    .run_to_end(statement)
                    .map_err(|cause| ConnectorError::Init {
                        statement: statement.clone(),
                        cause,
                    })?;
            }
            if let Some(namespace) = &namespace {
                connection.switch_namespace(namespace)?;
            }
            let progress = connection.progress_reader()?;
            Ok::<_, ConnectorError>((databases, connection.interrupt_handle(), progress))
        })
        .await??;
    let listed = worker.run(|connection| connection.listed()).await??;
    let known = KnownDatabases::of(E::rules(), &databases, &listed);
    let info = SourceInfo {
        flavor: E::flavor(),
        version: E::version(),
        dialect_options: E::dialect_options(),
        oldest_supported: None,
        capabilities: E::capabilities(),
        databases,
    };
    let worker = Guarded::new(worker);
    let canceller = worker.canceller(handle);
    Ok(FilesSession {
        worker,
        info,
        known,
        key,
        remote: files.remote.clone(),
        main_namespace,
        canceller,
        progress,
    })
}

/// State of each database of a connection whose main database is `main`:
/// that of the main database, which fails the opening if it is not a
/// database, then each of `planned`, attached or left out.
///
/// # Errors
///
/// Fails if the main database cannot be read.
fn prepare<E: FileEngine>(
    connection: &E::Connection,
    main: &FileDatabase,
    planned: &[Planned],
    key: &str,
) -> Result<Vec<DatabaseState>, ConnectorError> {
    let mut databases = vec![DatabaseState {
        alias: main.alias.clone(),
        location: main.location.clone(),
        status: connection.main_state(main)?,
    }];
    for database in planned {
        databases.push(DatabaseState {
            alias: database.database.alias.clone(),
            location: database.database.location.clone(),
            status: connection.attach(database, key),
        });
    }
    Ok(databases)
}

/// Session of an engine held in files: a connection held by a thread of
/// its own.
pub(super) struct FilesSession<E: FileEngine> {
    /// Thread of the connection, until the session is ended.
    worker: Guarded<E::Connection>,
    /// Identity of the source and state of its databases, read at the
    /// opening.
    info: SourceInfo,
    /// Databases the session attached itself, at its opening and by
    /// `attach`, still attached.
    known: KnownDatabases,
    /// Name of its databases in memory (`OpenOptions::session_key`).
    key: String,
    /// Where its remote databases are copied, and the limits of a download.
    remote: Remote,
    /// Namespace of its main database, the only one of an engine that does
    /// not change namespaces.
    main_namespace: Option<Namespace>,
    /// Interruption of the running statement.
    canceller: Arc<BlockingCanceller<<E::Connection as BlockingSession>::Handle>>,
    /// Progress of the running statement.
    progress: Arc<dyn ProgressReader>,
}

impl<E: FileEngine> FilesSession<E> {
    /// Runs `order` on the connection, unless the session was ended.
    async fn run<R: Send + 'static>(
        &self,
        order: impl FnOnce(&mut E::Connection) -> Result<R, ConnectorError> + Send + 'static,
    ) -> Result<R, ConnectorError> {
        self.worker.run(order).await
    }

    /// Does the engine change the namespace of a session?
    fn switches() -> bool {
        E::capabilities().switch_namespace
    }
}

impl<E: FileEngine> Session for FilesSession<E> {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn execute<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Rows<'a> + 'a>, ConnectorError>> {
        Box::pin(async move {
            <E::Connection as BlockingSession>::check_text(&self.known, sql)?;
            let sql = sql.to_string();
            let rows = self
                .worker
                .execute(move |connection, head, rows| connection.execute(&sql, head, rows))
                .await?;
            let rows: Box<dyn Rows<'a> + 'a> = Box::new(rows);
            Ok(rows)
        })
    }

    fn current_namespace(&mut self) -> BoxFuture<'_, Result<Option<Namespace>, ConnectorError>> {
        if !Self::switches() {
            let namespace = self.main_namespace.clone();
            return Box::pin(async { Ok(namespace) });
        }
        Box::pin(self.run(|connection| connection.current_namespace()))
    }

    fn switch_namespace<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        if !Self::switches() {
            return Box::pin(async {
                Err(ConnectorError::Unsupported(
                    "changing the namespace of a session",
                ))
            });
        }
        let namespace = namespace.clone();
        Box::pin(self.run(move |connection| connection.switch_namespace(&namespace)))
    }

    fn transaction_state(
        &mut self,
        _check: bool,
    ) -> BoxFuture<'_, Result<TransactionState, ConnectorError>> {
        Box::pin(self.run(|connection| connection.transaction_state()))
    }

    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>> {
        // No engine of the family keeps notices of a statement.
        Box::pin(async { Ok(Vec::new()) })
    }

    fn canceller(&self) -> Arc<dyn Canceller> {
        self.canceller.clone()
    }

    fn progress_reader(&self) -> Arc<dyn ProgressReader> {
        Arc::clone(&self.progress)
    }

    fn catalog(&mut self) -> Box<dyn CatalogReader + '_> {
        Box::new(FilesCatalog { session: self })
    }

    fn attachments(&mut self) -> Box<dyn Attachments + '_> {
        Box::new(FilesAttachments { session: self })
    }

    fn files(&mut self) -> Box<dyn FileReader + '_> {
        Box::new(FilesReader { session: self })
    }

    fn extensions(&mut self) -> Box<dyn ExtensionReader + '_> {
        Box::new(FilesExtensions { session: self })
    }

    /// Returns once the thread closed the connection: a session opened
    /// next finds its files and its instance released.
    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(self.worker.close())
    }
}

/// Databases attached to a session held in files, on its connection.
struct FilesAttachments<'a, E: FileEngine> {
    /// Session whose connection attaches the databases.
    session: &'a mut FilesSession<E>,
}

impl<E: FileEngine> Attachments for FilesAttachments<'_, E> {
    fn attach<'a>(
        &'a mut self,
        database: &'a FileDatabase,
    ) -> BoxFuture<'a, Result<DatabaseState, ConnectorError>> {
        let session = &mut *self.session;
        Box::pin(super::attach::<E>(
            &session.worker,
            &mut session.known,
            database,
            &session.remote,
            &session.key,
        ))
    }

    fn detach<'a>(&'a mut self, alias: &'a str) -> BoxFuture<'a, Result<(), ConnectorError>> {
        let session = &mut *self.session;
        Box::pin(super::detach::<E>(
            &session.worker,
            &mut session.known,
            alias,
        ))
    }

    fn databases(&mut self) -> BoxFuture<'_, Result<Vec<AttachedDatabase>, ConnectorError>> {
        Box::pin(super::databases::<E>(
            &self.session.worker,
            &self.session.known,
        ))
    }

    fn backup<'a>(
        &'a mut self,
        alias: &'a str,
        location: &'a Location,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(super::backup::<E>(&self.session.worker, alias, location))
    }
}

/// Files of the allowed folders of a session held in files, read on its
/// connection.
struct FilesReader<'a, E: FileEngine> {
    /// Session whose connection reads the files.
    session: &'a mut FilesSession<E>,
}

impl<E: FileEngine> FileReader for FilesReader<'_, E> {
    fn columns<'a>(
        &'a mut self,
        path: &'a Path,
        format: FileFormat,
    ) -> BoxFuture<'a, Result<Vec<ColumnInfo>, ConnectorError>> {
        let path = path.to_path_buf();
        Box::pin(
            self.session
                .run(move |connection| connection.file_columns(&path, format)),
        )
    }

    fn missing_extension(
        &mut self,
        format: FileFormat,
    ) -> BoxFuture<'_, Result<Option<String>, ConnectorError>> {
        Box::pin(
            self.session
                .run(move |connection| connection.missing_extension(format)),
        )
    }
}

/// Extensions of the engine of a session held in files, read on its
/// connection.
struct FilesExtensions<'a, E: FileEngine> {
    /// Session whose connection reads the extensions.
    session: &'a mut FilesSession<E>,
}

impl<E: FileEngine> ExtensionReader for FilesExtensions<'_, E> {
    fn list(&mut self) -> BoxFuture<'_, Result<Vec<ExtensionInfo>, ConnectorError>> {
        Box::pin(self.session.run(|connection| connection.extensions()))
    }
}

/// Catalog of a session held in files, read on its connection.
struct FilesCatalog<'a, E: FileEngine> {
    /// Session whose connection reads the catalog.
    session: &'a mut FilesSession<E>,
}

impl<E: FileEngine> CatalogReader for FilesCatalog<'_, E> {
    fn namespaces(&mut self) -> BoxFuture<'_, Result<Vec<NamespaceInfo>, ConnectorError>> {
        Box::pin(self.session.run(|connection| connection.namespaces()))
    }

    fn objects<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<ObjectInfo>, ConnectorError>> {
        let namespace = namespace.clone();
        Box::pin(
            self.session
                .run(move |connection| connection.objects(&namespace)),
        )
    }

    fn details<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<TableDetails>, ConnectorError>> {
        let namespace = namespace.clone();
        Box::pin(
            self.session
                .run(move |connection| connection.details(&namespace)),
        )
    }
}
