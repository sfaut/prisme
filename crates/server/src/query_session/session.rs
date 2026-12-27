//! Session on a target server: opens the connection, then runs the client's
//! requests (queries, database changes) until the session stops. The queries
//! themselves run in `execution.rs`, and their row limit is set in `limits.rs`.
//!
//! The session remembers its current database: it reads it from the server
//! (`SELECT DATABASE()`) when it opens, and again only after a query that can
//! change it (`USE`...). A change of an outer level that the engine binds to
//! its connection (the database of PostgreSQL, `Capabilities::reopened_levels`)
//! opens the connection again on the new namespace, refused while a
//! transaction is open: the old connection, its temporary tables with it, is
//! closed once the new one is open.
//!
//! It also follows the transaction open on its connection: at the end of each
//! request, it tells the client when one opened or ended
//! (`ServerMessage::Transaction`). A connection the server closed (after a
//! `COMMIT RELEASE`, a `COMMIT` with `completion_type = 2`, a `KILL`...)
//! ends the session.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use prisme_connectors::api::{
    self, ConnectorError, DatabaseState, DatabaseStatus, FileDatabase, FilesRules, Namespace,
    TransactionState,
};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::Location;
use prisme_connectors::outcome::StatementOutcome;
use prisme_dialects::SessionDialect;
use prisme_dialects::classify::{StatementKind, WriteKind, classify, ends_transaction};
use prisme_dialects::refresh::refresh_refusal;
use prisme_dialects::temporary::{TableName, temporary_changes};
use prisme_dialects::verb::StatementVerb;
use prisme_splitter::{Statement, split};
use tokio::sync::{mpsc, watch};
use tracing::Instrument;

use super::Source;
use super::cancellation::Cancellation;
use super::execution::{chosen_statements, reads_only, selected_pieces};
use super::limits::{NO_LIMIT, RunLimits, run_limits};
use super::outbox::{Outbox, SessionStopped};
use super::protocol::{BatchQuery, QueryRequest, RunningCell, ServerMessage, SessionRequest};
use super::temporary_tables::TemporaryTables;
use crate::analyze::{further_results, session_dialect};
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::connections::{self, ConnectionsError};
use crate::console::{self, Action};
use crate::error_detail::ErrorDetail;
use crate::notebooks::{cells, links};

/// Runs a session: connection to the source, then the client's requests
/// until the session stops.
pub(super) async fn serve(
    outbox: Outbox,
    mut requests: mpsc::Receiver<SessionRequest>,
    mut stop: watch::Receiver<bool>,
    state: AppState,
    user_id: i64,
    source: Source,
    cancellation: Arc<Cancellation>,
) {
    let namespace = Mutex::new(Namespace::default());
    let temporary = Mutex::new(TemporaryTables::default());
    let transaction = Mutex::new(TransactionState::None);
    // The transaction of the session is counted as work in progress until the
    // session ends (`updater::Activity`).
    let _watch = state.updates.activity.watch(&transaction);
    let queries = AtomicU32::new(0);
    let session = Session {
        outbox: &outbox,
        source: &source,
        state: &state,
        user_id,
        cancellation: &cancellation,
        namespace: &namespace,
        temporary: &temporary,
        transaction: &transaction,
        queries: &queries,
        batch: 0,
    };
    let opening = console::action_span(Action::Session);
    let mut connection = match session.open(None).instrument(opening.clone()).await {
        Ok(connection) => connection,
        Err(detail) => {
            let _ = outbox.error(None, detail).await;
            return;
        }
    };
    let ready = session.ready(connection.as_mut()).instrument(opening).await;
    // The databases of the session, told at once: the navigator shows where
    // each one lies.
    let ready = match ready {
        Ok(language) => session
            .tell_databases(connection.as_mut())
            .await
            .map(|()| language),
        Err(stopped) => Err(stopped),
    };
    // Where the cells of a notebook that choose no database run.
    let default = session.current_namespace();
    if let Ok(language) = ready {
        loop {
            let request = tokio::select! {
                _ = stop.changed() => break,
                request = requests.recv() => request,
            };
            let Some(request) = request else { break };
            if *stop.borrow() {
                break;
            }
            let handled = match request {
                SessionRequest::Run { batch, request } => {
                    let session = Session { batch, ..session };
                    let span = console::action_span(action_of(&request));
                    match request.cell {
                        Some(cell_id) => {
                            session
                                .run_cell(&mut connection, language, cell_id, request.sql, &default)
                                .instrument(span)
                                .await
                        }
                        None => {
                            session
                                .handle(connection.as_mut(), language, request)
                                .instrument(span)
                                .await
                        }
                    }
                }
                SessionRequest::Use(namespace) => {
                    session
                        .use_namespace(&mut connection, language, &namespace)
                        .instrument(console::action_span(Action::Use))
                        .await
                }
                SessionRequest::Backup { alias, location } => {
                    session
                        .backup(connection.as_mut(), language, &alias, &location)
                        .instrument(console::action_span(Action::Databases))
                        .await
                }
                SessionRequest::Attach {
                    alias,
                    location,
                    save,
                } => {
                    session
                        .attach(connection.as_mut(), language, &alias, &location, save)
                        .instrument(console::action_span(Action::Databases))
                        .await
                }
                SessionRequest::Detach(alias) => {
                    session
                        .detach(connection.as_mut(), language, &alias)
                        .instrument(console::action_span(Action::Databases))
                        .await
                }
            };
            if handled.is_err() {
                break;
            }
        }
    }
    connection.close().await;
}

