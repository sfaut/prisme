//! Tests of the connections: checks of the settings, rows of the internal
//! database, targets read back.

use std::path::{Path, PathBuf};

use prisme_connectors::api::{DialectOptions, Engine, Settings, SourceInfo, Target, TlsMode};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{LocationError, Scheme};
use prisme_dialects::classify::WriteKind;
use rusqlite::Connection;
use secrecy::{ExposeSecret, SecretString};

use super::model::{NewFileDatabase, NewFilesSettings, NewServerSettings, SavedSettings};
use super::storage::files_of;
use super::validate::{NAME_MAX_LENGTH, VERSION_MAX_LENGTH, files_rules};
use super::*;
use crate::error_detail::{ErrorDetail, Field};
use crate::master_key::MasterKey;
use crate::store;

/// Cache of the remote databases of the tests that read none.
const UNUSED: &str = "unused-locations";

/// Password of the settings of a server.
fn password(target: &Target) -> &str {
    let Settings::Server(server) = &target.settings else {
        panic!("settings of a server expected");
    };
    server.password.expose_secret()
}

fn new_connection(name: &str) -> NewConnection {
    NewConnection {
        name: name.to_string(),
        engine: Engine::Mysql,
        settings: NewSettings::Server(NewServerSettings {
            host: "localhost".to_string(),
            port: 3306,
            username: "root".to_string(),
            password: SecretString::from("secret"),
            database_name: String::new(),
            tls_mode: TlsMode::default(),
            tls_authority: String::new(),
        }),
        init_sql: String::new(),
        session_timeout_minutes: 5,
        show_system_schemas: true,
    }
}

/// Settings of the server of a connection to save.
fn server(connection: &mut NewConnection) -> &mut NewServerSettings {
    let NewSettings::Server(server) = &mut connection.settings else {
        panic!("settings of a server expected");
    };
    server
}

#[test]
fn keeps_session_settings_and_refuses_the_rest() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "test@example.com").unwrap();
    let mut connection = new_connection("with settings");
    connection.init_sql = "SET NAMES utf8mb4;\nSET SESSION sql_mode = 'ANSI_QUOTES';".to_string();
    let id = insert(&db, &key, user_id, &connection).unwrap();
    assert_eq!(list(&db, user_id).unwrap()[0].init_sql, connection.init_sql);
    let target = load_target(
        &db,
        &key,
        user_id,
        id,
        &SourceFolders::of(Path::new(UNUSED)),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        target.init_statements,
        ["SET NAMES utf8mb4", "SET SESSION sql_mode = 'ANSI_QUOTES'"]
    );

    connection.init_sql = "SET NAMES utf8mb4; SET GLOBAL max_connections = 1".to_string();
    assert!(matches!(
        update(&db, &key, user_id, id, &connection),
        Err(ConnectionsError::Invalid(_))
    ));
    connection.init_sql = "DELETE FROM t".to_string();
    assert!(matches!(
        insert(&db, &key, user_id, &connection),
        Err(ConnectionsError::Invalid(_))
    ));
}

#[test]
fn insert_list_and_load() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();

    let id = insert(&db, &key, user_id, &new_connection("prod")).unwrap();

    let summaries = list(&db, user_id).unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].name, "prod");
    assert_eq!(summaries[0].engine, Engine::Mysql);
    let SavedSettings::Server(saved) = &summaries[0].settings else {
        panic!("settings of a server expected");
    };
    assert_eq!((saved.host.as_str(), saved.port), ("localhost", 3306));

    let target = load_target(
        &db,
        &key,
        user_id,
        id,
        &SourceFolders::of(Path::new(UNUSED)),
    )
    .unwrap()
    .unwrap();
    assert_eq!(password(&target), "secret");
}

#[test]
fn password_is_stored_encrypted() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    insert(&db, &key, user_id, &new_connection("prod")).unwrap();

    let stored: Vec<u8> = db
        .query_row(
            "SELECT password_secret FROM connection_servers",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!stored.windows(6).any(|window| window == b"secret"));
}

