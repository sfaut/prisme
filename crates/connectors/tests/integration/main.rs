//! Integration tests of the connectors, in a single binary: each test binary
//! links the whole crate, DuckDB included, and one link is cheaper than
//! three (`docs/reference/PERFORMANCES.md`, section 19).
//!
//! - `capabilities`: the matrix of the capabilities of the engines,
//!   written into `docs/reference/CAPABILITIES.md`.
//! - `contract`: the contract suite, the same tests run on every engine.
//! - `cte`: the CTE export of the interface read back by each engine.
//! - `type_families`: the types of each engine and their families, written
//!   into `docs/reference/TYPE-FAMILIES.md`.
//!
//! The tests on the development servers are ignored by default: `cargo test
//! -p prisme-connectors --test integration -- --include-ignored` after
//! `docker compose up --detach --wait`, or a module alone, `cte::` for
//! example.

mod capabilities;
mod contract;
mod cte;
// Reads the types of DuckDB through its driver: built with it only.
#[cfg(feature = "duckdb")]
mod type_families;
