//! Engines whose driver blocks (SQLite, DuckDB): each connection lives on a
//! thread of its own, which owns it, and runs the orders that the async side
//! sends it, one after the other.
//!
//! The server is asynchronous (`tokio`): a call that blocks would hold one
//! of its threads. A `Worker` moves the connection to a dedicated thread
//! instead, where it never leaves: the connection need not be `Send`. An
//! order is a closure run on the connection; its result comes back through
//! a channel the async side awaits. The orders queue: the next one starts
//! when the previous one ended, as statements do on a connection.
//!
//! A result read row by row is an order that sends its rows through a
//! bounded channel (`tokio::sync::mpsc`), which holds the thread while the
//! reader is behind (back-pressure), and ends the order when the reader is
//! gone. Stopping a running order goes through the interruption of the
//! engine, which can be called from any thread (the `InterruptHandle` of
//! SQLite and of DuckDB).
//!
//! An order runs in the `tracing` span of the task that sent it: the
//! statements it traces (`sql_log`) keep the context the server gives them
//! (user, connection, action), as on the async side.
//!
//! The rest is what every such engine shares above its library: the
//! protocol of a result read in a stream (`Head`, then `Message`s, sent by
//! `send_rows`), its reader on the async side (`BlockingRows`, which
//! implements `Rows`), the interruption of a session (`Interrupt`,
//! `BlockingCanceller`) and the worker whose orders fail once its session
//! was ended (`Guarded`).

use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use futures_util::future::BoxFuture;
use prisme_dialects::verb::StatementVerb;
use tokio::sync::{mpsc as stream, oneshot};

use crate::api::{Canceller, ColumnMeta, ConnectorError, Rows};
use crate::columns::Cell;
use crate::failure::FailureCause;
use crate::outcome::StatementOutcome;

/// Order sent to the thread of a connection.
type Order<T> = Box<dyn FnOnce(&mut T) + Send>;

/// The thread of a connection stopped: the connection is closed, or its
/// thread could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the thread of the connection stopped")]
pub struct Stopped;

impl From<Stopped> for ConnectorError {
    fn from(stopped: Stopped) -> Self {
        Self::Query(FailureCause::Driver {
            message: stopped.to_string(),
        })
    }
}

/// Connection held by a thread of its own. Dropping the worker ends the
/// thread once its last order ran, which closes the connection; `close`
/// waits for it.
pub(crate) struct Worker<T> {
    /// Orders to the thread.
    orders: mpsc::Sender<Order<T>>,
    /// Told by the thread once it closed the connection.
    closed: oneshot::Receiver<()>,
}

impl<T: 'static> Worker<T> {
    /// Starts a thread named `name`, which opens its connection with `open`,
    /// then waits for its orders. Returns the error of `open` if it fails, the
    /// thread ending then.
    ///
    /// # Errors
    ///
    /// Fails with the error of `open`, or `Stopped` if the thread could not
    /// start.
    pub(crate) async fn spawn<E: Send + 'static>(
        name: &str,
        open: impl FnOnce() -> Result<T, E> + Send + 'static,
    ) -> Result<Result<Self, E>, Stopped> {
        let (orders, received) = mpsc::channel::<Order<T>>();
        let (opened, opening) = oneshot::channel();
        let (closing, closed) = oneshot::channel();
        let span = tracing::Span::current();
        thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                let mut connection = match span.in_scope(open) {
                    Ok(connection) => {
                        let _ = opened.send(Ok(()));
                        connection
                    }
                    Err(error) => {
                        let _ = opened.send(Err(error));
                        return;
                    }
                };
                // Ends when every sender is dropped: the worker is gone.
                for order in received {
                    order(&mut connection);
                }
                drop(connection);
                let _ = closing.send(());
            })
            .map_err(|_| Stopped)?;
        Ok(opening
            .await
            .map_err(|_| Stopped)?
            .map(|()| Self { orders, closed }))
    }

    /// Ends the thread once its last order ran, and waits until it closed
    /// the connection: what the connection held, a file or an instance of
    /// its engine, is released when it returns.
    pub(crate) async fn close(self) {
        drop(self.orders);
        // An error means the thread stopped on a panic, which dropped the
        // connection too.
        let _ = self.closed.await;
    }

    /// Runs `order` on the connection, after the orders sent before it, and
    /// returns its result.
    ///
    /// # Errors
    ///
    /// Fails if the thread stopped (a panic of an order).
    pub(crate) async fn run<R: Send + 'static>(
        &self,
        order: impl FnOnce(&mut T) -> R + Send + 'static,
    ) -> Result<R, Stopped> {
        let (done, result) = oneshot::channel();
        self.send(move |connection| {
            let _ = done.send(order(connection));
        })?;
        result.await.map_err(|_| Stopped)
    }

    /// Sends `order` to the connection, without waiting for it: an order
    /// that answers through a channel of its own (the rows of a result). It
    /// runs in the current span.
    ///
    /// # Errors
    ///
    /// Fails if the thread stopped.
    pub(crate) fn send(&self, order: impl FnOnce(&mut T) + Send + 'static) -> Result<(), Stopped> {
        let span = tracing::Span::current();
        self.orders
            .send(Box::new(move |connection| {
                span.in_scope(|| order(connection))
            }))
            .map_err(|_| Stopped)
    }
}