#[test]
fn duplicate_name_is_rejected() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    insert(&db, &key, user_id, &new_connection("prod")).unwrap();

    assert!(matches!(
        insert(&db, &key, user_id, &new_connection("prod")),
        Err(ConnectionsError::DuplicateName(_))
    ));
}

#[test]
fn users_only_see_their_connections() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let alice = store::ensure_user(&db, "alice@example.com").unwrap();
    let bob = store::ensure_user(&db, "bob@example.com").unwrap();
    let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

    assert!(list(&db, bob).unwrap().is_empty());
    assert!(
        load_target(&db, &key, bob, id, &SourceFolders::of(Path::new(UNUSED)))
            .unwrap()
            .is_none()
    );
    // The same name stays free for another user.
    assert!(insert(&db, &key, bob, &new_connection("prod")).is_ok());
}

#[test]
fn delete_removes_only_the_users_connection() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let alice = store::ensure_user(&db, "alice@example.com").unwrap();
    let bob = store::ensure_user(&db, "bob@example.com").unwrap();
    let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

    assert!(!delete(&db, bob, id).unwrap());
    assert_eq!(list(&db, alice).unwrap().len(), 1);
    assert!(delete(&db, alice, id).unwrap());
    assert!(list(&db, alice).unwrap().is_empty());
    assert!(!delete(&db, alice, id).unwrap());
    // The settings of the server go with the connection.
    let servers: i64 = db
        .query_row("SELECT COUNT(*) FROM connection_servers", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(servers, 0);
}

#[test]
fn update_keeps_the_password_when_left_empty() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let alice = store::ensure_user(&db, "alice@example.com").unwrap();
    let bob = store::ensure_user(&db, "bob@example.com").unwrap();
    let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();

    let mut changed = new_connection("staging");
    server(&mut changed).password = SecretString::from("");
    assert!(update(&db, &key, alice, id, &changed).unwrap());
    assert_eq!(list(&db, alice).unwrap()[0].name, "staging");
    let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
        .unwrap()
        .unwrap();
    assert_eq!(password(&target), "secret");

    server(&mut changed).password = SecretString::from("new");
    assert!(update(&db, &key, alice, id, &changed).unwrap());
    let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
        .unwrap()
        .unwrap();
    assert_eq!(password(&target), "new");

    assert!(!update(&db, &key, bob, id, &changed).unwrap());
}

#[test]
fn copy_takes_the_source_password_when_left_empty() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let alice = store::ensure_user(&db, "alice@example.com").unwrap();
    let bob = store::ensure_user(&db, "bob@example.com").unwrap();
    let source = insert(&db, &key, alice, &new_connection("prod")).unwrap();

    let mut copy = new_connection("prod (copie)");
    server(&mut copy).password = SecretString::from("");
    let id = insert_copy(&db, &key, alice, source, &copy)
        .unwrap()
        .unwrap();
    let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
        .unwrap()
        .unwrap();
    assert_eq!(password(&target), "secret");

    copy.name = "prod (autre)".to_string();
    server(&mut copy).password = SecretString::from("other");
    let id = insert_copy(&db, &key, alice, source, &copy)
        .unwrap()
        .unwrap();
    let target = load_target(&db, &key, alice, id, &SourceFolders::of(Path::new(UNUSED)))
        .unwrap()
        .unwrap();
    assert_eq!(password(&target), "other");

    // The name stays unique, and another user's connection cannot be copied.
    assert!(matches!(
        insert_copy(&db, &key, alice, source, &copy),
        Err(ConnectionsError::DuplicateName(_))
    ));
    copy.name = "bob".to_string();
    assert!(
        insert_copy(&db, &key, bob, source, &copy)
            .unwrap()
            .is_none()
    );
}

#[test]
fn update_rejects_a_name_already_taken() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    insert(&db, &key, user_id, &new_connection("prod")).unwrap();
    let id = insert(&db, &key, user_id, &new_connection("staging")).unwrap();

    assert!(matches!(
        update(&db, &key, user_id, id, &new_connection("prod")),
        Err(ConnectionsError::DuplicateName(_))
    ));
}

