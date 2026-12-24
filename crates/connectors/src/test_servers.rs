//! The servers of the tests on real servers: the six MySQL and MariaDB
//! development servers of `compose.yaml`, its two PostgreSQL servers and
//! its three ClickHouse servers, started beforehand by `docker compose up --detach --wait`
//! (`docs/guides/DEVELOPER.md`, section "Development servers"). For MySQL and
//! MariaDB and for ClickHouse: the oldest version Prisme supports, the
//! latest LTS and the latest version; for PostgreSQL, which has no LTS, the
//! oldest and the latest.
//!
//! The tests of a run share these servers: each test works in a database of
//! its own, created for it, then dropped.
//!
//! Only built for the tests, through the `test-servers` feature.

use secrecy::SecretString;

use crate::api::{Engine, ServerSettings, Settings, Target, TlsMode, TlsSettings};
use crate::flavor::Flavor;
use crate::mysql::{Connection, connect, execute};
use crate::server::ServerTarget;
use crate::{clickhouse, postgresql};

/// A development server of `compose.yaml`.
#[derive(Debug, Clone, Copy)]
pub struct Server {
    /// Name of its service in `compose.yaml`.
    pub name: &'static str,
    /// Engine of the server.
    pub flavor: Flavor,
    /// Port published on 127.0.0.1.
    pub port: u16,
    /// Does the server offer TLS, with the certificates it made when it
    /// first started? Every server but MariaDB 10.6 (`have_ssl` is
    /// `DISABLED` there); for PostgreSQL, with the certificate of its image.
    pub tls: bool,
}

/// The servers of `compose.yaml`, each engine from its oldest version.
pub const SERVERS: [Server; 6] = [
    Server {
        name: "mysql-oldest",
        flavor: Flavor::MySql,
        port: 3311,
        tls: true,
    },
    Server {
        name: "mysql-lts",
        flavor: Flavor::MySql,
        port: 3312,
        tls: true,
    },
    Server {
        name: "mysql-latest",
        flavor: Flavor::MySql,
        port: 3313,
        tls: true,
    },
    Server {
        name: "mariadb-oldest",
        flavor: Flavor::MariaDb,
        port: 3321,
        tls: false,
    },
    Server {
        name: "mariadb-lts",
        flavor: Flavor::MariaDb,
        port: 3322,
        tls: true,
    },
    Server {
        name: "mariadb-latest",
        flavor: Flavor::MariaDb,
        port: 3323,
        tls: true,
    },
];

/// The PostgreSQL servers of `compose.yaml`, the oldest version first.
pub const POSTGRESQL_SERVERS: [Server; 2] = [
    Server {
        name: "postgresql-oldest",
        flavor: Flavor::Postgresql,
        port: 5431,
        tls: true,
    },
    Server {
        name: "postgresql-latest",
        flavor: Flavor::Postgresql,
        port: 5433,
        tls: true,
    },
];

/// The ClickHouse servers of `compose.yaml`, the oldest version first.
pub const CLICKHOUSE_SERVERS: [Server; 3] = [
    Server {
        name: "clickhouse-oldest",
        flavor: Flavor::Clickhouse,
        port: 8121,
        tls: false,
    },
    Server {
        name: "clickhouse-lts",
        flavor: Flavor::Clickhouse,
        port: 8122,
        tls: false,
    },
    Server {
        name: "clickhouse-latest",
        flavor: Flavor::Clickhouse,
        port: 8124,
        tls: false,
    },
];

/// The servers of one flavor.
pub fn of(flavor: Flavor) -> impl Iterator<Item = Server> {
    SERVERS
        .into_iter()
        .chain(POSTGRESQL_SERVERS)
        .chain(CLICKHOUSE_SERVERS)
        .filter(move |server| server.flavor == flavor)
}

/// Settings of a connection to port 1 of the machine, where no server
/// listens: for the tests that do not reach a server, or that fail to.
pub fn unreachable() -> ServerTarget {
    let mut target = SERVERS[0].target("");
    target.settings.port = 1;
    target
}

