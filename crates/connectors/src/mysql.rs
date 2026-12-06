//! MySQL and MariaDB connector, with the `mysql_async` driver.
//!
//! Both engines share the same protocol and the same driver, but Prisme
//! treats them as two distinct dialects (rule 1 of `CLAUDE.md`). The flavor
//! is detected on connection through `SELECT VERSION()`, whose result
//! contains "MariaDB" for the latter.
//!
//! Each module holds one part, under the names every connector uses: what
//! the engine is and how it opens (`driver`), the session on a connection
//! and the stop of its statements (`session`), the statements and their
//! rows, read one by one (`statement`), the values and the types of the
//! columns (`values`), what a statement did (`outcome`), the catalog
//! (`catalog`), and the errors of the driver (`failure`). Each statement
//! sent is traced for the history of the queries (`crate::sql_log`).
//!
//! The rest of Prisme reaches the connector through its driver alone
//! (`DRIVER`, the contracts of `crate::api`); the development servers of
//! the tests (`crate::test_servers`) prepare their databases with its
//! connection.

mod catalog;
mod driver;
mod failure;
mod outcome;
mod progress;
mod session;
mod statement;
mod values;

#[cfg(all(test, feature = "test-servers"))]
mod tests;

#[cfg(feature = "test-servers")]
pub(crate) use driver::connect;
pub use driver::{DRIVER, capabilities};
#[cfg(feature = "test-servers")]
pub(crate) use mysql_async::Conn as Connection;
#[cfg(feature = "test-servers")]
pub(crate) use statement::execute;