#[test]
fn probe_target_takes_the_saved_password_when_left_empty() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let alice = store::ensure_user(&db, "alice@example.com").unwrap();
    let bob = store::ensure_user(&db, "bob@example.com").unwrap();
    let id = insert(&db, &key, alice, &new_connection("prod")).unwrap();
    let request = |password: &str, saved_id| {
        let mut connection = new_connection("");
        server(&mut connection).password = SecretString::from(password);
        ProbeRequest {
            connection,
            saved_id,
        }
    };

    let target = probe_target(
        &db,
        &key,
        alice,
        request("", Some(id)),
        &SourceFolders::of(Path::new(UNUSED)),
    );
    assert_eq!(password(&target.unwrap().unwrap()), "secret");
    let target = probe_target(
        &db,
        &key,
        alice,
        request("other", Some(id)),
        &SourceFolders::of(Path::new(UNUSED)),
    );
    assert_eq!(password(&target.unwrap().unwrap()), "other");
    let target = probe_target(
        &db,
        &key,
        alice,
        request("", None),
        &SourceFolders::of(Path::new(UNUSED)),
    );
    assert_eq!(password(&target.unwrap().unwrap()), "");
    assert!(
        probe_target(
            &db,
            &key,
            bob,
            request("", Some(id)),
            &SourceFolders::of(Path::new(UNUSED))
        )
        .unwrap()
        .is_none()
    );
}

#[test]
fn validation_counts_characters() {
    let mut connection = new_connection(&"é".repeat(NAME_MAX_LENGTH));
    assert!(connection.validate().is_ok());

    connection.name.push('é');
    assert!(matches!(
        connection.validate(),
        Err(ConnectionsError::Invalid(_))
    ));
}

#[test]
fn validation_rejects_empty_fields_and_port_zero() {
    let mut connection = new_connection("");
    assert!(connection.validate().is_err());

    connection = new_connection("prod");
    server(&mut connection).port = 0;
    assert!(connection.validate().is_err());
}

#[test]
fn remembers_the_server() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let id = insert(&db, &key, user_id, &new_connection("prod")).unwrap();
    assert!(list(&db, user_id).unwrap()[0].probe.is_none());
    let server = SourceInfo {
        flavor: Flavor::MariaDb,
        version: "10.11.11-MariaDB".to_string(),
        dialect_options: DialectOptions::default(),
        oldest_supported: None,
        capabilities: drivers::of(Engine::Mysql).capabilities(),
        databases: Vec::new(),
    };
    remember_server(&db, user_id, id, &server).unwrap();
    let summary = &list(&db, user_id).unwrap()[0];
    let probe = summary.probe.as_ref().unwrap();
    assert_eq!(probe.flavor, Flavor::MariaDb);
    assert_eq!(probe.version, "10.11.11-MariaDB");
    assert!(probe.connected_at.ends_with('Z'), "{}", probe.connected_at);

    // A later connection replaces the probe; another user's changes nothing.
    let server = SourceInfo {
        flavor: Flavor::MySql,
        version: "8".repeat(VERSION_MAX_LENGTH + 10),
        ..server
    };
    remember_server(&db, user_id + 1, id, &server).unwrap();
    let probe = |db: &Connection| list(db, user_id).unwrap().remove(0).probe.unwrap();
    assert_eq!(probe(&db).flavor, Flavor::MariaDb);
    remember_server(&db, user_id, id, &server).unwrap();
    assert_eq!(probe(&db).flavor, Flavor::MySql);
    assert_eq!(probe(&db).version, "8".repeat(VERSION_MAX_LENGTH));
}

#[test]
fn keeps_the_session_timeout_within_a_day() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let mut connection = new_connection("prod");
    connection.session_timeout_minutes = 1441;
    assert!(connection.validate().is_err());

    connection.session_timeout_minutes = 30;
    let id = insert(&db, &key, user_id, &connection).unwrap();
    assert_eq!(list(&db, user_id).unwrap()[0].session_timeout_minutes, 30);
    assert!(list(&db, user_id).unwrap()[0].show_system_schemas);
    assert_eq!(session_timeout(&db, user_id, id).unwrap(), Some(30));
    assert_eq!(session_timeout(&db, user_id + 1, id).unwrap(), None);
}

