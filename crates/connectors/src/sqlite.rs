//! Connector of SQLite, the library embedded in Prisme (`rusqlite`).
//!
//! A source of SQLite is a main database and the databases attached to it,
//! each at a location (`Settings::Files`): a file, a remote file copied into
//! the cache, or a database in memory. A session is one connection, held by
//! a thread of its own (`blocking`), as the library blocks: it opens the
//! main database without ever creating a file, attaches the others (a
//! database that cannot be opened is left out, and its state tells why),
//! then runs the statements of the target. A read-only session opens its
//! connection read-only, which its attachments inherit; a remote copy is
//! attached read-only in any case.
//!
//! The databases in memory live in the `memdb` file system of SQLite, named
//! by the key of the session: the connections of one session (its parallel
//! queries) share them, and they end with the last of these connections.
//!
//! Each module holds one part, under the names every connector uses: what
//! the engine is and how it opens (`driver`), the session on a connection
//! (`session`), the statements and their rows (`statement`), the values and
//! the columns (`values`), what a statement wrote (`outcome`), the catalog
//! (`catalog`), the errors of the library (`failure`), and the databases of
//! a connection (`databases`); `statistics` refreshes the statistics of the
//! files, its own. The behaviours of the library it relies on are
//! measured by `bench/sqlite` (`docs/reference/SQL-COMPARISON.md`, section 6).

mod catalog;
mod csv_table;
mod databases;
mod driver;
mod extensions;
mod failure;
mod folder_files;
mod outcome;
mod session;
mod statement;
mod statistics;
mod values;

pub(crate) use driver::DRIVER;
pub use driver::capabilities;

/// Name of the schema of the main database, in SQLite.
pub const MAIN_SCHEMA: &str = "main";
