//! Integration tests of the connectors, in a single binary: each test binary
//! links the whole crate, DuckDB included, and one link is cheaper than
//! three (`docs/PERFORMANCES.md`, section 19).
//!
//! - `contract`: the contract suite, the same tests run on every engine.
//! - `cte`: the CTE export of the interface read back by each engine.
//! - `mysql`: the MySQL / MariaDB connector on the development servers.
//!
//! The tests on the development servers are ignored by default: `cargo test
//! -p prisme-connectors --test integration -- --include-ignored` after
//! `docker compose up --detach --wait`, or a module alone, `cte::` for
//! example.

mod contract;
mod cte;
mod mysql;