#[test]
fn saves_and_loads_the_tls_of_a_server() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let id = insert(&db, &key, user_id, &new_connection("prod")).unwrap();
    let folders = SourceFolders::of(Path::new(UNUSED));
    let tls_of = |db: &Connection| {
        let target = load_target(db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap();
        let Settings::Server(settings) = target.settings else {
            panic!("settings of a server expected");
        };
        settings.tls
    };
    assert_eq!(tls_of(&db).mode, TlsMode::Prefer);

    let authority = include_str!("../../../../tests/fixtures/tls/authority.pem");
    let mut changed = new_connection("prod");
    server(&mut changed).tls_mode = TlsMode::VerifyFull;
    server(&mut changed).tls_authority = authority.to_string();
    assert!(update(&db, &key, user_id, id, &changed).unwrap());
    let tls = tls_of(&db);
    assert_eq!(
        (tls.mode, tls.authority.as_str()),
        (TlsMode::VerifyFull, authority)
    );
    let SavedSettings::Server(saved) = &list(&db, user_id).unwrap()[0].settings else {
        panic!("settings of a server expected");
    };
    assert_eq!(
        (saved.tls_mode, saved.tls_authority.as_str()),
        (TlsMode::VerifyFull, authority)
    );
}

#[test]
fn refuses_a_certificate_of_authority_it_cannot_read() {
    let mut connection = new_connection("prod");
    server(&mut connection).tls_authority = "not a certificate".to_string();
    assert!(matches!(
        refusal(&connection),
        ErrorDetail::InvalidTlsAuthority { .. }
    ));
    server(&mut connection).tls_authority = "x".repeat(65_537);
    assert!(matches!(
        refusal(&connection),
        ErrorDetail::FieldLength { .. }
    ));
}

#[test]
fn refuses_a_tls_mode_the_engine_does_not_offer() {
    let mut connection = new_connection("prod");
    let mut rules = drivers::of(Engine::Mysql).capabilities().server.unwrap();
    rules.tls_modes = vec![TlsMode::Disable, TlsMode::Require];
    let validated = server(&mut connection).validate(Engine::Mysql, &rules);
    assert!(matches!(
        validated,
        Err(ConnectionsError::Invalid(ErrorDetail::TlsModeNotOffered {
            mode: TlsMode::Prefer,
            ..
        }))
    ));
    server(&mut connection).tls_mode = TlsMode::Require;
    let validated = server(&mut connection).validate(Engine::Mysql, &rules);
    assert!(validated.is_ok());
}

#[test]
fn checks_the_settings_of_a_clickhouse_server() {
    let mut connection = new_connection("analytics");
    connection.engine = Engine::Clickhouse;
    connection.init_sql = "SET max_threads = 2; SET join_use_nulls = 1".to_string();
    // TLS has a port of its own: no mode tries it, then goes in clear.
    server(&mut connection).tls_mode = TlsMode::Prefer;
    assert_eq!(
        refusal(&connection),
        ErrorDetail::TlsModeNotOffered {
            mode: TlsMode::Prefer,
            engine: "clickhouse".to_string(),
        }
    );
    server(&mut connection).tls_mode = TlsMode::VerifyFull;
    // Longer names than those of MySQL and of PostgreSQL.
    server(&mut connection).database_name = "d".repeat(255);
    server(&mut connection).username = "u".repeat(255);
    assert!(connection.validate().is_ok());
    server(&mut connection).database_name = "d".repeat(256);
    assert!(matches!(
        refusal(&connection),
        ErrorDetail::FieldLength {
            field: Field::DatabaseName,
            max: 255,
            ..
        }
    ));
    server(&mut connection).database_name = String::new();
    connection.init_sql = "CREATE TEMPORARY TABLE t (a UInt8)".to_string();
    assert!(matches!(
        refusal(&connection),
        ErrorDetail::InitSqlNotSetting { .. }
    ));
}

