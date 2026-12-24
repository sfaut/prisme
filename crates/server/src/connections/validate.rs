//! Checks of the settings typed, with the limits of the tables of the
//! connections: lengths, databases of the files and their aliases, and
//! the on-connect queries, which may only change a session setting.

use std::path::{Path, PathBuf};

use prisme_connectors::api::{
    Engine, FileDatabase, FilesAccess, FilesRules, FilesSettings, ServerRules, Settings, Target,
};
use prisme_connectors::location::{Location, LocationError, Remote, RemoteLimits, Scheme};
use prisme_connectors::{drivers, tls};
use prisme_dialects::Dialect;
use prisme_dialects::classify::{SettingRefusal, session_setting_refusal};

use super::model::{
    ConnectionsError, NewConnection, NewFilesSettings, NewServerSettings, NewSettings,
};
use crate::error_detail::{ErrorDetail, Field};

/// Maximum length of a connection's name, in characters.
pub(super) const NAME_MAX_LENGTH: usize = 100;

/// Maximum length of a host name (DNS limit), in characters.
const HOST_MAX_LENGTH: usize = 253;

/// Maximum length of a connection account, in characters: an e-mail address
/// (254) fits. MariaDB takes 80 of them, MySQL 32, ClickHouse any number: the
/// server refuses by itself a longer name than its own.
const USERNAME_MAX_LENGTH: usize = 255;

/// Maximum length of a database name, in characters: that of the name of a
/// file, which ClickHouse makes of it. MySQL and MariaDB take 64 of them and
/// refuse more by themselves; a server that cuts the name has its own limit
/// (`ServerRules::name_max_bytes`).
const DATABASE_NAME_MAX_LENGTH: usize = 255;

/// Maximum length of the certificates of authority of a server, in
/// characters, as `connection_servers.tls_authority` allows (a bundle of a
/// few dozen certificates).
const TLS_AUTHORITY_MAX_LENGTH: usize = 65_536;

/// Maximum length of the name of a schema of a source held in files, in
/// characters (`connection_files`).
const ALIAS_MAX_LENGTH: usize = 64;

/// Maximum length of the path of an allowed folder, in characters
/// (`connection_allowed_folders`).
const FOLDER_MAX_LENGTH: usize = 2048;

/// Maximum length of the on-connect queries, in characters.
const INIT_SQL_MAX_LENGTH: usize = 4000;

/// Maximum length of the version of a source kept, in characters.
pub(super) const VERSION_MAX_LENGTH: usize = 100;

/// Maximum keep-alive delay of a detached session, in minutes (24 hours).
const SESSION_TIMEOUT_MAX_MINUTES: u32 = 1440;

/// Keep-alive delay of a detached session, in minutes, when the input gives none.
pub(super) const SESSION_TIMEOUT_DEFAULT_MINUTES: u32 = 5;

impl NewConnection {
    /// Checks the input, with the same limits as the tables of the
    /// connections.
    pub(crate) fn validate(&self) -> Result<(), ConnectionsError> {
        check_length(Field::Name, &self.name, 1, NAME_MAX_LENGTH)?;
        if self.engine.family() != self.settings.family() {
            return Err(ConnectionsError::Invalid(ErrorDetail::SettingsFamily {
                engine: self.engine.key().to_string(),
            }));
        }
        match &self.settings {
            NewSettings::Server(server) => {
                server.validate(self.engine, &server_rules(self.engine)?)?
            }
            NewSettings::Files(files) => {
                files.databases(self.engine)?;
                files.folders()?;
            }
        }
        check_length(Field::InitSql, &self.init_sql, 0, INIT_SQL_MAX_LENGTH)?;
        if self.session_timeout_minutes > SESSION_TIMEOUT_MAX_MINUTES {
            return Err(ConnectionsError::Invalid(ErrorDetail::FieldRange {
                field: Field::SessionTimeoutMinutes,
                min: 0,
                max: SESSION_TIMEOUT_MAX_MINUTES,
            }));
        }
        let dialect = self.engine.dialect();
        for statement in init_statements(&self.init_sql, dialect) {
            if let Some(refusal) = session_setting_refusal(&statement, dialect) {
                return Err(ConnectionsError::Invalid(refused_setting(
                    statement, refusal,
                )));
            }
        }
        Ok(())
    }
}

