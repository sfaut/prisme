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
    /// ClickHouse server, or ClickHouse Cloud.
    Clickhouse,
    /// SQLite, the library embedded in Prisme.
    Sqlite,
    /// DuckDB, the library embedded in Prisme.
    Duckdb,
}

impl Flavor {
    /// Every flavor, as the reference table `flavors` of the internal
    /// database lists them.
    pub const ALL: [Self; 6] = [
        Self::MySql,
        Self::MariaDb,
        Self::Postgresql,
        Self::Clickhouse,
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
            Self::Clickhouse => "clickhouse",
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
            Self::Clickhouse => Engine::Clickhouse,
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
            Self::Clickhouse => Dialect::Clickhouse,
            Self::Sqlite => Dialect::Sqlite,
            Self::Duckdb => Dialect::Duckdb,
        }
    }

    /// Oldest version of the flavor that Prisme supports: the first general
    /// availability release of MySQL 8.0, of MariaDB 10.6 and of PostgreSQL
    /// 12 (`docs/roadmaps/POSTGRESQL.md`, decision 1), and ClickHouse 25.3
    /// (`docs/roadmaps/CLICKHOUSE.md`, decision 17). An older server still
    /// works, with a warning (`docs/roadmaps/V1.md`, section 2.10).
    pub fn oldest_supported(self) -> &'static str {
        match self {
            Self::MySql => "8.0.11",
            Self::MariaDb => "10.6.3",
            Self::Postgresql => "12.0",
            Self::Clickhouse => "25.3",
            // The library is the one Prisme ships: never older.
            Self::Sqlite => rusqlite::version(),
            Self::Duckdb => crate::duckdb::version(),
        }
    }

    /// Is `version`, as the server reports it, at least the oldest version
    /// of the flavor that Prisme supports?
    pub fn is_supported(self, version: &str) -> bool {
        version_numbers(version) >= version_numbers(self.oldest_supported())
    }

    /// The oldest version supported, for the warning of a source whose
    /// `version` is older (`SourceInfo::oldest_supported`); `None` for a
    /// supported one.
    pub fn oldest_warning(self, version: &str) -> Option<String> {
        (!self.is_supported(version)).then(|| self.oldest_supported().to_string())
    }
}

/// Numbers of a version, as a server reports it (`10.11.11-MariaDB` gives
/// `[10, 11, 11]`, `19.0 (Debian 19.0-1.pgdg13+1)` gives `[19, 0, 0]`), to
/// compare two versions; missing numbers count as 0.
pub fn version_numbers(version: &str) -> [u32; 3] {
    let mut parts = version
        .split(|character: char| !character.is_ascii_digit())
        .take_while(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0));
    [
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_the_versions_from_the_oldest_supported_one() {
        assert!(Flavor::MySql.is_supported("8.0.11"));
        assert!(Flavor::MySql.is_supported("8.4.11-log"));
        assert!(!Flavor::MySql.is_supported("8.0.4-rc"));
        assert!(!Flavor::MySql.is_supported("5.7.44"));
        assert!(Flavor::MariaDb.is_supported("10.6.3-MariaDB-1:10.6.3+maria~focal"));
        assert!(Flavor::MariaDb.is_supported("11.4.2-MariaDB"));
        assert!(!Flavor::MariaDb.is_supported("10.6.2-MariaDB"));
        assert!(!Flavor::MariaDb.is_supported("10.5.29-MariaDB"));
        assert!(Flavor::Postgresql.is_supported("12.0"));
        assert!(Flavor::Postgresql.is_supported("12.22"));
        assert!(Flavor::Postgresql.is_supported("19.0 (Debian 19.0-1.pgdg13+1)"));
        assert!(!Flavor::Postgresql.is_supported("11.22"));
        assert!(!Flavor::Postgresql.is_supported("9.6.24"));
    }

    #[test]
    fn warns_of_a_version_older_than_the_oldest_supported_one() {
        assert_eq!(Flavor::MySql.oldest_warning("8.0.11"), None);
        assert_eq!(
            Flavor::MariaDb.oldest_warning("10.5.29-MariaDB"),
            Some("10.6.3".to_string())
        );
    }

    #[test]
    fn reads_the_numbers_of_a_version() {
        assert_eq!(version_numbers("10.11.11-MariaDB"), [10, 11, 11]);
        assert_eq!(version_numbers("12.22"), [12, 22, 0]);
        assert_eq!(version_numbers("19beta1"), [19, 0, 0]);
    }
}