#[test]
fn refuses_names_the_server_would_cut() {
    let mut connection = new_connection("warehouse");
    connection.engine = Engine::Postgresql;
    // 63 bytes: as many as PostgreSQL reads.
    server(&mut connection).database_name = "é".repeat(31) + "s";
    assert!(connection.validate().is_ok());
    server(&mut connection).database_name = "é".repeat(32);
    assert_eq!(
        refusal(&connection),
        ErrorDetail::NameBytes {
            field: Field::DatabaseName,
            max: 63,
            length: 64,
        }
    );
    server(&mut connection).database_name = String::new();
    server(&mut connection).username = "u".repeat(64);
    assert!(matches!(
        refusal(&connection),
        ErrorDetail::NameBytes {
            field: Field::Username,
            ..
        }
    ));
    // MySQL reads the 64 characters of a database name.
    connection.engine = Engine::Mysql;
    server(&mut connection).username = "root".to_string();
    server(&mut connection).database_name = "é".repeat(64);
    assert!(connection.validate().is_ok());
}

/// Connection of the databases `databases`, each a schema and a location.
fn files_connection(name: &str, databases: &[(&str, &str)]) -> NewConnection {
    NewConnection {
        name: name.to_string(),
        engine: Engine::Sqlite,
        settings: NewSettings::Files(NewFilesSettings {
            optimize: false,
            allowed_folders_only: true,
            allowed_folders: Vec::new(),
            databases: databases
                .iter()
                .map(|(schema, location)| NewFileDatabase {
                    alias: (*schema).to_string(),
                    location: (*location).to_string(),
                    create: false,
                })
                .collect(),
        }),
        init_sql: String::new(),
        session_timeout_minutes: 5,
        show_system_schemas: true,
    }
}

/// Absolute path of the file `name`, on every system.
fn absolute(name: &str) -> String {
    std::env::temp_dir()
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// Detail of the refusal of `connection`.
fn refusal(connection: &NewConnection) -> ErrorDetail {
    match connection.validate() {
        Err(ConnectionsError::Invalid(detail)) => detail,
        other => panic!("refusal expected: {other:?}"),
    }
}

#[test]
fn installs_the_extensions_under_the_switch_extensions() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let folders = SourceFolders::of(Path::new(UNUSED));
    let id = insert(
        &db,
        &key,
        user_id,
        &files_connection("files", &[("main", ":memory:")]),
    )
    .unwrap();
    let installs = |db: &Connection| {
        let Settings::Files(target) = load_target(db, &key, user_id, id, &folders)
            .unwrap()
            .unwrap()
            .settings
        else {
            panic!("settings of files expected");
        };
        target.access.install_extensions
    };
    assert!(!installs(&db));
    crate::test_support::allow_writes(&db, user_id, &[WriteKind::Extensions]);
    assert!(installs(&db));
}