impl Server {
    /// Settings of a connection to `database` (empty: none), the
    /// superuser without a password: `root`, `postgres` for PostgreSQL,
    /// `default` for ClickHouse, whose port is in clear.
    pub fn target(&self, database: &str) -> ServerTarget {
        let username = match self.flavor.engine() {
            Engine::Postgresql => "postgres",
            Engine::Clickhouse => "default",
            _ => "root",
        };
        ServerTarget::from(ServerSettings {
            host: "127.0.0.1".to_string(),
            port: self.port,
            username: username.to_string(),
            password: SecretString::from(""),
            database_name: database.to_string(),
            tls: TlsSettings {
                mode: match self.flavor.engine() {
                    Engine::Clickhouse => TlsMode::Disable,
                    _ => TlsMode::default(),
                },
                authority: String::new(),
            },
        })
    }

    /// Settings of a connection to `database` (empty: none) with the TLS
    /// mode `mode`.
    pub fn target_with_tls(&self, database: &str, mode: TlsMode) -> ServerTarget {
        let mut target = self.target(database);
        target.settings.tls.mode = mode;
        target
    }

    /// The source of the server, in the form of the contracts
    /// (`crate::api`), on `database` (empty: none).
    pub fn source(&self, database: &str) -> Target {
        Target {
            engine: self.flavor.engine(),
            settings: Settings::Server(self.target(database).settings),
            init_statements: Vec::new(),
        }
    }

    /// Runs `test` with the settings of a connection to the database
    /// `test_<name>`, created again, empty, for it, then drops the database,
    /// so that the servers only show their demo databases. After a failure,
    /// the database stays for the investigation, until the next run. Writes
    /// the server and the database on the error output, shown with the
    /// failure of a test.
    ///
    /// # Panics
    ///
    /// When the server does not answer, with the command that starts it.
    pub async fn with_database(&self, name: &str, test: impl AsyncFnOnce(ServerTarget)) {
        let database = format!("test_{name}");
        eprintln!("{}: database {database}", self.name);
        if self.flavor == Flavor::Postgresql {
            return self.with_postgresql_database(&database, test).await;
        }
        if self.flavor == Flavor::Clickhouse {
            let admin = self.target("");
            clickhouse::run(&admin, &format!("DROP DATABASE IF EXISTS {database} SYNC")).await;
            clickhouse::run(&admin, &format!("CREATE DATABASE {database}")).await;
            test(self.target(&database)).await;
            return clickhouse::run(&admin, &format!("DROP DATABASE {database} SYNC")).await;
        }
        let mut connection = connect(&self.target("")).await.unwrap_or_else(|error| {
            panic!(
                "{} does not answer on port {}: {error}\n\
                 Start the development servers: docker compose up --detach --wait",
                self.name, self.port
            )
        });
        // A connection of the test left in a transaction would make the
        // DROP DATABASE wait for a year: an error after 10 seconds instead.
        run(&mut connection, "SET SESSION lock_wait_timeout = 10").await;
        run(
            &mut connection,
            &format!("DROP DATABASE IF EXISTS {database}"),
        )
        .await;
        run(&mut connection, &format!("CREATE DATABASE {database}")).await;
        test(self.target(&database)).await;
        run(&mut connection, &format!("DROP DATABASE {database}")).await;
    }

    /// `with_database` on a PostgreSQL server, through its database
    /// `postgres`. A database is dropped once no session is left on it:
    /// those the test left open are ended first (`WITH (FORCE)` comes in
    /// 13).
    async fn with_postgresql_database(&self, database: &str, test: impl AsyncFnOnce(ServerTarget)) {
        let admin = self.target("postgres");
        let drop = async || {
            postgresql::run(
                &admin,
                &format!(
                    "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
                     WHERE datname = '{database}' AND pid <> pg_backend_pid()"
                ),
            )
            .await;
            postgresql::run(&admin, &format!("DROP DATABASE IF EXISTS {database}")).await;
        };
        drop().await;
        postgresql::run(&admin, &format!("CREATE DATABASE {database}")).await;
        test(self.target(database)).await;
        drop().await;
    }
}

/// Runs a statement that prepares or ends a test.
async fn run(connection: &mut Connection, sql: &str) {
    execute(connection, sql).await.unwrap().discard().await;
}