/// Action of a request, for the history of the queries: a refresh, the
/// query under the cursor, the selected text only, or the queries run in
/// parallel.
fn action_of(request: &QueryRequest) -> Action {
    match (request.tab, request.cursor) {
        (Some(_), _) => Action::Refresh,
        (None, Some(_)) => Action::Run,
        (None, None) if request.exact == Some(true) => Action::RunExact,
        (None, None) => Action::RunAll,
    }
}

/// Language of the source of a session: its flavor, and the dialect its
/// texts are read in, with the lexical settings of the session
/// (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`), read when it opens.
#[derive(Debug, Clone, Copy)]
pub(super) struct Language {
    /// Flavor of the source.
    pub(super) flavor: Flavor,
    /// Dialect of the session's texts.
    pub(super) dialect: SessionDialect,
}

/// What the queries need while running.
#[derive(Clone, Copy)]
pub(super) struct Session<'a> {
    /// Number of the batch the session runs: its stops are looked up under it.
    pub(super) batch: u64,
    /// Queue of the messages to the client.
    pub(super) outbox: &'a Outbox,
    /// The source, for the connections of the parallel queries.
    pub(super) source: &'a Source,
    /// State of the application, to read the settings.
    pub(super) state: &'a AppState,
    /// User of the session.
    pub(super) user_id: i64,
    /// Stopping of the running queries, requested by the client.
    pub(super) cancellation: &'a Cancellation,
    /// Current namespace of the session's connection, as last read.
    pub(super) namespace: &'a Mutex<Namespace>,
    /// Temporary tables of the session's connection.
    pub(super) temporary: &'a Mutex<TemporaryTables>,
    /// State of the transaction of the session's connection, as last told
    /// to the client.
    pub(super) transaction: &'a Mutex<TransactionState>,
    /// Number of the next query of the batch beyond its statements: the
    /// further results of a statement (`ServerMessage::NextResult`).
    pub(super) queries: &'a AtomicU32,
}

/// Summary of a result read to the end.
pub(super) struct Summary {
    /// Query of the result: that of its statement, or of its last result
    /// when the statement gives several.
    pub(super) query: u32,
    pub(super) row_count: usize,
    pub(super) truncated: bool,
    /// What the statement does to the data, from its AST.
    pub(super) verb: StatementVerb,
    /// What the statement did, as its engine reports it.
    pub(super) outcome: StatementOutcome,
    pub(super) elapsed_ms: u128,
}