impl NewServerSettings {
    /// Checks the settings, with the same limits as `connection_servers`,
    /// and the names and the TLS mode with those of the server of `engine`
    /// (`rules`).
    pub(super) fn validate(
        &self,
        engine: Engine,
        rules: &ServerRules,
    ) -> Result<(), ConnectionsError> {
        check_length(Field::Host, &self.host, 1, HOST_MAX_LENGTH)?;
        check_length(Field::Username, &self.username, 1, USERNAME_MAX_LENGTH)?;
        check_length(
            Field::DatabaseName,
            &self.database_name,
            0,
            DATABASE_NAME_MAX_LENGTH,
        )?;
        if let Some(max) = rules.name_max_bytes {
            check_bytes(Field::Username, &self.username, max)?;
            check_bytes(Field::DatabaseName, &self.database_name, max)?;
        }
        if self.port == 0 {
            return Err(ConnectionsError::Invalid(ErrorDetail::FieldRange {
                field: Field::Port,
                min: 1,
                max: u16::MAX.into(),
            }));
        }
        if !rules.tls_modes.contains(&self.tls_mode) {
            return Err(ConnectionsError::Invalid(ErrorDetail::TlsModeNotOffered {
                mode: self.tls_mode,
                engine: engine.key().to_string(),
            }));
        }
        check_length(
            Field::TlsAuthority,
            &self.tls_authority,
            0,
            TLS_AUTHORITY_MAX_LENGTH,
        )?;
        if !self.tls_authority.is_empty() {
            tls::authority_certificates(&self.tls_authority).map_err(|error| {
                ConnectionsError::Invalid(ErrorDetail::InvalidTlsAuthority {
                    reason: error.to_string(),
                })
            })?;
        }
        Ok(())
    }
}

/// Rules of the settings of the server of the engine `engine`.
///
/// # Errors
///
/// Fails if the engine is of another family.
fn server_rules(engine: Engine) -> Result<ServerRules, ConnectionsError> {
    drivers::of(engine).capabilities().server.ok_or_else(|| {
        ConnectionsError::Invalid(ErrorDetail::SettingsFamily {
            engine: engine.key().to_string(),
        })
    })
}

/// Rules of the databases of the engine `engine`, held in files.
///
/// # Errors
///
/// Fails if the engine is of another family.
pub(super) fn files_rules(engine: Engine) -> Result<FilesRules, ConnectionsError> {
    drivers::of(engine).capabilities().files.ok_or_else(|| {
        ConnectionsError::Invalid(ErrorDetail::SettingsFamily {
            engine: engine.key().to_string(),
        })
    })
}

/// Name the engine `engine` gives its main database at `location`: the first
/// level of the namespace its driver opens a session on (`main` for
/// SQLite, the name of the file for DuckDB; `docs/roadmaps/DUCKDB.md`,
/// decision 39).
fn main_name_of(engine: Engine, location: &Location) -> String {
    let target = Target {
        engine,
        settings: Settings::Files(FilesSettings {
            databases: vec![FileDatabase {
                alias: String::new(),
                location: location.clone(),
            }],
            remote: Remote {
                cache_dir: PathBuf::new(),
                limits: RemoteLimits::default(),
            },
            optimize: false,
            access: FilesAccess::default(),
        }),
        init_statements: Vec::new(),
    };
    drivers::of(engine)
        .namespace(&target)
        .and_then(|namespace| namespace.0.into_iter().next())
        .unwrap_or_default()
}

impl NewFilesSettings {
    /// Allowed folders of the settings, trimmed, checked with the same
    /// limits as `connection_allowed_folders`: absolute paths, each one
    /// once.
    pub(crate) fn folders(&self) -> Result<Vec<String>, ConnectionsError> {
        let mut read: Vec<String> = Vec::with_capacity(self.allowed_folders.len());
        for folder in &self.allowed_folders {
            let folder = folder.trim();
            check_length(Field::AllowedFolder, folder, 1, FOLDER_MAX_LENGTH)?;
            let detail = if !Path::new(folder).is_absolute() {
                Some(ErrorDetail::RelativeFolder {
                    folder: folder.to_string(),
                })
            } else if read.iter().any(|other| other == folder) {
                Some(ErrorDetail::DuplicateFolder {
                    folder: folder.to_string(),
                })
            } else {
                None
            };
            if let Some(detail) = detail {
                return Err(ConnectionsError::Invalid(detail));
            }
            read.push(folder.to_string());
        }
        Ok(read)
    }