#[test]
fn saves_the_allowed_folders() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let folders = SourceFolders::of(Path::new(UNUSED));
    let (data, exports) = (absolute("data"), absolute("exports"));
    let mut connection = files_connection("files", &[("main", ":memory:")]);
    let NewSettings::Files(files) = &mut connection.settings else {
        unreachable!()
    };
    files.allowed_folders = vec![format!(" {data} "), exports.clone()];
    let id = insert(&db, &key, user_id, &connection).unwrap();

    let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
        panic!("settings of files expected");
    };
    assert!(saved.allowed_folders_only);
    assert_eq!(saved.allowed_folders, [data.clone(), exports.clone()]);
    let Settings::Files(target) = load_target(&db, &key, user_id, id, &folders)
        .unwrap()
        .unwrap()
        .settings
    else {
        panic!("settings of files expected");
    };
    assert_eq!(
        target.access.allowed_folders,
        Some(vec![PathBuf::from(&data), PathBuf::from(&exports)])
    );
    assert_eq!(
        target.access.extensions_dir,
        Some(folders.extensions.clone())
    );

    // Off, every file is reached: no folder is given to the connector.
    let NewSettings::Files(files) = &mut connection.settings else {
        unreachable!()
    };
    files.allowed_folders_only = false;
    files.allowed_folders = vec![exports.clone()];
    assert!(update(&db, &key, user_id, id, &connection).unwrap());
    let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
        panic!("settings of files expected");
    };
    assert!(!saved.allowed_folders_only);
    assert_eq!(saved.allowed_folders, std::slice::from_ref(&exports));
    let Settings::Files(target) = load_target(&db, &key, user_id, id, &folders)
        .unwrap()
        .unwrap()
        .settings
    else {
        panic!("settings of files expected");
    };
    assert_eq!(target.access.allowed_folders, None);

    // A relative path, a folder given twice: refused.
    let NewSettings::Files(files) = &mut connection.settings else {
        unreachable!()
    };
    files.allowed_folders = vec!["data".to_string()];
    assert!(matches!(
        connection.validate(),
        Err(ConnectionsError::Invalid(
            ErrorDetail::RelativeFolder { .. }
        ))
    ));
    let NewSettings::Files(files) = &mut connection.settings else {
        unreachable!()
    };
    files.allowed_folders = vec![exports.clone(), format!("{exports} ")];
    assert!(matches!(
        connection.validate(),
        Err(ConnectionsError::Invalid(
            ErrorDetail::DuplicateFolder { .. }
        ))
    ));
}

