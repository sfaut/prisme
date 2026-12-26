//! Prisme's connectors: access to each target database engine.
//!
//! One module per family of engines, each with its native driver (see
//! `docs/reference/DEPENDENCIES.md`). For now: MySQL and MariaDB (`mysql`),
//! PostgreSQL (`postgresql`), ClickHouse (`clickhouse`), SQLite (`sqlite`) and DuckDB (`duckdb`, its
//! library compiled in with the feature of the same name). What every
//! engine gives takes a neutral form, that each connector fills: the
//! flavor of its source (`flavor`), the columns and cells of a result
//! (`columns`), the outcome of a statement (`outcome`), its failures
//! (`failure`) and the trace of the statements sent (`sql_log`); numbers
//! are written alike for every engine (`number_text`), names and texts
//! quoted alike for the engines that follow the standard (`quoting`). The databases held in
//! files are reached through the providers of their locations (`location`).
//! The engines whose driver blocks run each connection on a thread of its
//! own (`blocking`); the sources held in files share the handling of their
//! databases (`files`), the servers the settings of their connections and
//! the failures of the network (`server`), their TLS (`tls`) and their
//! connection URLs (`connection_url`).

pub mod api;
mod blocking;
pub mod catalog;
mod clickhouse;
pub mod columns;
pub mod connection_url;
pub mod drivers;
mod duckdb;
pub mod failure;
mod files;
pub mod flavor;
pub mod location;
pub mod mysql;
mod number_text;
pub mod outcome;
pub mod postgresql;
mod quoting;
pub mod results;
mod secret_mask;
pub mod server;
pub mod sql_log;
pub mod sqlite;
#[cfg(feature = "test-servers")]
pub mod test_servers;
pub mod tls;
