//! A DuckDB connection as a session uses it, on the thread of the
//! connection (`files::BlockingSession`): its statements (`statement`), its
//! transaction state, its namespace (a catalog and a schema, changed by
//! `USE`), and its interruption (`InterruptHandle`, callable from any
//! thread, which stops a statement at its next step).
//!
//! The connection belongs to an instance shared by the sessions of its key
//! (`instances`): the connection holds the instance alive, and is dropped
//! before it.

use std::sync::Arc;

use duckdb_neo::connection::{Connection, InterruptHandle};
use duckdb_neo::error::DuckDBError;

use super::failure::cause;
use super::instances::Shared;
use super::outcome::Ending;
use super::progress::DuckdbProgress;
use super::statement;
use super::values::texts;
use crate::api::{ConnectorError, Namespace, ProgressReader, TransactionState, ZonedText};
use crate::blocking::{HeadSender, Interrupt, RowSender};
use crate::failure::FailureCause;
use crate::files::{BlockingSession, KnownDatabases};
use crate::quoting::quoted_name;

/// A connection of a DuckDB instance.
pub(crate) struct DuckdbConnection {
    /// The connection, dropped first.
    pub(super) connection: Connection,
    /// Its instance, shared with the other sessions of its key, held
    /// alive while the connection is.
    pub(super) instance: Arc<Shared>,
    /// Name of the catalog of the main database.
    pub(super) main: String,
    /// How its timestamps with time zone are written.
    pub(super) zoned_text: ZonedText,
}

impl BlockingSession for DuckdbConnection {
    type Ending = Ending;
    type Handle = InterruptHandle;

    fn interrupt_handle(&self) -> InterruptHandle {
        self.connection.interrupt_handle()
    }

    fn progress_reader(&self) -> Result<Arc<dyn ProgressReader>, ConnectorError> {
        Ok(Arc::new(DuckdbProgress::of(&self.connection)?))
    }

    fn run_to_end(&self, sql: &str) -> Result<(), FailureCause> {
        texts(&self.connection, sql, &[])
            .map(drop)
            .map_err(|error| cause(&error))
    }

    /// Nothing to refuse: DuckDB reads a path attached in SQL as a file,
    /// whatever its main database.
    fn check_text(_known: &KnownDatabases, _sql: &str) -> Result<(), ConnectorError> {
        Ok(())
    }

    fn execute(&mut self, sql: &str, head: HeadSender<Ending>, rows: RowSender<Ending>) {
        statement::run(&self.connection, self.zoned_text, sql, head, rows);
    }

    /// Two statements in a row see the same transaction only inside an
    /// explicit one (`txid_current()`, `docs/roadmaps/DUCKDB.md`, decision 17);
    /// a transaction aborted by an error refuses them until its `ROLLBACK`:
    /// it is failed.
    fn transaction_state(&mut self) -> Result<TransactionState, ConnectorError> {
        let sql = "SELECT txid_current()";
        let read = || texts(&self.connection, sql, &[]);
        match (read(), read()) {
            (Ok(first), Ok(second)) => Ok(TransactionState::open_if(first == second)),
            (Err(error), _) | (_, Err(error)) if error.code == DuckDBError::DatabaseTransaction => {
                Ok(TransactionState::Failed)
            }
            (Err(error), _) | (_, Err(error)) => Err(error.into()),
        }
    }

    fn current_namespace(&mut self) -> Result<Option<Namespace>, ConnectorError> {
        let rows = texts(
            &self.connection,
            "SELECT current_database(), current_schema()",
            &[],
        )?;
        Ok(rows
            .into_iter()
            .next()
            .map(|row| Namespace(row.into_iter().map(Option::unwrap_or_default).collect())))
    }

    fn switch_namespace(&mut self, namespace: &Namespace) -> Result<(), ConnectorError> {
        let path: Vec<String> = namespace.0.iter().map(|name| quoted_name(name)).collect();
        texts(&self.connection, &format!("USE {}", path.join(".")), &[])?;
        Ok(())
    }
}

impl Interrupt for InterruptHandle {
    fn interrupt(&self) {
        // A connection already gone has nothing to stop.
        let _ = InterruptHandle::interrupt(self);
    }
}

#[cfg(test)]
mod tests {
    use duckdb_neo::environment::{Environment, StorageLocation};

    use super::*;

    fn session() -> DuckdbConnection {
        let instance = Arc::new(Shared::new(
            Environment::new()
                .unwrap()
                .open(StorageLocation::InMemory)
                .unwrap(),
        ));
        DuckdbConnection {
            connection: instance.instance.connect().unwrap(),
            instance,
            main: "memory".to_string(),
            zoned_text: ZonedText::Session,
        }
    }

    #[test]
    fn tells_an_open_transaction_then_failed() {
        let mut session = session();
        assert_eq!(session.transaction_state().unwrap(), TransactionState::None);
        session.run_to_end("BEGIN").unwrap();
        assert_eq!(session.transaction_state().unwrap(), TransactionState::Open);
        session.run_to_end("SELECT * FROM missing").unwrap_err();
        assert_eq!(
            session.transaction_state().unwrap(),
            TransactionState::Failed
        );
        session.run_to_end("ROLLBACK").unwrap();
        assert_eq!(session.transaction_state().unwrap(), TransactionState::None);
    }

    #[test]
    fn changes_its_namespace() {
        let mut session = session();
        assert_eq!(
            session.current_namespace().unwrap(),
            Some(Namespace(vec!["memory".to_string(), "main".to_string()]))
        );
        session
            .run_to_end("CREATE SCHEMA \"other \"\"one\"\"\"")
            .unwrap();
        let other = Namespace(vec!["memory".to_string(), "other \"one\"".to_string()]);
        session.switch_namespace(&other).unwrap();
        assert_eq!(session.current_namespace().unwrap(), Some(other));
    }
}
