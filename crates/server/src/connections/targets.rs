//! Settings of a saved connection as the connectors read them
//! (`Target`), and what its probes leave: the flavor and the version
//! of its source, the delay of its sessions.

use std::path::{Path, PathBuf};

use prisme_connectors::api::{
    Family, FilesAccess, FilesSettings, ServerSettings, Settings, SourceInfo, Target, TlsSettings,
};
use prisme_connectors::location::Remote;
use prisme_dialects::classify::WriteKind;
use rusqlite::{Connection, OptionalExtension, params};
use secrecy::ExposeSecret;

use super::model::{ConnectionsError, NewSettings, ProbeRequest};
use super::storage::{engine_at, file_options_of, files_of, tls_mode_at};
use super::validate::{VERSION_MAX_LENGTH, init_statements};
use crate::master_key::MasterKey;
use crate::secrets;
use crate::settings;

/// Folders of the data folder the sources read and write.
#[derive(Debug, Clone)]
pub(crate) struct SourceFolders {
    /// Cache of the copies of the remote databases, one folder per user
    /// (`cache/locations`).
    pub locations: PathBuf,
    /// Extensions of DuckDB, shared by the users (`duckdb/extensions`).
    pub extensions: PathBuf,
    /// Secrets DuckDB keeps, one folder per user (`duckdb/secrets`).
    pub secrets: PathBuf,
}

impl SourceFolders {
    /// Folders of the data folder `data_dir`.
    pub(crate) fn of(data_dir: &Path) -> Self {
        Self {
            locations: data_dir.join("cache").join("locations"),
            extensions: data_dir.join("duckdb").join("extensions"),
            secrets: data_dir.join("duckdb").join("secrets"),
        }
    }
}

/// Where the remote databases of user `user_id` are read: their folder in
/// the cache of the locations of `folders`, the limits of their
/// preferences.
pub(super) fn remote_of(
    db: &Connection,
    user_id: i64,
    folders: &SourceFolders,
) -> rusqlite::Result<Remote> {
    Ok(Remote {
        cache_dir: folders.locations.join(user_id.to_string()),
        limits: settings::remote_limits(db, user_id)?,
    })
}

/// Files and extensions the statements of user `user_id` reach: the
/// extensions and secrets in the folders `folders`, the allowed folders
/// `allowed` only if `allowed_only`, the extensions installed at the
/// opening if the user allows them (`docs/roadmaps/DUCKDB.md`, decisions 1, 3,
/// 43, 44 and 52).
fn access_of(
    db: &Connection,
    user_id: i64,
    folders: &SourceFolders,
    allowed_only: bool,
    allowed: Vec<String>,
) -> rusqlite::Result<FilesAccess> {
    Ok(FilesAccess {
        extensions_dir: Some(folders.extensions.clone()),
        secrets_dir: Some(folders.secrets.join(user_id.to_string())),
        allowed_folders: allowed_only.then(|| allowed.into_iter().map(PathBuf::from).collect()),
        install_extensions: settings::allows(db, user_id, WriteKind::Extensions)?,
    })
}

/// Loads the settings of the source of connection `id`, password decrypted;
/// its remote databases are copied into the cache of `folders`, its
/// extensions and secrets kept in theirs.
///
/// Returns `None` if the connection does not exist or belongs to another user.
pub(crate) fn load_target(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    id: i64,
    folders: &SourceFolders,
) -> Result<Option<Target>, ConnectionsError> {
    let row = db
        .query_row(
            "SELECT engine, init_sql FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| Ok((engine_at(row, 0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((engine, init_sql)) = row else {
        return Ok(None);
    };
    let settings = match engine.family() {
        Family::Server => {
            let (host, port, username, password_secret, database_name, tls) = db.query_row(
                "SELECT host, port, username, password_secret, database_name, tls_mode,
                        tls_authority
                 FROM connection_servers WHERE connection_id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u16>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Vec<u8>>(3)?,
                        row.get::<_, String>(4)?,
                        TlsSettings {
                            mode: tls_mode_at(row, 5)?,
                            authority: row.get(6)?,
                        },
                    ))
                },
            )?;
            Settings::Server(ServerSettings {
                host,
                port,
                username,
                password: secrets::decrypt(key, &password_secret)?,
                database_name,
                tls,
            })
        }
        Family::Files => {
            let options = file_options_of(db, id)?;
            Settings::Files(FilesSettings {
                databases: files_of(db, user_id, Some(id))?
                    .remove(&id)
                    .unwrap_or_default(),
                remote: remote_of(db, user_id, folders)?,
                optimize: options.optimize,
                access: access_of(
                    db,
                    user_id,
                    folders,
                    options.allowed_folders_only,
                    options.allowed_folders,
                )?,
            })
        }
    };
    Ok(Some(Target {
        engine,
        settings,
        init_statements: init_statements(&init_sql, engine.dialect()),
    }))
}