#[test]
fn saves_and_loads_the_databases_held_in_files() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let sales = absolute("sales.db");
    let main = absolute("main.db");
    let mut connection = files_connection(
        "files",
        &[
            ("MAIN", ":memory:"),
            ("sales", &sales),
            ("remote", "https://example.com/v.db"),
        ],
    );
    connection.init_sql = "PRAGMA foreign_keys = ON".to_string();
    let id = insert(&db, &key, user_id, &connection).unwrap();

    let summary = list(&db, user_id).unwrap().remove(0);
    assert_eq!(summary.engine, Engine::Sqlite);
    let SavedSettings::Files(saved) = summary.settings else {
        panic!("settings of files expected");
    };
    let read: Vec<(&str, Scheme, &str)> = saved
        .databases
        .iter()
        .map(|database| {
            (
                database.alias.as_str(),
                database.location.scheme,
                database.location.address.as_str(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("main", Scheme::Memory, ""),
            ("sales", Scheme::File, sales.as_str()),
            ("remote", Scheme::Https, "https://example.com/v.db"),
        ]
    );

    let folders = SourceFolders::of(Path::new("data"));
    let target = load_target(&db, &key, user_id, id, &folders)
        .unwrap()
        .unwrap();
    assert_eq!(target.init_statements, ["PRAGMA foreign_keys = ON"]);
    let Settings::Files(files) = target.settings else {
        panic!("settings of files expected");
    };
    assert_eq!(files.databases, saved.databases);
    assert_eq!(
        files.remote.cache_dir,
        Path::new("data")
            .join("cache")
            .join("locations")
            .join(user_id.to_string())
    );
    assert_eq!(
        files.access.secrets_dir,
        Some(
            Path::new("data")
                .join("duckdb")
                .join("secrets")
                .join(user_id.to_string())
        )
    );
    assert_eq!(files.remote.limits.max_bytes, 1_000_000_000);
    // The statistics are not refreshed by default.
    assert!(!saved.optimize);
    assert!(!files.optimize);

    // A change replaces the databases and the options; a copy takes them.
    let mut changed = files_connection("files", &[("main", &main)]);
    if let NewSettings::Files(files) = &mut changed.settings {
        files.optimize = true;
    }
    assert!(update(&db, &key, user_id, id, &changed).unwrap());
    let Settings::Files(files) = load_target(&db, &key, user_id, id, &folders)
        .unwrap()
        .unwrap()
        .settings
    else {
        panic!("settings of files expected");
    };
    assert!(files.optimize);
    let mut copy = files_connection("files (copie)", &[("main", &main)]);
    copy.settings = changed.settings;
    insert_copy(&db, &key, user_id, id, &copy).unwrap().unwrap();
    for summary in list(&db, user_id).unwrap() {
        let SavedSettings::Files(saved) = summary.settings else {
            panic!("settings of files expected");
        };
        assert_eq!(saved.databases.len(), 1, "{}", summary.name);
        assert!(saved.optimize, "{}", summary.name);
    }
    assert!(
        insert_copy(&db, &key, user_id + 1, id, &copy)
            .unwrap()
            .is_none()
    );
}

#[test]
fn imports_a_remote_database_into_a_file() {
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "a@example.com").unwrap();
    let folders = SourceFolders::of(Path::new(UNUSED));
    let connection = files_connection(
        "files",
        &[("main", ":memory:"), ("web", "https://example.com/v.db")],
    );
    let id = insert(&db, &key, user_id, &connection).unwrap();
    let path = absolute("v.db");
    let request = |alias: &str, path: &str| ImportRequest {
        alias: alias.to_string(),
        path: path.to_string(),
    };

    let import = import_of(&db, user_id, id, &request("web", &path), &folders)
        .unwrap()
        .unwrap();
    assert_eq!(import.from.address, "https://example.com/v.db");
    assert_eq!(import.to.scheme, Scheme::File);
    assert_eq!(import.to.address, path);
    // Only a remote database, of the connection, into a file.
    assert!(matches!(
        import_of(&db, user_id, id, &request("main", &path), &folders),
        Err(ConnectionsError::Invalid(ErrorDetail::NotRemote { .. }))
    ));
    assert!(matches!(
        import_of(&db, user_id, id, &request("web", "v.db"), &folders),
        Err(ConnectionsError::Invalid(ErrorDetail::Location { .. }))
    ));
    assert!(
        import_of(&db, user_id, id, &request("other", &path), &folders)
            .unwrap()
            .is_none()
    );
    let bob = store::ensure_user(&db, "b@example.com").unwrap();
    assert!(
        import_of(&db, bob, id, &request("web", &path), &folders)
            .unwrap()
            .is_none()
    );

    // Imported, the database is the file.
    assert!(!imported(&db, bob, id, "web", &import.to).unwrap());
    assert!(imported(&db, user_id, id, "web", &import.to).unwrap());
    let SavedSettings::Files(saved) = list(&db, user_id).unwrap().remove(0).settings else {
        panic!("settings of files expected");
    };
    assert_eq!(saved.databases[1].location, import.to);
}

#[test]
fn names_the_main_database_as_its_engine_does() {
    let shop = absolute("shop.v2.duckdb");
    let mut connection = files_connection("d", &[("main", &shop), ("other", ":memory:")]);
    connection.engine = Engine::Duckdb;
    let NewSettings::Files(files) = &connection.settings else {
        unreachable!()
    };
    let aliases: Vec<String> = files
        .databases(Engine::Duckdb)
        .unwrap()
        .into_iter()
        .map(|(database, _)| database.alias)
        .collect();
    assert_eq!(aliases, ["shop", "other"]);
    // An attached database cannot take the name of the main one.
    let mut taken = files_connection("d", &[("main", &shop), ("SHOP", ":memory:")]);
    taken.engine = Engine::Duckdb;
    assert_eq!(
        refusal(&taken),
        ErrorDetail::DuplicateAlias {
            alias: "SHOP".to_string()
        }
    );
    // SQLite keeps `main`.
    let NewSettings::Files(files) = &files_connection("s", &[("x", &shop)]).settings else {
        unreachable!()
    };
    assert_eq!(files.databases(Engine::Sqlite).unwrap()[0].0.alias, "main");
}

