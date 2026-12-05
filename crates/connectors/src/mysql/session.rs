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
use super::driver::{MysqlTarget, connect};
use super::failure::MysqlError;
use super::outcome;
use super::progress::MysqlProgress;
use super::statement::{MysqlRows, columns_of, execute};
use crate::api::{
    AttachedDatabase, Canceller, CatalogReader, ConnectorError, DatabaseState, ExtensionReader,
    FileDatabase, FileReader, Namespace, NoExtensions, NoFiles, ProgressReader, Rows, Session,
    SourceInfo,
};
use crate::flavor::Flavor;
use crate::location::Location;
use crate::outcome::Notice;
use crate::sql_log;

/// Session on a MySQL or MariaDB server: one connection.
pub(super) struct MysqlSession {
    /// Connection to the server.
    pub(super) connection: Conn,
    /// Settings the connection opened with, for the connection of a stop.
    pub(super) target: MysqlTarget,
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
        Box::pin(async move { Ok(use_database(&mut self.connection, namespace.name()).await?) })
    }

    fn transaction_state(&mut self, check: bool) -> BoxFuture<'_, Result<bool, ConnectorError>> {
        Box::pin(async move { Ok(in_transaction(&mut self.connection, check).await?) })
    }

    fn notices(&mut self) -> BoxFuture<'_, Result<Vec<Notice>, ConnectorError>> {
        Box::pin(async move { Ok(read_warnings(&mut self.connection).await?) })
    }

    /// Refused: a server has no databases to attach
    /// (`Capabilities::attachments` is false).
    fn attach<'a>(
        &'a mut self,
        _database: &'a FileDatabase,
    ) -> BoxFuture<'a, Result<DatabaseState, ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported("attaching a database")) })
    }

    /// Refused, as `attach`.
    fn detach<'a>(&'a mut self, _alias: &'a str) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported("detaching a database")) })
    }

    /// Refused, as `attach`.
    fn databases(&mut self) -> BoxFuture<'_, Result<Vec<AttachedDatabase>, ConnectorError>> {
        Box::pin(async {
            Err(ConnectorError::Unsupported(
                "listing the attached databases",
            ))
        })
    }

    /// Refused, as `attach`.
    fn backup<'a>(
        &'a mut self,
        _alias: &'a str,
        _location: &'a Location,
    ) -> BoxFuture<'a, Result<(), ConnectorError>> {
        Box::pin(async { Err(ConnectorError::Unsupported("copying a database")) })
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
pub async fn current_database(connection: &mut Conn) -> Result<Option<String>, MysqlError> {
    let sql = "SELECT DATABASE()";
    let database: Option<Option<String>> =
        sql_log::traced(sql, connection.query_first(sql), first_row).await?;
    Ok(database.flatten())
}

/// Warnings and notes of the last statement of the connection
/// (`SHOW WARNINGS`), which its OK packet only counts: to read before the
/// next statement, which clears them. The server keeps `max_error_count`
/// of them (64 by default).
pub async fn read_warnings(connection: &mut Conn) -> Result<Vec<Notice>, MysqlError> {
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
pub async fn use_database(connection: &mut Conn, database: &str) -> Result<(), MysqlError> {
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
pub async fn in_transaction(connection: &mut Conn, check: bool) -> Result<bool, MysqlError> {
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
    target: MysqlTarget,
    /// Id of the session's connection on the server (`Conn::id()`).
    connection_id: u32,
}

impl Canceller for MysqlCanceller {
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move { Ok(kill_query(&self.target, self.connection_id).await?) })
    }

    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        Box::pin(async move { Ok(kill_connection(&self.target, self.connection_id).await?) })
    }
}

/// Interrupts the running query on connection `connection_id` (`Conn::id()`).
///
/// Goes through a second connection, as the first one is busy with the query.
/// The interrupted connection stays open and reusable.
pub async fn kill_query(target: &MysqlTarget, connection_id: u32) -> Result<(), MysqlError> {
    let mut connection = connect(target).await?;
    let sql = format!("KILL QUERY {connection_id}");
    sql_log::traced(&sql, connection.query_drop(&sql), |_| None).await?;
    connection.disconnect().await?;
    Ok(())
}

/// Closes connection `connection_id` (`Conn::id()`) on the server, which
/// stops its running query, through a second connection.
///
/// Unlike `kill_query`, a stop that reaches the server before the query
/// stops it all the same: the connection is gone. Its owner has nothing more
/// to read than the rows already on their way, which `Conn::disconnect`
/// reads before closing.
pub async fn kill_connection(target: &MysqlTarget, connection_id: u32) -> Result<(), MysqlError> {
    let mut connection = connect(target).await?;
    let sql = format!("KILL CONNECTION {connection_id}");
    sql_log::traced(&sql, connection.query_drop(&sql), |_| None).await?;
    connection.disconnect().await?;
    Ok(())
}

/// Number of rows of a `query_first` result: 1 or 0.
pub(super) fn first_row<T>(row: &Option<T>) -> Option<u64> {
    Some(u64::from(row.is_some()))
}