/// Name of connection `id` of user `user_id`, empty if it does not exist or
/// belongs to another user.
pub(crate) fn name_of(db: &Connection, user_id: i64, id: i64) -> Result<String, ConnectionsError> {
    let name = db
        .query_row(
            "SELECT name FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(name.unwrap_or_default())
}

/// Remembers the flavor and the version of the source of connection `id`,
/// seen on a successful connection, and the date of that connection.
pub(crate) fn remember_server(
    db: &Connection,
    user_id: i64,
    id: i64,
    server: &SourceInfo,
) -> Result<(), ConnectionsError> {
    let version: String = server.version.chars().take(VERSION_MAX_LENGTH).collect();
    db.execute(
        "INSERT INTO connection_probes (connection_id, flavor, version)
         SELECT id, ?3, ?4 FROM connections WHERE id = ?1 AND user_id = ?2
         ON CONFLICT (connection_id) DO UPDATE
         SET flavor = excluded.flavor, version = excluded.version,
             connected_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![id, user_id, server.flavor.key(), version],
    )?;
    Ok(())
}

/// Keep-alive delay of the sessions of connection `id`, in minutes.
///
/// Returns `None` if the connection does not exist or belongs to another user.
pub(crate) fn session_timeout(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Option<u32>, ConnectionsError> {
    let minutes = db
        .query_row(
            "SELECT session_timeout_minutes FROM connections WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(minutes)
}

/// Connection settings of a test of typed settings. An empty password takes
/// that of the saved connection `saved_id`, if there is one; the remote
/// databases are copied into the cache of `folders`.
///
/// Returns `None` if `saved_id` designates a missing connection or one
/// belonging to another user.
pub(crate) fn probe_target(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    request: ProbeRequest,
    folders: &SourceFolders,
) -> Result<Option<Target>, ConnectionsError> {
    let ProbeRequest {
        connection,
        saved_id,
    } = request;
    let dialect = connection.engine.dialect();
    let settings = match connection.settings {
        NewSettings::Server(server) => {
            let password = match saved_id {
                Some(id) if server.password.expose_secret().is_empty() => {
                    match load_target(db, key, user_id, id, folders)? {
                        Some(Target {
                            settings: Settings::Server(saved),
                            ..
                        }) => saved.password,
                        // A saved connection of another family has no password.
                        Some(_) | None => return Ok(None),
                    }
                }
                _ => server.password,
            };
            Settings::Server(ServerSettings {
                host: server.host,
                port: server.port,
                username: server.username,
                password,
                database_name: server.database_name,
                tls: TlsSettings {
                    mode: server.tls_mode,
                    authority: server.tls_authority,
                },
            })
        }
        NewSettings::Files(files) => Settings::Files(FilesSettings {
            databases: files
                .databases(connection.engine)?
                .into_iter()
                .map(|(database, _)| database)
                .collect(),
            remote: remote_of(db, user_id, folders)?,
            optimize: files.optimize,
            access: access_of(
                db,
                user_id,
                folders,
                files.allowed_folders_only,
                files.folders()?,
            )?,
        }),
    };
    Ok(Some(Target {
        engine: connection.engine,
        settings,
        init_statements: init_statements(&connection.init_sql, dialect),
    }))
}