/// Rows sent ahead of the reader of a result at most.
pub(crate) const ROWS_AHEAD: usize = 256;

/// What a statement wrote, read by its engine once it ran, and the outcome
/// the session tells of it.
pub(crate) trait Ending: Send + Default + 'static {
    /// Outcome of the statement of verb `verb` that ended so.
    fn outcome(&self, verb: StatementVerb) -> StatementOutcome;
}

/// Start of a result: its columns, its first row, and its end when it has
/// at most one row. The first row is read before the head is sent: a
/// statement can fail at its first step as at its preparation.
pub(crate) struct Head<E> {
    /// Columns of the result, empty for a statement without rows.
    pub columns: Vec<ColumnMeta>,
    /// First row, `None` for a result without rows.
    pub first: Option<Vec<Cell>>,
    /// End of the statement, when it ended with its first row.
    pub ending: Option<E>,
}

/// Message of the thread of a connection to the reader of a result, after
/// its head.
pub(crate) enum Message<E> {
    /// Next row.
    Row(Vec<Cell>),
    /// The statement ran to its end.
    End(E),
    /// The statement failed after its first row.
    Failed(ConnectorError),
}

/// Sender of the head of a result.
pub(crate) type HeadSender<E> = oneshot::Sender<Result<Head<E>, ConnectorError>>;

/// Sender of the rows of a result, after its head.
pub(crate) type RowSender<E> = stream::Sender<Message<E>>;

/// How the sending of the rows of a result stopped.
pub(crate) enum Streamed {
    /// Every row was sent: the engine sends the end of the statement.
    Ended,
    /// Reading a row failed: the engine sends the error.
    Failed(ConnectorError),
    /// The reader went away: the engine drops the statement.
    Abandoned,
}

/// Sends to the reader the rows that `next` reads, until the last one, a
/// failure, or the reader gone. The channel holds the thread while the
/// reader is behind.
pub(crate) fn send_rows<E>(
    rows: &RowSender<E>,
    mut next: impl FnMut() -> Result<Option<Vec<Cell>>, ConnectorError>,
) -> Streamed {
    loop {
        match next() {
            Ok(Some(row)) => {
                if rows.blocking_send(Message::Row(row)).is_err() {
                    return Streamed::Abandoned;
                }
            }
            Ok(None) => return Streamed::Ended,
            Err(error) => return Streamed::Failed(error),
        }
    }
}

/// Error of an order that arrives once its session was ended.
fn ended() -> ConnectorError {
    ConnectorError::Query(FailureCause::Driver {
        message: "the session was ended".to_string(),
    })
}

/// Worker of a session, whose orders fail once the session was ended
/// (`BlockingCanceller::terminate`), even an order that arrives after the
/// interruption of the running statement.
pub(crate) struct Guarded<T> {
    /// Thread of the connection.
    worker: Worker<T>,
    /// Was the session ended?
    ended: Arc<AtomicBool>,
}

impl<T: 'static> Guarded<T> {
    /// Guards the orders of `worker`.
    pub(crate) fn new(worker: Worker<T>) -> Self {
        Self {
            worker,
            ended: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Closes the connection, once its last order ran (`Worker::close`).
    pub(crate) async fn close(self) {
        self.worker.close().await;
    }

    /// Canceller of the session, which interrupts its statements by
    /// `handle`, and ends it.
    pub(crate) fn canceller<H: Interrupt>(&self, handle: H) -> Arc<BlockingCanceller<H>> {
        Arc::new(BlockingCanceller {
            handle,
            ended: Arc::clone(&self.ended),
        })
    }

    /// Runs `order` on the connection, unless the session was ended.
    ///
    /// # Errors
    ///
    /// Fails with the error of `order`, if the session was ended, or if the
    /// thread stopped.
    pub(crate) async fn run<R: Send + 'static>(
        &self,
        order: impl FnOnce(&mut T) -> Result<R, ConnectorError> + Send + 'static,
    ) -> Result<R, ConnectorError> {
        let ended = Arc::clone(&self.ended);
        self.worker
            .run(move |connection| {
                if ended.load(Ordering::SeqCst) {
                    return Err(self::ended());
                }
                order(connection)
            })
            .await?
    }

    /// Runs the statement that `read` reads on the connection, unless the
    /// session was ended, and returns its result once its head came back.
    /// `read` sends the head, then the other rows and the end.
    ///
    /// # Errors
    ///
    /// Fails if the statement failed before its first row, if the session
    /// was ended, or if the thread stopped.
    pub(crate) async fn execute<'a, E: Ending>(
        &'a self,
        read: impl FnOnce(&mut T, HeadSender<E>, RowSender<E>) + Send + 'static,
    ) -> Result<BlockingRows<'a, E>, ConnectorError> {
        let (head_sender, head) = oneshot::channel();
        let (rows_sender, rows) = stream::channel(ROWS_AHEAD);
        let ended = Arc::clone(&self.ended);
        self.worker.send(move |connection| {
            if ended.load(Ordering::SeqCst) {
                let _ = head_sender.send(Err(self::ended()));
                return;
            }
            read(connection, head_sender, rows_sender);
        })?;
        let head = head.await.map_err(|_| Stopped)??;
        Ok(BlockingRows {
            columns: head.columns,
            first: head.first,
            ending: head.ending,
            failed: false,
            rows,
            session: PhantomData,
        })
    }
}

