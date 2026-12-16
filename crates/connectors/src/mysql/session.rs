//! A session on a MySQL or MariaDB server (`Session`): one connection,
//! its current database (`USE`), its transaction state, the warnings of its
//! last statement, and the stop of its statements and the reading of their
//! progress through a second connection (`Canceller`, `ProgressReader`).

use std::sync::Arc;

use futures_util::future::BoxFuture;
use mysql_async::Conn;
use mysql_async::consts::StatusFlags;
use mysql_async::prelude::Queryable;

use super::catalog::MysqlCatalog;
use super::driver::connect;
use super::outcome;
use super::progress::MysqlProgress;
use super::statement::{MysqlRows, columns_of, execute};
use crate::api::{
    Attachments, Canceller, CatalogReader, ConnectorError, ExtensionReader, FileReader, Namespace,
    NoAttachments, NoExtensions, NoFiles, ProgressReader, Rows, Session, SourceInfo,
    TransactionState,
};
use crate::flavor::Flavor;
use crate::outcome::Notice;
use crate::server::ServerTarget;
use crate::sql_log;

/// Session on a MySQL or MariaDB server: one connection.
pub(super) struct MysqlSession {
    /// Connection to the server.
    pub(super) connection: Conn,
    /// Settings the connection opened with, for the connection of a stop.
    pub(super) target: ServerTarget,
    /// Identity of the server, read when the session opened.
    pub(super) info: SourceInfo,
}

impl Session for MysqlSession {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn execute<'a>(
        &'a mut self,
        sql: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn Rows<'a> + 'a>, ConnectorError>> {
        Box::pin(async move {
            let stream = execute(&mut self.connection, sql).await?;
            let columns = columns_of(&stream);
            Ok(Box::new(MysqlRows { stream, columns }) as Box<dyn Rows<'a> + 'a>)
        })
    }

    fn current_namespace(&mut self) -> BoxFuture<'_, Result<Option<Namespace>, ConnectorError>> {
        Box::pin(async move {
            let database = current_database(&mut self.connection).await?;
            Ok(database.map(Namespace::single))
        })
    }

    fn switch_namespace<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async move { use_database(&mut self.connection, namespace.name()).await })
    }

    fn transaction_state(
        &mut self,
        check: bool,
    ) -> BoxFuture<'_, Result<TransactionState, ConnectorError>> {
        Box::pin(async move {
            let open = in_transaction(&mut self.connection, check).await?;
            Ok(TransactionState::open_if(open))
        })
    }

    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>> {
        Box::pin(async move { read_warnings(&mut self.connection).await })
    }

    fn canceller(&self) -> Arc<dyn Canceller> {
        Arc::new(MysqlCanceller {
            target: self.target.clone(),
            connection_id: self.connection.id(),
        })
    }

    fn progress_reader(&self) -> Arc<dyn ProgressReader> {
        let mariadb = self.info.flavor == Flavor::MariaDb;
        Arc::new(MysqlProgress::new(
            &self.target,
            self.connection.id(),
            mariadb,
        ))
    }

    fn catalog(&mut self) -> Box<dyn CatalogReader + '_> {
        let mariadb = self.info.flavor == Flavor::MariaDb;
        Box::new(MysqlCatalog::new(&mut self.connection, mariadb))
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
            // The session ends: a failure to disconnect changes nothing.
            let _ = self.connection.disconnect().await;
        })
    }
}

/// Current database on an open connection (`SELECT DATABASE()`), `None` if none.
///
/// It changes with `USE`, or with the database chosen in the saved connection.
pub(super) async fn current_database(
    connection: &mut Conn,
) -> Result<Option<String>, ConnectorError> {
    let sql = "SELECT DATABASE()";
    let database: Option<Option<String>> =
        sql_log::traced(sql, connection.query_first(sql), first_row).await?;
    Ok(database.flatten())
}

