//! Connections a server connector opens beside a session, to the same
//! server and on the same namespace: the session's own connection is busy
//! with its statement, so reading its progress, looking up the types its
//! result names, or stopping it goes through another one.
//!
//! Each engine gives its connection as a `SideLink`: how it opens without
//! the initialisation statements of the session, reads rows as text, and
//! closes. Over it, `SideConnection` keeps one connection open from its
//! first use to its end, opens it again after a failure, and closes it in
//! the background when dropped; `SideConnection::once` opens one for a
//! single statement (`KILL QUERY`, `pg_terminate_backend`).

use std::future::Future;

use tokio::sync::Mutex;

use super::ServerTarget;
use crate::api::ConnectorError;
use crate::failure::DriverError;
use crate::sql_log;

/// Rows of a statement sent by Prisme, each value as text, `None` for
/// `NULL`.
pub(crate) type TextRows = Vec<Vec<Option<String>>>;

/// Connection of an engine, as a side connection uses it.
pub(crate) trait SideLink: Send + Sized + 'static {
    /// Error of a statement, told by the trace of the statements.
    type Error: DriverError + Into<ConnectorError> + Send;

    /// Opens a connection with the settings of `target`, which carry no
    /// initialisation statements nor read-only mode
    /// (`ServerTarget::bare`).
    fn open(target: &ServerTarget) -> impl Future<Output = Result<Self, ConnectorError>> + Send;

    /// Runs `sql` and reads its rows as text.
    fn rows(&mut self, sql: &str) -> impl Future<Output = Result<TextRows, Self::Error>> + Send;

    /// Is the connection unusable, its network or its protocol failed? A
    /// driver that does not tell it reports it by the failure of its next
    /// statement.
    fn is_broken(&self) -> bool {
        false
    }

    /// Closes the connection; a failure changes nothing, the connection is
    /// given up all the same.
    fn close(self) -> impl Future<Output = ()> + Send;
}

/// Connection beside a session, opened at its first use, so that a
/// session that never needs it costs nothing, then kept for the next ones.
pub(crate) struct SideConnection<L: SideLink> {
    /// Settings of the connection: those of the session, bare.
    target: ServerTarget,
    /// The connection, once opened.
    link: Mutex<Option<L>>,
}

impl<L: SideLink> SideConnection<L> {
    /// Side connection of a session opened with `target`, not opened yet.
    pub(crate) fn new(target: &ServerTarget) -> Self {
        Self {
            target: target.bare(),
            link: Mutex::new(None),
        }
    }

    /// Settings of the connection.
    pub(crate) fn target(&self) -> &ServerTarget {
        &self.target
    }

    /// Rows of `sql`, a reading of Prisme kept out of the history of the
    /// queries (`sql_log`), such as the progress read many times a second;
    /// `None` when the connection cannot open or the statement fails.
    pub(crate) async fn rows(&self, sql: &str) -> Option<TextRows> {
        self.read(sql, false).await
    }

    /// Rows of `sql`, traced in the history of the queries; `None` when
    /// the connection cannot open or the statement fails.
    pub(crate) async fn traced_rows(&self, sql: &str) -> Option<TextRows> {
        self.read(sql, true).await
    }

    /// Rows of `sql`, traced or not. A failure closes the connection: the
    /// next statement opens it again.
    async fn read(&self, sql: &str, traced: bool) -> Option<TextRows> {
        let mut link = self.link.lock().await;
        if let Some(broken) = link.take_if(|link| link.is_broken()) {
            broken.close().await;
        }
        if link.is_none() {
            *link = Some(L::open(&self.target).await.ok()?);
        }
        let opened = link.as_mut()?;
        let rows = if traced {
            sql_log::traced(sql, opened.rows(sql), count).await
        } else {
            opened.rows(sql).await
        };
        if rows.is_err()
            && let Some(failed) = link.take()
        {
            failed.close().await;
        }
        rows.ok()
    }

    /// Closes the connection, if it was opened.
    pub(crate) async fn close(mut self) {
        if let Some(link) = self.link.get_mut().take() {
            link.close().await;
        }
    }

    /// Runs `sql`, traced, on a connection of its own to the server of
    /// `target`, opened for it and closed after it, and reads its rows.
    ///
    /// # Errors
    ///
    /// When the connection cannot open, or the statement fails.
    pub(crate) async fn once(target: &ServerTarget, sql: &str) -> Result<TextRows, ConnectorError> {
        let mut link = L::open(&target.bare()).await?;
        let rows = sql_log::traced(sql, link.rows(sql), count).await;
        link.close().await;
        rows.map_err(Into::into)
    }
}

impl<L: SideLink> Drop for SideConnection<L> {
    /// Closes the connection in the background, when a runtime is there to
    /// run it.
    fn drop(&mut self) {
        let link = self.link.get_mut().take();
        if let (Some(link), Ok(runtime)) = (link, tokio::runtime::Handle::try_current()) {
            runtime.spawn(link.close());
        }
    }
}

/// Number of rows of a result, for the trace of its statement.
fn count(rows: &TextRows) -> Option<u64> {
    Some(rows.len() as u64)
}
