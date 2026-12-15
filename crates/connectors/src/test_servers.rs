//! The servers of the tests on real servers: the six MySQL and MariaDB
//! development servers of `compose.yaml`, started beforehand by
//! `docker compose up --detach --wait` (`docs/DEVELOPER.md`, section
//! "Development servers"). For each engine: the oldest version Prisme
//! supports, the latest LTS and the latest version.
//!
//! The tests of a run share these servers: each test works in a database of
//! its own, created for it, then dropped.
//!
//! Only built for the tests, through the `test-servers` feature.

use secrecy::SecretString;

use crate::api::{Engine, ServerSettings, Settings, Target, TlsSettings};
use crate::flavor::Flavor;
use crate::mysql::{Connection, connect, execute};
use crate::server::ServerTarget;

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
    /// `DISABLED` there).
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

/// The servers of one engine.
pub fn of(flavor: Flavor) -> impl Iterator<Item = Server> {
    SERVERS
        .into_iter()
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
    /// Settings of a connection to `database` (empty: none), root account
    /// without a password.
    pub fn target(&self, database: &str) -> ServerTarget {
        ServerTarget::from(ServerSettings {
            host: "127.0.0.1".to_string(),
            port: self.port,
            username: "root".to_string(),
            password: SecretString::from(""),
            database_name: database.to_string(),
            tls: TlsSettings::default(),
        })
    }

    /// The source of the server, in the form of the contracts
    /// (`crate::api`), on `database` (empty: none).
    pub fn source(&self, database: &str) -> Target {
        Target {
            engine: Engine::Mysql,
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
}

/// Runs a statement that prepares or ends a test.
async fn run(connection: &mut Connection, sql: &str) {
    execute(connection, sql).await.unwrap().discard().await;
}
