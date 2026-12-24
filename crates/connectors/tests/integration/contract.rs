//! Contract suite of the connectors: the same tests, written once against
//! the traits of `prisme_connectors::api`, run on every engine. An engine
//! joins the suite with its `Fixture` (a module of the folder `contract/`)
//! and a line of `contract_tests!` below (`docs/guides/DEVELOPER.md`, section
//! "Adding an engine"). Each capability an engine declares (`Capabilities`)
//! is checked against what its sessions do, both ways: what it claims works,
//! what it denies is refused.
//!
//! The MySQL, MariaDB, PostgreSQL and ClickHouse tests need the development servers, so
//! they are ignored by default: `cargo test -p prisme-connectors --test integration
//! contract:: -- --include-ignored` after `docker compose up --detach
//! --wait`. The SQLite tests run on files of a temporary folder, the DuckDB
//! tests too, in a build with the feature `duckdb`.

mod clickhouse;
#[cfg(feature = "duckdb")]
mod duckdb;
mod mysql;
mod postgresql;
mod sqlite;
mod suite;

/// Declares, in the module `$module`, one test per test of the suite, run on
/// each fixture of `$fixtures`, with the attributes `$attr` (`#[ignore =
/// "..."]` for an engine that needs a server).
macro_rules! contract_tests {
    ($module:ident, $fixtures:expr, [$(#[$attr:meta])*]) => {
        mod $module {
            contract_tests!(@tests $fixtures, [$(#[$attr])*],
                probes_the_source,
                streams_rows_and_reports_writes,
                writes_bytes_and_bits_alike,
                fails_a_statement_and_stays_usable,
                follows_the_transaction,
                interrupts_a_statement_and_stays_usable,
                terminates_the_session,
                tells_the_progress_of_a_statement,
                refuses_writes_when_read_only,
                releases_the_source_when_closed,
                opens_on_a_namespace,
                switches_the_namespace,
                lists_the_attached_databases,
                reads_the_catalog,
                runs_parallel_sessions,
                tells_the_notices,
                estimates_the_rows,
                lists_the_object_kinds,
                names_the_namespaces_by_level,
                names_the_main_database_by_its_engine,
                attaches_by_the_rules_of_its_files,
                reads_the_columns_of_a_file,
                lists_the_extensions,
            );
        }
    };
    (@tests $fixtures:expr, $attrs:tt, $($test:ident),* $(,)?) => {
        $(contract_tests!(@test $fixtures, $attrs, $test);)*
    };
    (@test $fixtures:expr, [$(#[$attr:meta])*], $test:ident) => {
        #[tokio::test]
        $(#[$attr])*
        async fn $test() {
            for fixture in $fixtures {
                super::suite::$test(&fixture).await;
            }
        }
    };
}

contract_tests!(
    on_mysql,
    super::mysql::fixtures(),
    [#[ignore = "requires the development servers (docker compose up --detach --wait)"]]
);

contract_tests!(
    on_postgresql,
    super::postgresql::fixtures(),
    [#[ignore = "requires the development servers (docker compose up --detach --wait)"]]
);

contract_tests!(
    on_clickhouse,
    super::clickhouse::fixtures(),
    [#[ignore = "requires the development servers (docker compose up --detach --wait)"]]
);

contract_tests!(on_sqlite, super::sqlite::fixtures(), []);

#[cfg(feature = "duckdb")]
contract_tests!(on_duckdb, super::duckdb::fixtures(), []);
