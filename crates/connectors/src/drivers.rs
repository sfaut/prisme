//! Registry of the drivers: the driver of each engine. The only place that
//! names every engine; the server asks it for the driver of a connection,
//! then only uses the contracts of `api`.

use crate::api::{Driver, Engine};
use crate::{clickhouse, duckdb, mysql, postgresql, sqlite};

/// Driver of the engine `engine`.
pub fn of(engine: Engine) -> &'static dyn Driver {
    match engine {
        Engine::Mysql => &mysql::DRIVER,
        Engine::Postgresql => &postgresql::DRIVER,
        Engine::Clickhouse => &clickhouse::DRIVER,
        Engine::Sqlite => &sqlite::DRIVER,
        Engine::Duckdb => &duckdb::DRIVER,
    }
}
