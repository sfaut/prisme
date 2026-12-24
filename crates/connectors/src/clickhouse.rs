//! ClickHouse connector, through its HTTP interface
//! (`docs/roadmaps/CLICKHOUSE.md`, decisions 3 and 16): each statement is a
//! request, its rows the text the server writes
//! (`TabSeparatedWithNamesAndTypes`), its settings the parameters of the URL.
//!
//! Each module holds one part, under the names every connector uses: what
//! the engine is and how it opens (`driver`), the session and the stop of
//! its statements (`session`), the statements and their rows, read one by
//! one (`statement`), the values and the types of the columns (`values`),
//! what a statement did (`outcome`), how far it has gone (`progress`), the
//! catalog (`catalog`) and the errors (`failure`). The client itself is made
//! of the requests (`http`) and of the session they share on the server
//! (`link`); `server_text` reads the pieces of SQL that the catalog gives as
//! text. Each statement Prisme sends itself is traced
//! for the history of the queries (`crate::sql_log`).
//!
//! The rest of Prisme reaches the connector through its driver alone
//! (`DRIVER`, the contracts of `crate::api`); the development servers of
//! the tests (`crate::test_servers`) prepare their databases with its
//! connection.

mod catalog;
mod driver;
mod failure;
mod http;
mod link;
mod outcome;
mod progress;
mod server_text;
mod session;
mod statement;
#[cfg(all(test, feature = "test-servers"))]
mod tests;
mod values;

pub(crate) use driver::DRIVER;

/// Runs `sql` on the development server of `target`, to prepare or end a
/// test: a database created, dropped.
///
/// # Panics
///
/// When the server does not answer, or refuses the statement.
#[cfg(feature = "test-servers")]
pub(crate) async fn run(target: &crate::server::ServerTarget, sql: &str) {
    let link = link::Link::beside(target).unwrap_or_else(|error| panic!("{error}"));
    link.rows(sql)
        .await
        .unwrap_or_else(|error| panic!("{sql}: {}", crate::api::ConnectorError::from(error)));
}