    /// Databases of the settings for the engine `engine`, checked by its
    /// rules and with the same limits as `connection_files`, each with its
    /// location read; `create` asked only for a file.
    pub(crate) fn databases(
        &self,
        engine: Engine,
    ) -> Result<Vec<(FileDatabase, bool)>, ConnectionsError> {
        let rules = files_rules(engine)?;
        let invalid = |detail| Err(ConnectionsError::Invalid(detail));
        if let Some(attached_max) = rules.attached_max.map(|max| max as usize)
            && self.databases.len() > attached_max + 1
        {
            return invalid(ErrorDetail::TooManyDatabases {
                max: count(attached_max),
            });
        }
        let mut read: Vec<(FileDatabase, bool)> = Vec::with_capacity(self.databases.len());
        for (position, database) in self.databases.iter().enumerate() {
            let typed = database.alias.trim();
            let location_error = |alias: &str, error| {
                ConnectionsError::Invalid(ErrorDetail::Location {
                    alias: alias.to_string(),
                    error,
                })
            };
            let location = Location::parse(&database.location)
                .map_err(|error| location_error(typed, error))?;
            // The first database is the main one, named by its engine
            // whatever the input says (`docs/roadmaps/DUCKDB.md`, decision 39).
            let main = position == 0;
            let alias = if main {
                main_name_of(engine, &location)
            } else {
                typed.to_string()
            };
            check_length(Field::Alias, &alias, 1, ALIAS_MAX_LENGTH)?;
            if !main && rules.is_reserved(&alias) {
                return invalid(ErrorDetail::ReservedAlias { alias });
            }
            if read
                .iter()
                .any(|(other, _)| rules.same_name(&other.alias, &alias))
            {
                return invalid(ErrorDetail::DuplicateAlias { alias });
            }
            if database.create && location.scheme != Scheme::File {
                return Err(location_error(
                    &alias,
                    LocationError::NotCreatable {
                        scheme: location.scheme,
                    },
                ));
            }
            read.push((FileDatabase { alias, location }, database.create));
        }
        if read.is_empty() {
            return invalid(ErrorDetail::MainDatabaseFirst);
        }
        Ok(read)
    }
}

/// Database to attach to a session from the navigator, as typed: checked
/// as an attached database of `connection_files` by the rules of its engine
/// (name of its alias, `main`, that of the main database of the session, and
/// the reserved ones refused), its location read.
pub(crate) fn attachment(
    rules: &FilesRules,
    main: &str,
    alias: &str,
    location: &str,
) -> Result<FileDatabase, ConnectionsError> {
    let alias = alias.trim();
    check_length(Field::Alias, alias, 1, ALIAS_MAX_LENGTH)?;
    if rules.same_name(alias, main) || rules.is_reserved(alias) {
        return Err(ConnectionsError::Invalid(ErrorDetail::ReservedAlias {
            alias: alias.to_string(),
        }));
    }
    let location = Location::parse(location).map_err(|error| {
        ConnectionsError::Invalid(ErrorDetail::Location {
            alias: alias.to_string(),
            error,
        })
    })?;
    Ok(FileDatabase {
        alias: alias.to_string(),
        location,
    })
}

/// On-connect queries, split as in the editor (`splitter` crate).
pub(super) fn init_statements(init_sql: &str, dialect: Dialect) -> Vec<String> {
    prisme_splitter::split(init_sql, dialect.lexical_rules())
        .into_iter()
        .map(|statement| statement.sql)
        .collect()
}

/// Detail of an on-connect query refused, by the reason of its refusal.
fn refused_setting(statement: String, refusal: SettingRefusal) -> ErrorDetail {
    match refusal {
        SettingRefusal::NotUnderstood => ErrorDetail::InitSqlNotUnderstood { statement },
        SettingRefusal::Global => ErrorDetail::InitSqlGlobalSetting { statement },
        SettingRefusal::NotASetting => ErrorDetail::InitSqlNotSetting { statement },
    }
}

/// Checks that a field has between `min` and `max` characters (not bytes, like SQLite's `length()`).
fn check_length(field: Field, value: &str, min: usize, max: usize) -> Result<(), ConnectionsError> {
    let length = value.chars().count();
    if length < min || length > max {
        return Err(ConnectionsError::Invalid(ErrorDetail::FieldLength {
            field,
            min: count(min),
            max: count(max),
            length: count(length),
        }));
    }
    Ok(())
}

/// Checks that `value` holds `max` bytes at most in UTF-8, as its server
/// reads it (`ServerRules::name_max_bytes`).
fn check_bytes(field: Field, value: &str, max: u16) -> Result<(), ConnectionsError> {
    if value.len() > usize::from(max) {
        return Err(ConnectionsError::Invalid(ErrorDetail::NameBytes {
            field,
            max: max.into(),
            length: count(value.len()),
        }));
    }
    Ok(())
}

/// A number of characters, for an error detail (saturates beyond `u32::MAX`).
pub(crate) fn count(characters: usize) -> u32 {
    u32::try_from(characters).unwrap_or(u32::MAX)
}
