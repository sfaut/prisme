//! A session on a PostgreSQL server (`Session`): one connection, bound to
//! its database, its current schema (`search_path`), its transaction state
//! (`ReadyForQuery`), the notices of its last statement, the types and the
//! relations its results name, and the stop of its statements
//! (`Canceller`): a cancel request, or the end of its process on the server
//! (`docs/ROADMAP-POSTGRESQL.md`, decisions 4, 5, 8 and 10).

use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::catalog::PostgresqlCatalog;
use super::driver::{connect, rows, search_path};
use super::extensions::PostgresqlExtensions;
use super::failure;
use super::progress::PostgresqlProgress;
use super::statement::{Context, Lookup, PostgresqlRows, execute};
use super::values::{Relations, Types};
use super::wire::{BackendKey, TransactionStatus, Wire, cancel};
use crate::api::{
    Attachments, Canceller, CatalogReader, ConnectorError, ExtensionReader, FileReader, Namespace,
    NoAttachments, NoFiles, ProgressReader, Rows, Session, SourceInfo, TransactionState,
};
use crate::outcome::Notice;
use crate::server::ServerTarget;

/// Query of the current namespace of a session.
const NAMESPACE_QUERY: &str = "SELECT current_database(), current_schema()";

/// Session on a PostgreSQL server: one connection.
pub(super) struct PostgresqlSession {
    /// Connection to the server.
    wire: Wire,
    /// Settings the connection opened with, for the connections of a stop
    /// and of the lookups.
    target: ServerTarget,
    /// Identity of the server, read when the session opened.
    info: SourceInfo,
    /// Digits of the currency of the session after its point.
    money_scale: usize,
    /// Types of the database.
    types: Types,
    /// Relations its results named, for the origins of their columns.
    relations: Relations,
    /// Connection of the lookups of types and relations.
    lookup: Lookup,
    /// Notices of the last statement.
    notices: Vec<Notice>,
}

impl PostgresqlSession {
    /// Session on the connection `wire`, opened with `target`, on a server
    /// of identity `info`.
    pub(super) fn new(
        wire: Wire,
        target: ServerTarget,
        info: SourceInfo,
        money_scale: usize,
        types: Types,
    ) -> Self {
        Self {
            wire,
            lookup: Lookup::new(&target),
            target,
            info,
            money_scale,
            types,
            relations: Relations::default(),
            notices: Vec::new(),
        }
    }
}

/// What a session refuses: the database is bound to its connection.
const OTHER_DATABASE: &str = "changing the database of a session, which opens it again,";

impl Session for PostgresqlSession {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn execute<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Rows<'a> + 'a>, ConnectorError>> {
        Box::pin(async move {
            let context = Context {
                types: &mut self.types,
                relations: &mut self.relations,
                lookup: &mut self.lookup,
                notices: &mut self.notices,
                money_scale: self.money_scale,
            };
            let stream = execute(&mut self.wire, context, sql).await?;
            Ok(Box::new(PostgresqlRows { stream }) as Box<dyn Rows<'a> + 'a>)
        })
    }

    fn current_namespace(&mut self) -> BoxFuture<'_, Result<Option<Namespace>, ConnectorError>> {
        Box::pin(async move {
            let row = rows(&mut self.wire, NAMESPACE_QUERY)
                .await?
                .into_iter()
                .next();
            // No schema of the `search_path` exists: no namespace.
            Ok(match row.as_deref() {
                Some([Some(database), Some(schema)]) => {
                    Some(Namespace(vec![database.clone(), schema.clone()]))
                }
                _ => None,
            })
        })
    }

    fn switch_namespace<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async move {
            let [database, schema] = namespace.0.as_slice() else {
                return Err(ConnectorError::Unsupported(OTHER_DATABASE));
            };
            let current = rows(&mut self.wire, "SELECT current_database()").await?;
            if current.first().and_then(|row| row.first()) != Some(&Some(database.clone())) {
                return Err(ConnectorError::Unsupported(OTHER_DATABASE));
            }
            rows(&mut self.wire, &search_path(schema)).await?;
            Ok(())
        })
    }

    /// From the last `ReadyForQuery`; with `check`, from that of a `Sync`
    /// sent alone.
    fn transaction_state(
        &mut self,
        check: bool,
    ) -> BoxFuture<'_, Result<TransactionState, ConnectorError>> {
        Box::pin(async move {
            if check || self.wire.is_broken() {
                self.wire.ping().await?;
            }
            Ok(match self.wire.status {
                TransactionStatus::Idle => TransactionState::None,
                TransactionStatus::InTransaction => TransactionState::Open,
                TransactionStatus::Failed => TransactionState::Failed,
            })
        })
    }

    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>> {
        Box::pin(async move { Ok(self.notices.clone()) })
    }

    fn canceller(&self) -> Arc<dyn Canceller> {
        Arc::new(PostgresqlCanceller {
            target: self.target.bare(),
            key: self.wire.key,
        })
    }

    fn progress_reader(&self) -> Arc<dyn ProgressReader> {
        let major = super::driver::version_numbers(&self.info.version)[0];
        Arc::new(PostgresqlProgress::new(
            &self.target,
            self.wire.key.process,
            major,
        ))
    }

    fn catalog(&mut self) -> Box<dyn CatalogReader + '_> {
        let version = super::driver::version_numbers(&self.info.version);
        Box::new(PostgresqlCatalog::new(&mut self.wire, version[0]))
    }

    fn attachments(&mut self) -> Box<dyn Attachments + '_> {
        // A server has no databases to attach.
        Box::new(NoAttachments)
    }

    fn files(&mut self) -> Box<dyn FileReader + '_> {
        Box::new(NoFiles)
    }

    fn extensions(&mut self) -> Box<dyn ExtensionReader + '_> {
        Box::new(PostgresqlExtensions::new(&mut self.wire))
    }

    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let session = *self;
            session.wire.close().await;
            session.lookup.close().await;
        })
    }
}

/// Stop of the statement of a session: a cancel request, or the end of its
/// process, each through a connection of its own.
struct PostgresqlCanceller {
    /// Settings of the connections of the session, bare.
    target: ServerTarget,
    /// Key of the connection of the session.
    key: BackendKey,
}

impl Canceller for PostgresqlCanceller {
    /// A cancel request: the statement fails with 57014, the session goes
    /// on.
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move {
            cancel(&self.target.settings, self.key)
                .await
                .map_err(|error| ConnectorError::Connect(failure::describe(&self.target, error)))
        })
    }

    /// `pg_terminate_backend` of the process of the session, which ends
    /// it, whether a statement runs or not.
    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move {
            let mut wire = connect(&self.target, &[]).await?;
            let sql = format!("SELECT pg_terminate_backend({})", self.key.process);
            let ended = rows(&mut wire, &sql).await;
            wire.close().await;
            ended.map(|_| ())
        })
    }
}