#[test]
fn refuses_databases_out_of_the_rules() {
    assert_eq!(
        refusal(&files_connection("f", &[])),
        ErrorDetail::MainDatabaseFirst
    );
    // The first database is the main one, whatever its name typed.
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "test@example.com").unwrap();
    let id = insert(
        &db,
        &key,
        user_id,
        &files_connection("f", &[("", ":memory:")]),
    )
    .unwrap();
    let saved = files_of(&db, user_id, Some(id))
        .unwrap()
        .remove(&id)
        .unwrap();
    assert_eq!(saved[0].alias, "main");
    assert_eq!(
        refusal(&files_connection(
            "f",
            &[("main", ":memory:"), ("Temp", ":memory:")]
        )),
        ErrorDetail::ReservedAlias {
            alias: "Temp".to_string()
        }
    );
    assert_eq!(
        refusal(&files_connection(
            "f",
            &[("main", ":memory:"), ("a", ":memory:"), ("A", ":memory:")]
        )),
        ErrorDetail::DuplicateAlias {
            alias: "A".to_string()
        }
    );
    let attached_max = files_rules(Engine::Sqlite).unwrap().attached_max.unwrap();
    let many: Vec<(String, &str)> = (0..=attached_max)
        .map(|index| (format!("s{index}"), ":memory:"))
        .collect();
    let mut databases: Vec<(&str, &str)> = vec![("main", ":memory:")];
    databases.extend(
        many.iter()
            .map(|(schema, location)| (schema.as_str(), *location)),
    );
    assert_eq!(
        refusal(&files_connection("f", &databases)),
        ErrorDetail::TooManyDatabases { max: 10 }
    );
    assert!(matches!(
        refusal(&files_connection("f", &[("main", "relative.db")])),
        ErrorDetail::Location {
            error: LocationError::RelativePath { .. },
            ..
        }
    ));
    let mut remote = files_connection("f", &[("main", "https://example.com/v.db")]);
    if let NewSettings::Files(files) = &mut remote.settings {
        files.databases[0].create = true;
    }
    assert!(matches!(
        refusal(&remote),
        ErrorDetail::Location {
            error: LocationError::NotCreatable { .. },
            ..
        }
    ));
    // A database attached from the navigator follows the same rules, and
    // goes after the others when saved in the connection.
    let db = store::open_in_memory();
    let key = MasterKey::generate();
    let user_id = store::ensure_user(&db, "test@example.com").unwrap();
    let id = insert(
        &db,
        &key,
        user_id,
        &files_connection("f", &[("main", ":memory:")]),
    )
    .unwrap();
    let rules = files_rules(Engine::Sqlite).unwrap();
    let other = attachment(&rules, "main", "other", ":memory:").unwrap();
    assert!(append_file(&db, user_id, id, &rules, &other).unwrap());
    assert!(matches!(
        append_file(
            &db,
            user_id,
            id,
            &rules,
            &attachment(&rules, "main", "OTHER", ":memory:").unwrap()
        ),
        Err(ConnectionsError::Invalid(
            ErrorDetail::DuplicateAlias { .. }
        ))
    ));
    assert!(!append_file(&db, user_id, id + 1, &rules, &other).unwrap());
    let saved = files_of(&db, user_id, Some(id))
        .unwrap()
        .remove(&id)
        .unwrap();
    let schemas: Vec<&str> = saved
        .iter()
        .map(|database| database.alias.as_str())
        .collect();
    assert_eq!(schemas, ["main", "other"]);
    assert_eq!(
        attachment(&rules, "main", " other ", ":memory:")
            .unwrap()
            .alias,
        "other"
    );
    for schema in ["Main", "temp"] {
        assert!(matches!(
            attachment(&rules, "main", schema, ":memory:"),
            Err(ConnectionsError::Invalid(ErrorDetail::ReservedAlias { .. }))
        ));
    }
    assert!(matches!(
        attachment(&rules, "main", "other", "relative.db"),
        Err(ConnectionsError::Invalid(ErrorDetail::Location { .. }))
    ));
    // The settings of SQLite at connection are its pragmas, not those of MySQL.
    let mut connection = files_connection("f", &[("main", ":memory:")]);
    connection.init_sql = "SET NAMES utf8mb4".to_string();
    assert!(connection.validate().is_err());
}
