//! Saved connections to the sources.
//!
//! The password is encrypted with the master key before being stored, the
//! rest is in clear (see `docs/roadmaps/V1.md`, section 2.8). Each connection
//! belongs to a user: all the functions filter on their id. Synchronous
//! functions (`rusqlite`), called from blocking tasks.
//!
//! A connection can carry queries to run each time a connection to the
//! database opens (`SET NAMES utf8mb4; SET SESSION sql_mode = ...`): only
//! session settings are allowed there (see
//! `prisme_dialects::classify::session_setting_refusal`).
//!
//! It also sets the delay during which a query session stays open after its
//! page is closed (see `sessions.rs`), and remembers the flavor and the
//! version of the source seen on the last successful connection, with its
//! date.
//!
//! The settings every engine shares are in `connections`, those of each
//! family of settings in its own table (`connection_servers` for the
//! servers), the last successful connection in `connection_probes`
//! (`migrations/internal/0037_connections_by_family.sql`). The API carries the
//! settings tagged by their family (`"family": "server"`); the engine of a
//! saved connection does not change.
//!
//! The databases of a source held in files are in `connection_files`, the
//! main one first, each at a location typed by the user (`Location::parse`),
//! under a name of schema; the options of the whole connection in
//! `connection_file_options` (`optimize`, `allowed_folders_only`, without a
//! row: the defaults), and its allowed folders in
//! `connection_allowed_folders`. Their remote copies go into the cache of their
//! user (`cache/locations/<user>` in the data folder), read within the
//! limits of their preferences (`settings::remote_limits`).

mod import;
mod model;
mod storage;
mod targets;
mod validate;

pub(crate) use import::{ImportRequest, import_of, imported};
pub(crate) use model::{
    ConnectionSummary, ConnectionsError, NewConnection, NewSettings, ProbeRequest,
};
pub(crate) use storage::{append_file, delete, insert, insert_copy, list, update};
pub(crate) use targets::{
    SourceFolders, load_target, name_of, probe_target, remember_server, session_timeout,
};
pub(crate) use validate::{attachment, count};

// The settings typed by part, for the tests of the other modules.
#[cfg(test)]
pub(crate) use model::{NewFileDatabase, NewFilesSettings, NewServerSettings};

#[cfg(test)]
mod tests;
