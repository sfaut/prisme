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

/// Open connection to a MySQL or MariaDB server.
pub use mysql_async::Conn as Connection;

pub mod catalog;
mod driver;
mod failure;
mod outcome;
mod progress;
mod session;
mod statement;
mod values;

pub use driver::{
    CONNECT_TIMEOUT, DRIVER, MysqlDriver, MysqlTarget, ServerInfo, capabilities, connect,
    detect_flavor, is_supported, probe, server_info, source_info,
};
pub use failure::MysqlError;
pub use session::{
    current_database, in_transaction, kill_connection, kill_query, read_warnings, use_database,
};
pub use statement::{ResultStream, execute};
