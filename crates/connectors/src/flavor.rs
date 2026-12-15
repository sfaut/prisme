//! Flavors of the sources: the product a connector detects when it connects
//! (MySQL or MariaDB through the same driver), and what Prisme knows of
//! each one: its engine, its dialect, its oldest version supported.

use prisme_dialects::Dialect;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::Engine;

/// Flavor of the server, detected on connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Flavor {
    /// MySQL server (Oracle).
    MySql,
    /// MariaDB server.
    MariaDb,
    /// PostgreSQL server, or a hosted PostgreSQL (RDS, Aurora, Neon,
    /// Supabase, Azure, Cloud SQL).
    Postgresql,
    /// SQLite, the library embedded in Prisme.
    Sqlite,
    /// DuckDB, the library embedded in Prisme.
    Duckdb,
}

impl Flavor {
    /// Every flavor, as the reference table `flavors` of the internal
    /// database lists them.
    pub const ALL: [Self; 5] = [
        Self::MySql,
        Self::MariaDb,
        Self::Postgresql,
        Self::Sqlite,
        Self::Duckdb,
    ];

    /// Key of the flavor, as serialized and as the internal database stores
    /// it.
    pub fn key(self) -> &'static str {
        match self {
            Self::MySql => "mysql",
            Self::MariaDb => "mariadb",
            Self::Postgresql => "postgresql",
            Self::Sqlite => "sqlite",
            Self::Duckdb => "duckdb",
        }
    }

    /// Flavor of the key `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|flavor| flavor.key() == key)
    }

    /// Engine that detects the flavor.
    pub fn engine(self) -> Engine {
        match self {
            Self::MySql | Self::MariaDb => Engine::Mysql,
            Self::Postgresql => Engine::Postgresql,
            Self::Sqlite => Engine::Sqlite,
            Self::Duckdb => Engine::Duckdb,
        }
    }

    /// SQL dialect of the texts of its sources.
    pub fn dialect(self) -> Dialect {
        match self {
            Self::MySql => Dialect::MySql,
            Self::MariaDb => Dialect::MariaDb,
            Self::Postgresql => Dialect::Postgresql,
            Self::Sqlite => Dialect::Sqlite,
            Self::Duckdb => Dialect::Duckdb,
        }
    }

    /// Oldest version of the flavor that Prisme supports: the first general
    /// availability release of MySQL 8.0, of MariaDB 10.6 and of PostgreSQL
    /// 12 (`docs/ROADMAP-POSTGRESQL.md`, decision 1). An older server still
    /// works, with a warning (`docs/V1.md`, section 2.10).
    pub fn oldest_supported(self) -> &'static str {
        match self {
            Self::MySql => "8.0.11",
            Self::MariaDb => "10.6.3",
            Self::Postgresql => "12.0",
            // The library is the one Prisme ships: never older.
            Self::Sqlite => rusqlite::version(),
            Self::Duckdb => crate::duckdb::version(),
        }
    }
}