/// Result of a statement being read: its head, then the rows the thread of
/// the connection sends.
pub(crate) struct BlockingRows<'a, E> {
    /// Columns of the result.
    columns: Vec<ColumnMeta>,
    /// First row, not given yet.
    first: Option<Vec<Cell>>,
    /// What the statement wrote, once it ended.
    ending: Option<E>,
    /// Did the statement fail after its first row?
    failed: bool,
    /// Rows sent by the thread of the connection.
    rows: stream::Receiver<Message<E>>,
    /// The session, borrowed until the result is dropped.
    session: PhantomData<&'a mut ()>,
}

impl<'a, E: Ending> Rows<'a> for BlockingRows<'a, E> {
    fn columns(&self) -> &[ColumnMeta] {
        &self.columns
    }

    fn next_row(&mut self) -> BoxFuture<'_, Result<Option<Vec<Cell>>, ConnectorError>> {
        Box::pin(async move {
            if let Some(first) = self.first.take() {
                return Ok(Some(first));
            }
            if self.ending.is_some() || self.failed {
                return Ok(None);
            }
            match self.rows.recv().await {
                Some(Message::Row(row)) => Ok(Some(row)),
                Some(Message::End(ending)) => {
                    self.ending = Some(ending);
                    Ok(None)
                }
                Some(Message::Failed(error)) => {
                    self.failed = true;
                    Err(error)
                }
                None => Err(Stopped.into()),
            }
        })
    }

    fn outcome(&self, verb: StatementVerb) -> StatementOutcome {
        match &self.ending {
            Some(ending) => ending.outcome(verb),
            None => E::default().outcome(verb),
        }
    }

    fn discard(self: Box<Self>) -> BoxFuture<'a, ()> {
        // Without its reader, the thread stops at the next row and drops the
        // statement: the session takes its next order after it.
        drop(self);
        Box::pin(async {})
    }
}

/// Interruption of the running statement of a connection, callable from
/// any thread.
pub(crate) trait Interrupt: Send + Sync + 'static {
    /// Interrupts the running statement, if any.
    fn interrupt(&self);
}

/// Interruption of the statements of a session, from another task.
pub(crate) struct BlockingCanceller<H> {
    /// Interruption of the running statement of the connection.
    handle: H,
    /// Was the session ended? Its waiting orders fail then.
    ended: Arc<AtomicBool>,
}

impl<H: Interrupt> Canceller for BlockingCanceller<H> {
    fn interrupt(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        self.handle.interrupt();
        Box::pin(async { Ok(()) })
    }

    fn terminate(&self) -> BoxFuture<'_, Result<(), ConnectorError>> {
        self.ended.store(true, Ordering::SeqCst);
        self.handle.interrupt();
        Box::pin(async { Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_the_orders_in_turn_on_its_own_thread() {
        let worker = Worker::spawn("test", || Ok::<_, ()>(Vec::new()))
            .await
            .unwrap()
            .unwrap();
        let here = thread::current().id();
        for value in 0..3 {
            worker
                .send(move |values: &mut Vec<i32>| values.push(value))
                .unwrap();
        }
        let (values, there) = worker
            .run(|values| (values.clone(), thread::current().id()))
            .await
            .unwrap();
        assert_eq!(values, [0, 1, 2]);
        assert_ne!(there, here);
    }

    #[tokio::test]
    async fn gives_the_error_of_the_opening() {
        let opened = Worker::<()>::spawn("test", || Err("no file"))
            .await
            .unwrap();
        assert_eq!(opened.err(), Some("no file"));
    }

    #[tokio::test]
    async fn a_panic_stops_the_thread() {
        let worker = Worker::spawn("test", || Ok::<_, ()>(0))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            worker.run(|_: &mut i32| panic!("order")).await,
            Err::<(), _>(Stopped)
        );
        assert_eq!(worker.run(|value| *value).await, Err(Stopped));
    }

    /// Connection that tells when it is dropped.
    struct Tracked(Arc<AtomicBool>);

    impl Drop for Tracked {
        fn drop(&mut self) {
            thread::sleep(std::time::Duration::from_millis(50));
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn close_returns_once_the_connection_is_dropped() {
        let dropped = Arc::new(AtomicBool::new(false));
        let tracked = Arc::clone(&dropped);
        let worker = Worker::spawn("test", move || Ok::<_, ()>(Tracked(tracked)))
            .await
            .unwrap()
            .unwrap();
        worker.send(|_| ()).unwrap();
        worker.close().await;
        assert!(dropped.load(Ordering::SeqCst));
    }
}
