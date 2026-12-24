//! PostgreSQL connector, through Prisme's own client of its protocol, over
//! `postgres-protocol` (`docs/roadmaps/POSTGRESQL.md`, decision 3): each
//! statement in one round trip, its values as the text of the server, the
//! types and origins of its columns, the transaction state of each
//! `ReadyForQuery`.
//!
//! Each module holds one part, under the names every connector uses: what
//! the engine is and how it opens (`driver`), the session on a connection
//! and the stop of its statements (`session`), the statements and their
//! rows, read one by one (`statement`), the values and the types of the
//! columns (`values`), what a statement did (`outcome`), the catalog
//! (`catalog`), the extensions (`extensions`), and the errors of the
//! connection (`failure`), with the names of their codes (`sqlstate`). The
//! protocol itself (`wire`) and its TLS (`tls`) are the client of Prisme.
//! Each statement Prisme sends itself is traced for the history of the
//! queries (`crate::sql_log`).
//!
//! The rest of Prisme reaches the connector through its driver alone
//! (`DRIVER`, the contracts of `crate::api`); the development servers of
//! the tests (`crate::test_servers`) prepare their databases with its
//! connection.

mod catalog;
mod driver;
mod extensions;
mod failure;
mod outcome;
mod progress;
mod session;
mod sqlstate;
mod statement;
#[cfg(all(test, feature = "test-servers"))]
mod tests;
mod tls;
mod values;
mod wire;

pub(crate) use driver::DRIVER;

/// Runs `sql` on a connection of the development server of `target`, to
/// prepare or end a test: a database created, dropped.
///
/// # Panics
///
/// When the server does not answer, or refuses the statement.
#[cfg(feature = "test-servers")]
pub(crate) async fn run(target: &crate::server::ServerTarget, sql: &str) {
    let mut wire = driver::connect(target, &[])
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let ran = driver::rows(&mut wire, sql).await;
    wire.close().await;
    ran.unwrap_or_else(|error| panic!("{sql}: {error}"));
}