/// Warnings and notes of the last statement of the connection
/// (`SHOW WARNINGS`), which its OK packet only counts: to read before the
/// next statement, which clears them. The server keeps `max_error_count`
/// of them (64 by default).
pub(super) async fn read_warnings(connection: &mut Conn) -> Result<Vec<Notice>, ConnectorError> {
    let sql = "SHOW WARNINGS";
    let rows: Vec<(String, u32, String)> =
        sql_log::traced(sql, connection.query(sql), |rows: &Vec<_>| {
            Some(rows.len() as u64)
        })
        .await?;
    Ok(rows
        .into_iter()
        .map(|(level, code, message)| outcome::notice(&level, code, message))
        .collect())
}

/// Changes the current database (`USE`), for example so that an extra
/// connection takes the database chosen in the session.
pub(super) async fn use_database(
    connection: &mut Conn,
    database: &str,
) -> Result<(), ConnectorError> {
    let sql = format!("USE `{}`", database.replace('`', "``"));
    sql_log::traced(&sql, connection.query_drop(&sql), |_| None).await?;
    Ok(())
}

/// Is a transaction open on the connection? The server tells it in the
/// status of each successful answer (`SERVER_STATUS_IN_TRANS`), which the
/// driver keeps from the last one. An error carries no status, and may have
/// ended the transaction (deadlock, statement that commits implicitly): the
/// status is then read again from the answer to a ping (`COM_PING`, a
/// command of the protocol, without SQL). With `check`, the ping is sent in
/// any case, after a `COMMIT` or a `ROLLBACK`, which can close the
/// connection (`RELEASE`, `completion_type = 2`).
///
/// # Errors
///
/// Fails if the connection is lost: the server closed it, or the network.
pub(super) async fn in_transaction(
    connection: &mut Conn,
    check: bool,
) -> Result<bool, ConnectorError> {
    if check || connection.last_ok_packet().is_none() {
        connection.ping().await?;
    }
    Ok(connection.last_ok_packet().is_some_and(|ok| {
        ok.status_flags()
            .contains(StatusFlags::SERVER_STATUS_IN_TRANS)
    }))
}

/// Stop of the statement of a session, through a second connection: the
/// first one is busy reading.
struct MysqlCanceller {
    /// Settings of the session's connection.
    target: ServerTarget,
    /// Id of the session's connection on the server (`Conn::id()`).
    connection_id: u32,
}

impl Canceller for MysqlCanceller {
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move { kill_query(&self.target, self.connection_id).await })
    }

    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move { kill_connection(&self.target, self.connection_id).await })
    }
}

/// Interrupts the running query on connection `connection_id` (`Conn::id()`).
///
/// Goes through a second connection, as the first one is busy with the query.
/// The interrupted connection stays open and reusable.
pub(super) async fn kill_query(
    target: &ServerTarget,
    connection_id: u32,
) -> Result<(), ConnectorError> {
    kill(target, "QUERY", connection_id).await
}

/// Closes connection `connection_id` (`Conn::id()`) on the server, which
/// stops its running query, through a second connection.
///
/// Unlike `kill_query`, a stop that reaches the server before the query
/// stops it all the same: the connection is gone. Its owner has nothing more
/// to read than the rows already on their way, which `Conn::disconnect`
/// reads before closing.
pub(super) async fn kill_connection(
    target: &ServerTarget,
    connection_id: u32,
) -> Result<(), ConnectorError> {
    kill(target, "CONNECTION", connection_id).await
}

/// Runs `KILL <what> <connection_id>` (`QUERY` or `CONNECTION`) on a
/// connection of its own to the server of `target`, then closes it.
async fn kill(target: &ServerTarget, what: &str, connection_id: u32) -> Result<(), ConnectorError> {
    let mut connection = connect(target).await?;
    let sql = format!("KILL {what} {connection_id}");
    sql_log::traced(&sql, connection.query_drop(&sql), |_| None).await?;
    connection.disconnect().await?;
    Ok(())
}

/// Number of rows of a `query_first` result: 1 or 0.
pub(super) fn first_row<T>(row: &Option<T>) -> Option<u64> {
    Some(u64::from(row.is_some()))
}