impl Session<'_> {
    /// Current namespace of the session's connection, as last read.
    pub(super) fn current_namespace(&self) -> Namespace {
        self.namespace
            .lock()
            .map_or_else(|_| Namespace::default(), |namespace| namespace.clone())
    }

    /// Is a transaction open on the session's connection, failed or not, as
    /// last told to the client?
    fn transaction_open(&self) -> bool {
        self.transaction
            .lock()
            .is_ok_and(|transaction| transaction.is_open())
    }

    /// Remembers the state of the transaction, just read from the
    /// connection; tells whether it changed.
    fn remember_transaction(&self, state: TransactionState) -> bool {
        self.transaction.lock().is_ok_and(|mut transaction| {
            let before = std::mem::replace(&mut *transaction, state);
            self.state
                .updates
                .activity
                .transaction_changed(before, state);
            before != state
        })
    }

    /// Remembers the current namespace, just read from the server.
    pub(super) fn remember_namespace(&self, namespace: &Namespace) {
        if let Ok(mut current) = self.namespace.lock() {
            current.clone_from(namespace);
        }
    }

    /// Is `table`, named in a query run on the current database `database`,
    /// a temporary table of the session's connection?
    pub(super) fn is_temporary(&self, table: &TableName, database: Option<&str>) -> bool {
        self.temporary
            .lock()
            .is_ok_and(|tables| tables.contains(table, database))
    }

    /// Follows the temporary tables that the query `sql`, run on the current
    /// database `database`, created, dropped or renamed; `succeeded` tells
    /// whether it succeeded.
    pub(super) fn follow_temporary(
        &self,
        sql: &str,
        language: Language,
        database: Option<&str>,
        succeeded: bool,
    ) {
        let changes = temporary_changes(sql, language.dialect);
        if changes.is_empty() {
            return;
        }
        if let Ok(mut tables) = self.temporary.lock() {
            tables.follow(&changes, database, succeeded);
        }
    }

    /// Opens the session's connection, on `namespace` when given, else on
    /// that of the source. Its
    /// source refreshes the statistics of its query planner if its settings
    /// ask for it (`OpenOptions::refresh_statistics`).
    async fn open(
        &self,
        namespace: Option<&Namespace>,
    ) -> Result<Box<dyn api::Session>, ErrorDetail> {
        let target = &self.source.target;
        let defaults = self.source.options.clone();
        let options = api::OpenOptions {
            refresh_statistics: true,
            namespace: namespace.cloned().or(defaults.namespace.clone()),
            ..defaults
        };
        drivers::of(target.engine)
            .open(target, options)
            .await
            .map_err(|error| ErrorDetail::of_connector(&error, None))
    }

    /// Announces the session to the client: identity of the source and current
    /// namespace. Returns the language of the source.
    async fn ready(&self, connection: &mut dyn api::Session) -> Result<Language, SessionStopped> {
        let info = connection.info().clone();
        let namespace = match connection.current_namespace().await {
            Ok(namespace) => namespace.unwrap_or_default(),
            Err(error) => {
                let detail = ErrorDetail::of_connector(&error, Some(info.flavor));
                self.outbox.error(None, detail).await?;
                return Err(SessionStopped);
            }
        };
        self.remember_namespace(&namespace);
        let language = Language {
            flavor: info.flavor,
            dialect: session_dialect(&info),
        };
        self.outbox
            .send(ServerMessage::Ready {
                server: Box::new(info),
                namespace,
                transaction: TransactionState::None,
            })
            .await?;
        Ok(language)
    }

    /// Tells the client when a transaction opened, failed or ended on the
    /// session's connection since the last request; `check` makes sure the connection
    /// is still open (after a `COMMIT` or a `ROLLBACK`). A connection lost
    /// (the server closed it) ends the session, with an error for the client.
    async fn follow_transaction(
        &self,
        connection: &mut dyn api::Session,
        check: bool,
    ) -> Result<(), SessionStopped> {
        let Ok(state) = connection.transaction_state(check).await else {
            self.outbox
                .error(None, ErrorDetail::ConnectionClosedByServer)
                .await?;
            return Err(SessionStopped);
        };
        if !self.remember_transaction(state) {
            return Ok(());
        }
        self.outbox.send(ServerMessage::Transaction { state }).await
    }

    /// Changes the session's current namespace, on the same connection or on
    /// a new one when the engine binds a level that changes to its connection
    /// (`reopens_for`), and remembers the new one, which it returns.
    ///
    /// Opening again is refused while a transaction is open, which the new
    /// connection would leave behind. A failure (unknown database,
    /// privileges) keeps the old connection.
    async fn change_namespace(
        &self,
        connection: &mut Box<dyn api::Session>,
        language: Language,
        namespace: &Namespace,
    ) -> Result<Namespace, ErrorDetail> {
        let failure = |error| ErrorDetail::of_connector(&error, Some(language.flavor));
        if self.reopens_for(namespace) {
            if self.transaction_open() {
                return Err(ErrorDetail::DatabaseChangeInTransaction);
            }
            let opened = self.open(Some(namespace)).await?;
            let previous = std::mem::replace(connection, opened);
            previous.close().await;
            if let Ok(mut tables) = self.temporary.lock() {
                *tables = TemporaryTables::default();
            }
        } else {
            connection
                .switch_namespace(namespace)
                .await
                .map_err(failure)?;
        }
        let namespace = connection.current_namespace().await.map_err(failure)?;
        let namespace = namespace.unwrap_or_default();
        self.remember_namespace(&namespace);
        Ok(namespace)
    }

    /// Changes the session's current namespace and announces the new one to
    /// the client; a failure goes as a session error.
    async fn use_namespace(
        &self,
        connection: &mut Box<dyn api::Session>,
        language: Language,
        namespace: &Namespace,
    ) -> Result<(), SessionStopped> {
        let changed = self.change_namespace(connection, language, namespace);
        match changed.await {
            Ok(namespace) => {
                self.outbox
                    .send(ServerMessage::Namespace { namespace })
                    .await
            }
            Err(detail) => self.outbox.error(None, detail).await,
        }
    }

    /// Does changing to `namespace` change a level that the engine binds to
    /// the connection (`Capabilities::reopened_levels`), so that the session
    /// opens it again?
    fn reopens_for(&self, namespace: &Namespace) -> bool {
        let levels = usize::from(
            drivers::of(self.source.target.engine)
                .capabilities()
                .reopened_levels,
        );
        let outer = |namespace: &Namespace| -> Vec<String> {
            namespace.0.iter().take(levels).cloned().collect()
        };
        levels > 0 && outer(namespace) != outer(&self.current_namespace())
    }

    /// Copies the database of the alias `alias` into a new file at
    /// `location`, as typed, and tells the client; a location refused or a
    /// copy that fails goes as a session error. Allowed in a read-only
    /// session: the copy writes no database of the session.
    async fn backup(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        alias: &str,
        location: &str,
    ) -> Result<(), SessionStopped> {
        let copied = match Location::parse(location) {
            Ok(location) => connection
                .attachments()
                .backup(alias, &location)
                .await
                .map(|()| location),
            Err(error) => Err(ConnectorError::Location(error)),
        };
        match copied {
            Ok(location) => {
                let alias = alias.to_string();
                self.outbox
                    .send(ServerMessage::BackedUp { alias, location })
                    .await
            }
            Err(error) => {
                let detail = ErrorDetail::of_connector(&error, Some(language.flavor));
                self.outbox.error(None, detail).await
            }
        }
    }

    /// Attaches the database at `location`, as typed, under the alias
    /// `alias`, with `save` also to the databases of the connection, and
    /// tells the client the databases of the session; a database refused,
    /// or that cannot be opened, goes as a session error. No switch: the
    /// request comes from the navigator, not from SQL.
    async fn attach(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        alias: &str,
        location: &str,
        save: bool,
    ) -> Result<(), SessionStopped> {
        let Some(rules) = connection.info().capabilities.files.clone() else {
            return self.outbox.error(None, ErrorDetail::Internal).await;
        };
        // The main database, named by its engine, is the first of the session.
        let main = connection
            .info()
            .databases
            .first()
            .map(|state| state.alias.clone())
            .unwrap_or_default();
        let database = match connections::attachment(&rules, &main, alias, location) {
            Ok(database) => database,
            Err(ConnectionsError::Invalid(detail)) => return self.outbox.error(None, detail).await,
            Err(_) => return self.outbox.error(None, ErrorDetail::Internal).await,
        };
        let attached = connection.attachments().attach(&database).await;
        match attached {
            Ok(DatabaseState {
                status: DatabaseStatus::Open { .. },
                ..
            }) => {
                if save && let Err(detail) = self.save_database(&rules, &database).await {
                    // Not saved: the session goes back to its databases.
                    let _ = connection.attachments().detach(&database.alias).await;
                    return self.outbox.error(None, detail).await;
                }
                self.tell_databases(connection).await
            }
            Ok(DatabaseState {
                status: DatabaseStatus::Unavailable { failure },
                ..
            }) => {
                let detail = ErrorDetail::Connect { failure };
                self.outbox.error(None, detail).await
            }
            Err(error) => {
                let detail = ErrorDetail::of_connector(&error, Some(language.flavor));
                self.outbox.error(None, detail).await
            }
        }
    }

    /// Adds `database`, just attached, to the databases of the connection of
    /// the session.
    async fn save_database(
        &self,
        rules: &FilesRules,
        database: &FileDatabase,
    ) -> Result<(), ErrorDetail> {
        let user_id = self.user_id;
        let id = self.source.connection_id.ok_or(ErrorDetail::NotFound)?;
        let rules = rules.clone();
        let database = database.clone();
        let saved = self
            .state
            .with_db(move |db, _| connections::append_file(db, user_id, id, &rules, &database))
            .await;
        match saved {
            Ok(true) => Ok(()),
            Err(ApiError::BadRequest(detail)) => Err(detail),
            Ok(false) | Err(_) => Err(ErrorDetail::Internal),
        }
    }

    /// Detaches the database of the alias `alias`, and tells the client
    /// the databases of the session; a failure goes as a session error.
    async fn detach(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        alias: &str,
    ) -> Result<(), SessionStopped> {
        let detached = connection.attachments().detach(alias).await;
        match detached {
            Ok(()) => self.tell_databases(connection).await,
            Err(error) => {
                let detail = ErrorDetail::of_connector(&error, Some(language.flavor));
                self.outbox.error(None, detail).await
            }
        }
    }

    /// Lists the databases of the session's connection again, and tells
    /// them to the client; nothing for an engine without attachments.
    async fn tell_databases(
        &self,
        connection: &mut dyn api::Session,
    ) -> Result<(), SessionStopped> {
        if !connection.info().capabilities.attachments {
            return Ok(());
        }
        self.follow_databases(connection).await;
        self.outbox
            .send(ServerMessage::Databases {
                databases: self.source.shared.listed(),
            })
            .await
    }

    /// Handles a request of the client: splits the text, then runs the query
    /// under the cursor, or the queries of the selection (or only their
    /// selected text), or all of them: in parallel when they only read and no
    /// transaction is open, otherwise one after the other on the session's
    /// connection, where the transaction lives. A refresh runs its query
    /// alone, like a cursor at the start.
    async fn handle(
        &self,
        connection: &mut dyn api::Session,
        language: Language,
        request: QueryRequest,
    ) -> Result<(), SessionStopped> {
        let limits = match run_limits(self.state, self.user_id, request.row_limit).await {
            Ok(limits) => limits,
            Err(detail) => return self.outbox.error(None, detail).await,
        };
        if request.tab.is_some() && refresh_refusal(&request.sql, language.dialect).is_some() {
            return self.outbox.error(None, ErrorDetail::RefreshRefused).await;
        }
        let statements = split(&request.sql, &language.dialect.lexical_rules());
        let cursor = request.tab.map_or(request.cursor, |_| Some(0));
        let selection = request.selection.as_deref().unwrap_or_default();
        let exact = request.exact == Some(true) && cursor.is_none();
        let pieces = if exact {
            selected_pieces(&statements, selection)
        } else {
            Vec::new()
        };
        let chosen = if exact {
            pieces.iter().collect()
        } else {
            chosen_statements(&statements, cursor, selection)
        };
        if chosen.is_empty() {
            return self.outbox.error(None, ErrorDetail::NoQuery).await;
        }

        self.announce(&chosen, language, request.tab.unwrap_or(0), None)
            .await?;

        if cursor.is_some() {
            self.run_on_session(connection, language, 0, &chosen[0].sql, &limits)
                .await?;
        } else if self.parallel(connection) && reads_only(&chosen, language) {
            let namespace = self.current_namespace();
            self.run_in_parallel(&chosen, language, &limits, &namespace)
                .await?;
        } else {
            self.run_in_sequence(connection, &chosen, language, &limits)
                .await?;
        }
        self.end_batch(connection, &chosen, language).await
    }

    /// Tells the client the queries about to run, `chosen`, of the result
    /// tab `tab` to refresh (0: none) or of the cell `cell` of a notebook.
    async fn announce(
        &self,
        chosen: &[&Statement],
        language: Language,
        tab: i64,
        cell: Option<RunningCell>,
    ) -> Result<(), SessionStopped> {
        let queries = (0_u32..)
            .zip(chosen.iter())
            .map(|(query, statement)| BatchQuery {
                query,
                tab,
                ordinal: 0,
                sql: statement.sql.clone(),
                start: statement.start,
                end: statement.end,
                pivot: None,
                chart: None,
                grid: None,
                refresh_refusal: refresh_refusal(&statement.sql, language.dialect),
            })
            .collect();
        let statements = u32::try_from(chosen.len()).unwrap_or(u32::MAX);
        self.queries.store(statements, Ordering::SeqCst);
        self.outbox
            .send(ServerMessage::Batch { queries, cell })
            .await
    }

    /// Runs the cell `cell_id` of a notebook, of text `text`: its queries one
    /// after the other on the session's connection, on the database and the
    /// schema of the cell, else on `default`, those the session opened on. A
    /// cell has one result: a second query that returns rows is refused
    /// before anything runs.
    async fn run_cell(
        &self,
        connection: &mut Box<dyn api::Session>,
        language: Language,
        cell_id: i64,
        text: String,
        default: &Namespace,
    ) -> Result<(), SessionStopped> {
        let statements = split(&text, &language.dialect.lexical_rules());
        let chosen: Vec<&Statement> = statements.iter().collect();
        let refusal = if chosen.is_empty() {
            Some(ErrorDetail::NoQuery)
        } else {
            further_results(&statements, language.dialect)
                .next()
                .map(|_| ErrorDetail::SecondResult)
        };
        let refusal = match refusal {
            Some(refusal) => Some(refusal),
            None => self.cell_refusal(cell_id, &text).await,
        };
        if let Some(refusal) = refusal {
            return self.outbox.error(None, refusal).await;
        }
        let limits = match run_limits(self.state, self.user_id, None).await {
            Ok(limits) => RunLimits {
                max_rows: NO_LIMIT,
                ..limits
            },
            Err(detail) => return self.outbox.error(None, detail).await,
        };
        let cell = RunningCell { id: cell_id, text };
        self.announce(&chosen, language, 0, Some(cell)).await?;
        match self
            .enter_cell(connection, language, cell_id, default)
            .await
        {
            Ok(()) => {
                self.run_in_sequence(connection.as_mut(), &chosen, language, &limits)
                    .await?;
            }
            Err(detail) => {
                for query in 0..u32::try_from(chosen.len()).unwrap_or(u32::MAX) {
                    let detail = match query {
                        0 => detail.clone(),
                        _ => ErrorDetail::QuerySkipped,
                    };
                    self.outbox.error(Some(query), detail).await?;
                }
            }
        }
        self.end_batch(connection.as_mut(), &chosen, language).await
    }

    /// Why the cell `cell_id` cannot run `text` on the results of its
    /// notebook (`links::refusal`); `None` on a connection.
    async fn cell_refusal(&self, cell_id: i64, text: &str) -> Option<ErrorDetail> {
        if self.source.connection_id.is_some() {
            return None;
        }
        let text = text.to_string();
        let refusal = self
            .state
            .with_db(move |db, _| links::refusal(db, cell_id, &text))
            .await;
        refusal.unwrap_or(Some(ErrorDetail::Internal))
    }

    /// Puts the session on the database and the schema of the cell
    /// `cell_id`, or on `default` when it chooses none. On the results of the
    /// notebook, the names are looked up again as at the opening, whatever
    /// another cell set.
    async fn enter_cell(
        &self,
        connection: &mut Box<dyn api::Session>,
        language: Language,
        cell_id: i64,
        default: &Namespace,
    ) -> Result<(), ErrorDetail> {
        if self.source.connection_id.is_none() {
            for statement in &self.source.target.init_statements {
                // Refused in a failed transaction, which the cell may end.
                if let Ok(mut rows) = connection.execute(statement).await {
                    while let Ok(Some(_)) = rows.next_row().await {}
                }
            }
            return Ok(());
        }
        let user_id = self.user_id;
        let chosen = self
            .state
            .with_db(move |db, _| cells::namespace_of(db, user_id, cell_id))
            .await
            .map_err(|_| ErrorDetail::Internal)?;
        let namespace = if chosen.is_empty() { default } else { &chosen };
        if namespace.is_empty()
            || *namespace == self.current_namespace()
            || !self.source.switches_namespace()
        {
            return Ok(());
        }
        self.change_namespace(connection, language, namespace)
            .await
            .map(drop)
    }

    /// Ends the batch of the queries `chosen`: tells what they changed on the
    /// session's connection, its databases and its transaction.
    async fn end_batch(
        &self,
        connection: &mut dyn api::Session,
        chosen: &[&Statement],
        language: Language,
    ) -> Result<(), SessionStopped> {
        let attaches = chosen
            .iter()
            .any(|statement| attaches(&statement.sql, language));
        if attaches && self.follow_databases(connection).await {
            self.outbox
                .send(ServerMessage::Databases {
                    databases: self.source.shared.listed(),
                })
                .await?;
        }
        let ends = chosen
            .iter()
            .any(|statement| ends_transaction(&statement.sql, language.dialect));
        self.follow_transaction(connection, ends).await?;
        self.outbox.send(ServerMessage::BatchDone).await
    }
}

impl Session<'_> {
    /// Can the queries of a batch run in parallel, each on its own
    /// connection? Only when the engine opens several connections on the
    /// source, no transaction is open on the session's connection, where it
    /// lives, and that connection holds no database that the others cannot
    /// attach.
    fn parallel(&self, connection: &dyn api::Session) -> bool {
        connection.info().capabilities.parallel_sessions
            && !self.transaction_open()
            && !self.source.shared.private()
    }

    /// Lists the databases attached to the session's connection, which its
    /// other connections attach too (`Shared`), and returns whether they
    /// changed. An engine without attachments has none to list.
    async fn follow_databases(&self, connection: &mut dyn api::Session) -> bool {
        if !connection.info().capabilities.attachments {
            return false;
        }
        let listed = connection.attachments().databases().await;
        match listed {
            Ok(listed) => self.source.shared.follow(&listed),
            Err(error) => {
                tracing::warn!("cannot list the attached databases: {error}");
                false
            }
        }
    }
}

/// Does the statement `sql` attach or detach a database?
fn attaches(sql: &str, language: Language) -> bool {
    matches!(
        classify(sql, language.dialect),
        StatementKind::Write(kinds) if kinds.contains(&WriteKind::Attach)
    )
}
