//! A session on a ClickHouse server (`Session`): its requests, one at a time
//! (the server refuses a second one while a statement runs), the task that
//! keeps it alive while it is idle, and the stop of its statements
//! (`Canceller`), through requests beside it.

use std::sync::Arc;

use futures_util::future::BoxFuture;
use tokio::sync::Mutex;
use tokio::task::AbortHandle;

use super::catalog::ClickhouseCatalog;
use super::http::HttpError;
use super::link::Link;
use super::progress::ClickhouseProgress;
use super::statement::{Context, Running, TRIES, execute};
use super::values::quoted_name;
use crate::api::{
    Attachments, Canceller, CatalogReader, ConnectorError, ExtensionReader, FileReader, Namespace,
    NoAttachments, NoExtensions, NoFiles, ProgressReader, Rows, Session, SourceInfo,
    TransactionState,
};
use crate::flavor::version_numbers;
use crate::outcome::Notice;
use crate::server::TextRows;
use crate::sql_log;

/// Code of a session the server knows no more (`SESSION_NOT_FOUND`).
const SESSION_LOST: u32 = 372;

/// First version that counts once the rows of an insert that feeds
/// materialized views (measured: 25.8 counts them twice, 26.3 once).
const EXACT_COUNTS_SINCE: [u32; 3] = [26, 3, 0];

/// Session on a ClickHouse server.
pub(super) struct ClickhouseSession {
    /// Requests of the session.
    link: Arc<Link>,
    /// Turn of the requests on the session.
    turn: Arc<Mutex<()>>,
    /// The statement it runs.
    running: Arc<Running>,
    /// Identity of the server, read when the session opened.
    info: SourceInfo,
    /// Statements run so far, which number their identifiers.
    statements: u64,
    /// Did the server forget the session?
    lost: bool,
    /// Task that keeps the session alive.
    keeper: AbortHandle,
}

impl ClickhouseSession {
    /// Session of the requests `link`, on a server of identity `info`.
    pub(super) fn new(link: Link, info: SourceInfo) -> Self {
        let link = Arc::new(link);
        let turn = Arc::new(Mutex::new(()));
        let keeper = tokio::spawn(keep_alive(link.clone(), turn.clone())).abort_handle();
        Self {
            link,
            turn,
            running: Arc::default(),
            info,
            statements: 0,
            lost: false,
            keeper,
        }
    }

    /// Rows of `sql`, a query of Prisme, traced.
    async fn rows(&mut self, sql: &str) -> Result<TextRows, ConnectorError> {
        let _turn = self.turn.lock().await;
        let rows = traced_rows(&self.link, sql).await;
        self.lost |= is_lost(&rows);
        Ok(rows?)
    }
}

/// Runs `sql`, a query of Prisme, traced, and reads its rows.
pub(super) async fn traced_rows(link: &Link, sql: &str) -> Result<TextRows, HttpError> {
    sql_log::traced(sql, link.rows(sql), |rows| Some(rows.len() as u64)).await
}

/// Did the server forget the session a request asked for?
fn is_lost<T>(result: &Result<T, HttpError>) -> bool {
    matches!(result, Err(error) if error.code() == Some(SESSION_LOST))
}

/// Sends a request now and then, so that the server does not forget an idle
/// session. A session that runs a statement needs none.
async fn keep_alive(link: Arc<Link>, turn: Arc<Mutex<()>>) {
    loop {
        tokio::time::sleep(link.keep_alive()).await;
        if let Ok(_turn) = turn.try_lock() {
            // A failure is told by the next statement of the session.
            let _ = link.rows("SELECT 1").await;
        }
    }
}

impl Drop for ClickhouseSession {
    fn drop(&mut self) {
        self.keeper.abort();
    }
}

impl Session for ClickhouseSession {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn execute<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Rows<'a> + 'a>, ConnectorError>> {
        Box::pin(async move {
            self.statements += 1;
            let context = Context {
                link: &self.link,
                running: &self.running,
                _turn: self.turn.clone().lock_owned().await,
                query: format!("{}-{}", self.link.session_id(), self.statements),
                exact_counts: version_numbers(&self.info.version) >= EXACT_COUNTS_SINCE,
            };
            let rows = execute(context, sql).await;
            self.lost |= is_lost(&rows);
            Ok(Box::new(rows?) as Box<dyn Rows<'a> + 'a>)
        })
    }

    fn current_namespace(&mut self) -> BoxFuture<'_, Result<Option<Namespace>, ConnectorError>> {
        Box::pin(async move {
            let rows = self.rows("SELECT currentDatabase()").await?;
            let database = rows
                .into_iter()
                .next()
                .and_then(|row| row.into_iter().next());
            Ok(database.flatten().map(Namespace::single))
        })
    }

    fn switch_namespace<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async move {
            self.rows(&format!("USE {}", quoted_name(namespace.name())))
                .await
                .map(drop)
        })
    }

    /// None ever opens. The session is lost once the server answered so;
    /// with `check`, it is asked.
    fn transaction_state(
        &mut self,
        check: bool,
    ) -> BoxFuture<'_, Result<TransactionState, ConnectorError>> {
        Box::pin(async move {
            if check || self.lost {
                self.rows("SELECT 1").await?;
            }
            Ok(TransactionState::None)
        })
    }

    /// The server sends none over HTTP.
    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn canceller(&self) -> Arc<dyn Canceller> {
        Arc::new(ClickhouseCanceller {
            link: self.link.clone(),
            running: self.running.clone(),
        })
    }

    fn progress_reader(&self) -> Arc<dyn ProgressReader> {
        Arc::new(ClickhouseProgress {
            beside: self.link.without_session(),
            running: self.running.clone(),
        })
    }

    fn catalog(&mut self) -> Box<dyn CatalogReader + '_> {
        Box::new(ClickhouseCatalog::new(&self.link, &self.turn))
    }

    fn attachments(&mut self) -> Box<dyn Attachments + '_> {
        // A server has no databases to attach.
        Box::new(NoAttachments)
    }

    fn files(&mut self) -> Box<dyn FileReader + '_> {
        Box::new(NoFiles)
    }

    fn extensions(&mut self) -> Box<dyn ExtensionReader + '_> {
        Box::new(NoExtensions)
    }

    fn close(self: Box<Self>) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            self.keeper.abort();
            self.link.end().await;
        })
    }
}

/// Stop of the statement of a session.
struct ClickhouseCanceller {
    /// Requests of the session, which a stop goes beside.
    link: Arc<Link>,
    /// The statement it runs.
    running: Arc<Running>,
}

impl Canceller for ClickhouseCanceller {
    /// `KILL QUERY`: the statement fails with 394, the session goes on.
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move { self.running.stop(&self.link.without_session(), TRIES).await })
    }

    /// The session is ended here first, so that no statement of it starts,
    /// then its statement and itself on the server.
    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move {
            self.running.end();
            let stopped = self.running.stop(&self.link.without_session(), TRIES).await;
            self.link.end().await;
            stopped
        })
    }
}
