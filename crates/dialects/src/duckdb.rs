//! The dialect of DuckDB: the statements `sqlparser` misses (`statements`),
//! the tokens rewritten into a form it parses (`tokens`), what a statement
//! needs (`classify`), and the roles of the functions and pragmas of the
//! library (`functions`, `pragmas`).

pub(crate) mod classify;
pub mod functions;
pub mod pragmas;
pub mod statements;
pub(crate) mod tokens;
