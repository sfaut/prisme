//! A SQLite connection as a session uses it, on the thread of the
//! connection (`files::BlockingSession`): its statements (`statement`), its
//! transaction state, its namespace (always `main`), and its interruption
//! (`sqlite3_interrupt`, callable from any thread).

use std::sync::Arc;

use prisme_dialects::sqlite::files::{attached_paths, file_uri};
use rusqlite::{Connection, InterruptHandle};

use super::MAIN_SCHEMA;
use super::databases;
use super::failure::cause;
use super::outcome::Ending;
use super::statement;
use crate::api::{ConnectorError, Namespace, NoProgress, ProgressReader, TransactionState};
use crate::blocking::{HeadSender, Interrupt, RowSender};
use crate::failure::FailureCause;
use crate::files::{BlockingSession, KnownDatabases};
use crate::location::Scheme;

impl BlockingSession for Connection {
    type Ending = Ending;
    type Handle = InterruptHandle;

    fn interrupt_handle(&self) -> InterruptHandle {
        self.get_interrupt_handle()
    }

    /// SQLite tells nothing of a running statement: its progress handler
    /// only says that it works (`docs/reference/SQL-COMPARISON.md`, section
    /// 3.19).
    fn progress_reader(&self) -> Result<Arc<dyn ProgressReader>, ConnectorError> {
        Ok(Arc::new(NoProgress))
    }

    fn run_to_end(&self, sql: &str) -> Result<(), FailureCause> {
        databases::run_to_end(self, sql).map_err(|error| cause(&error))
    }

    /// Refuses the text `sql` if it attaches a file by its path alone while
    /// the main database is in memory: opened in the file system `memdb`,
    /// that database would make SQLite attach an empty database in memory
    /// under the name of the path, instead of the file. The error gives the
    /// URI that names the file system of the disk.
    fn check_text(known: &KnownDatabases, sql: &str) -> Result<(), ConnectorError> {
        let in_memory = known
            .location(MAIN_SCHEMA)
            .is_some_and(|location| location.scheme == Scheme::Memory);
        if !in_memory {
            return Ok(());
        }
        match attached_paths(sql).into_iter().next() {
            Some(path) => Err(ConnectorError::AttachPathInMemory {
                uri: file_uri(&path, false),
                path,
            }),
            None => Ok(()),
        }
    }

    fn execute(&mut self, sql: &str, head: HeadSender<Ending>, rows: RowSender<Ending>) {
        statement::run(self, sql, head, rows);
    }

    /// A failed statement leaves the transaction open and usable, as in
    /// MySQL: SQLite rolls back the statement alone.
    fn transaction_state(&mut self) -> Result<TransactionState, ConnectorError> {
        Ok(TransactionState::open_if(!self.is_autocommit()))
    }

    /// Never read: SQLite does not change namespaces.
    fn current_namespace(&mut self) -> Result<Option<Namespace>, ConnectorError> {
        Ok(Some(Namespace::single(MAIN_SCHEMA)))
    }

    fn switch_namespace(&mut self, _namespace: &Namespace) -> Result<(), ConnectorError> {
        Err(ConnectorError::Unsupported(
            "changing the schema of a session",
        ))
    }
}

impl Interrupt for InterruptHandle {
    fn interrupt(&self) {
        InterruptHandle::interrupt(self);
    }
}
