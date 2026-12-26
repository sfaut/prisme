//! Rows of the connections in the internal database: insert, copy,
//! update, list and delete, each filtered on the user.

use std::collections::BTreeMap;

use prisme_connectors::api::{Engine, Family, FileDatabase, FilesRules, TlsMode};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::location::{Location, Scheme};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, ffi, params};
use secrecy::ExposeSecret;

use super::model::{
    ConnectionProbe, ConnectionSummary, ConnectionsError, NewConnection, NewFilesSettings,
    NewSettings, SavedFilesSettings, SavedServerSettings, SavedSettings,
};
use super::validate::count;
use crate::error_detail::ErrorDetail;
use crate::master_key::MasterKey;
use crate::secrets;

/// Saves a connection for user `user_id` and returns its id.
pub(crate) fn insert(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    new: &NewConnection,
) -> Result<i64, ConnectionsError> {
    new.validate()?;
    let password_secret = match &new.settings {
        NewSettings::Server(server) => secrets::encrypt(key, &server.password)?,
        NewSettings::Files(_) => Vec::new(),
    };
    insert_rows(db, user_id, new, &password_secret)
}

/// Saves a copy of connection `source_id` of user `user_id`, with the
/// settings of `new`, and returns its id. An empty password takes that of the
/// source: the interface does not know it, so it cannot send it. The secret
/// is copied as stored, without being decrypted.
///
/// Returns `None` if the source does not exist, belongs to another user, or
/// is of another engine.
pub(crate) fn insert_copy(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    source_id: i64,
    new: &NewConnection,
) -> Result<Option<i64>, ConnectionsError> {
    new.validate()?;
    let NewSettings::Server(server) = &new.settings else {
        // Nothing secret to take from the source: the copy is a new connection.
        let exists = db
            .query_row(
                "SELECT 1 FROM connections WHERE id = ?1 AND user_id = ?2 AND engine = ?3",
                params![source_id, user_id, new.engine.key()],
                |_| Ok(()),
            )
            .optional()?;
        return match exists {
            Some(()) => insert_rows(db, user_id, new, &[]).map(Some),
            None => Ok(None),
        };
    };
    let saved_secret: Option<Vec<u8>> = db
        .query_row(
            "SELECT s.password_secret
             FROM connections c JOIN connection_servers s ON s.connection_id = c.id
             WHERE c.id = ?1 AND c.user_id = ?2 AND c.engine = ?3",
            params![source_id, user_id, new.engine.key()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(saved_secret) = saved_secret else {
        return Ok(None);
    };
    let password_secret = if server.password.expose_secret().is_empty() {
        saved_secret
    } else {
        secrets::encrypt(key, &server.password)?
    };
    insert_rows(db, user_id, new, &password_secret).map(Some)
}

/// Inserts the rows of a validated connection, the password of a server
/// already encrypted (empty for another family), and returns its id.
fn insert_rows(
    db: &Connection,
    user_id: i64,
    new: &NewConnection,
    password_secret: &[u8],
) -> Result<i64, ConnectionsError> {
    let transaction = db.unchecked_transaction()?;
    let result = transaction.execute(
        "INSERT INTO connections (user_id, name, engine, init_sql, session_timeout_minutes, show_system_schemas)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            user_id,
            new.name,
            new.engine.key(),
            new.init_sql,
            new.session_timeout_minutes,
            new.show_system_schemas,
        ],
    );
    result.map_err(|error| name_error(error, &new.name))?;
    let id = transaction.last_insert_rowid();
    match &new.settings {
        NewSettings::Server(server) => {
            transaction.execute(
                "INSERT INTO connection_servers (connection_id, host, port, username, password_secret,
                                                 database_name, tls_mode, tls_authority)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    server.host,
                    server.port,
                    server.username,
                    password_secret,
                    server.database_name,
                    server.tls_mode.key(),
                    server.tls_authority,
                ],
            )?;
        }
        NewSettings::Files(files) => insert_files(&transaction, id, new.engine, files)?,
    }
    transaction.commit()?;
    Ok(id)
}

/// Inserts the rows of the databases of `files`, validated, for connection
/// `id`.
fn insert_files(
    db: &Connection,
    id: i64,
    engine: Engine,
    files: &NewFilesSettings,
) -> Result<(), ConnectionsError> {
    for (position, (database, _)) in files.databases(engine)?.into_iter().enumerate() {
        db.execute(
            "INSERT INTO connection_files (connection_id, position, alias, scheme, location)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                u32::try_from(position).unwrap_or(u32::MAX),
                database.alias,
                database.location.scheme.key(),
                database.location.address,
            ],
        )?;
    }
    db.execute(
        "INSERT INTO connection_file_options (connection_id, optimize, allowed_folders_only)
         VALUES (?1, ?2, ?3)
         ON CONFLICT (connection_id) DO UPDATE
         SET optimize = excluded.optimize, allowed_folders_only = excluded.allowed_folders_only",
        params![id, files.optimize, files.allowed_folders_only],
    )?;
    db.execute(
        "DELETE FROM connection_allowed_folders WHERE connection_id = ?1",
        params![id],
    )?;
    for (position, folder) in files.folders()?.into_iter().enumerate() {
        db.execute(
            "INSERT INTO connection_allowed_folders (connection_id, position, path)
             VALUES (?1, ?2, ?3)",
            params![id, u32::try_from(position).unwrap_or(u32::MAX), folder],
        )?;
    }
    Ok(())
}

/// Options of a connection held in files, as saved.
pub(super) struct FileOptions {
    /// Does a session refresh the statistics of its files when it opens?
    pub(super) optimize: bool,
    /// Do the statements reach only the allowed folders?
    pub(super) allowed_folders_only: bool,
    /// Allowed folders, in their order.
    pub(super) allowed_folders: Vec<String>,
}

/// Options of connection `id`, held in files; the defaults when it has
/// none saved: no refresh of the statistics, the allowed folders only.
pub(super) fn file_options_of(db: &Connection, id: i64) -> rusqlite::Result<FileOptions> {
    let (optimize, allowed_folders_only) = db
        .query_row(
            "SELECT optimize, allowed_folders_only FROM connection_file_options
             WHERE connection_id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .unwrap_or((false, true));
    let mut statement = db.prepare(
        "SELECT path FROM connection_allowed_folders WHERE connection_id = ?1 ORDER BY position",
    )?;
    let allowed_folders = statement
        .query_map(params![id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(FileOptions {
        optimize,
        allowed_folders_only,
        allowed_folders,
    })
}

/// Adds `database` after the databases of connection `id` of user
/// `user_id`, a source held in files, as attached from the navigator: with
/// the rules of its engine (attached databases at most, schema unique).
/// Returns `false` if the connection does not exist, belongs to another
/// user, or holds no files.
pub(crate) fn append_file(
    db: &Connection,
    user_id: i64,
    id: i64,
    rules: &FilesRules,
    database: &FileDatabase,
) -> Result<bool, ConnectionsError> {
    let Some(saved) = files_of(db, user_id, Some(id))?.remove(&id) else {
        return Ok(false);
    };
    if let Some(attached_max) = rules.attached_max.map(|max| max as usize)
        && saved.len() > attached_max
    {
        return Err(ConnectionsError::Invalid(ErrorDetail::TooManyDatabases {
            max: count(attached_max),
        }));
    }
    if saved
        .iter()
        .any(|other| rules.same_name(&other.alias, &database.alias))
    {
        return Err(ConnectionsError::Invalid(ErrorDetail::DuplicateAlias {
            alias: database.alias.clone(),
        }));
    }
    db.execute(
        "INSERT INTO connection_files (connection_id, position, alias, scheme, location)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            u32::try_from(saved.len()).unwrap_or(u32::MAX),
            database.alias,
            database.location.scheme.key(),
            database.location.address,
        ],
    )?;
    Ok(true)
}

/// Changes connection `id` of user `user_id`. An empty password keeps the
/// saved password: the interface does not know it, so it cannot send it back.
///
/// Returns `false` if the connection does not exist, belongs to another user,
/// or is of another engine.
pub(crate) fn update(
    db: &Connection,
    key: &MasterKey,
    user_id: i64,
    id: i64,
    changed: &NewConnection,
) -> Result<bool, ConnectionsError> {
    changed.validate()?;
    let transaction = db.unchecked_transaction()?;
    let result = transaction.execute(
        "UPDATE connections
         SET name = ?4, init_sql = ?5, session_timeout_minutes = ?6, show_system_schemas = ?7
         WHERE id = ?1 AND user_id = ?2 AND engine = ?3",
        params![
            id,
            user_id,
            changed.engine.key(),
            changed.name,
            changed.init_sql,
            changed.session_timeout_minutes,
            changed.show_system_schemas,
        ],
    );
    let updated = result.map_err(|error| name_error(error, &changed.name))?;
    if updated != 1 {
        return Ok(false);
    }
    match &changed.settings {
        NewSettings::Server(server) => {
            let password_secret = if server.password.expose_secret().is_empty() {
                None
            } else {
                Some(secrets::encrypt(key, &server.password)?)
            };
            transaction.execute(
                "UPDATE connection_servers
                 SET host = ?2, port = ?3, username = ?4,
                     password_secret = COALESCE(?5, password_secret), database_name = ?6,
                     tls_mode = ?7, tls_authority = ?8
                 WHERE connection_id = ?1",
                params![
                    id,
                    server.host,
                    server.port,
                    server.username,
                    password_secret,
                    server.database_name,
                    server.tls_mode.key(),
                    server.tls_authority,
                ],
            )?;
        }
        NewSettings::Files(files) => {
            transaction.execute(
                "DELETE FROM connection_files WHERE connection_id = ?1",
                params![id],
            )?;
            insert_files(&transaction, id, changed.engine, files)?;
        }
    }
    transaction.commit()?;
    Ok(true)
}

/// Translates a violation of the name's uniqueness into `DuplicateName`, lets the other errors through.
fn name_error(error: rusqlite::Error, name: &str) -> ConnectionsError {
    match error {
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.extended_code == ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            ConnectionsError::DuplicateName(name.to_string())
        }
        error => error.into(),
    }
}

/// Engine of the key read in column `index`.
pub(super) fn engine_at(row: &Row<'_>, index: usize) -> rusqlite::Result<Engine> {
    let key: String = row.get(index)?;
    // The foreign key of the column keeps the engines of the reference
    // table; one this version of Prisme does not know is an error.
    Engine::from_key(&key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unknown engine {key}").into(),
        )
    })
}

/// TLS mode of the key read in column `index`, kept by the `CHECK` of
/// `connection_servers.tls_mode`.
pub(super) fn tls_mode_at(row: &Row<'_>, index: usize) -> rusqlite::Result<TlsMode> {
    let key: String = row.get(index)?;
    TlsMode::from_key(&key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unknown TLS mode {key}").into(),
        )
    })
}

/// Protocol of the key read in column `index`.
fn scheme_at(row: &Row<'_>, index: usize) -> rusqlite::Result<Scheme> {
    let key: String = row.get(index)?;
    Scheme::from_key(&key).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unknown protocol {key}").into(),
        )
    })
}

/// Databases of the sources held in files of user `user_id`, by connection,
/// the main one first; only connection `only` when given.
pub(super) fn files_of(
    db: &Connection,
    user_id: i64,
    only: Option<i64>,
) -> rusqlite::Result<BTreeMap<i64, Vec<FileDatabase>>> {
    let mut statement = db.prepare(
        "SELECT f.connection_id, f.alias, f.scheme, f.location
         FROM connection_files f JOIN connections c ON c.id = f.connection_id
         WHERE c.user_id = ?1 AND (?2 IS NULL OR c.id = ?2)
         ORDER BY f.connection_id, f.position",
    )?;
    let rows = statement.query_map(params![user_id, only], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            FileDatabase {
                alias: row.get(1)?,
                location: Location {
                    scheme: scheme_at(row, 2)?,
                    address: row.get(3)?,
                },
            },
        ))
    })?;
    let mut files: BTreeMap<i64, Vec<FileDatabase>> = BTreeMap::new();
    for row in rows {
        let (id, database) = row?;
        files.entry(id).or_default().push(database);
    }
    Ok(files)
}

/// Lists the connections of user `user_id`, by name, without their password.
pub(crate) fn list(
    db: &Connection,
    user_id: i64,
) -> Result<Vec<ConnectionSummary>, ConnectionsError> {
    let mut files = files_of(db, user_id, None)?;
    let mut statement = db.prepare(
        "SELECT c.id, c.name, c.engine, s.host, s.port, s.username, s.database_name, c.init_sql,
                c.session_timeout_minutes, c.show_system_schemas, p.flavor, p.version,
                p.connected_at, c.created_at, s.tls_mode, s.tls_authority
         FROM connections c
         LEFT JOIN connection_servers s ON s.connection_id = c.id
         LEFT JOIN connection_probes p ON p.connection_id = c.id
         WHERE c.user_id = ?1 ORDER BY c.name",
    )?;
    let rows = statement.query_map(params![user_id], |row| {
        let probe = match row.get::<_, Option<String>>(10)? {
            Some(flavor) => Flavor::from_key(&flavor)
                .map(|flavor| -> rusqlite::Result<ConnectionProbe> {
                    Ok(ConnectionProbe {
                        flavor,
                        version: row.get(11)?,
                        connected_at: row.get(12)?,
                    })
                })
                .transpose()?,
            None => None,
        };
        let id: i64 = row.get(0)?;
        let engine = engine_at(row, 2)?;
        let settings = match engine.family() {
            Family::Server => SavedSettings::Server(SavedServerSettings {
                host: row.get(3)?,
                port: row.get(4)?,
                username: row.get(5)?,
                database_name: row.get(6)?,
                tls_mode: tls_mode_at(row, 14)?,
                tls_authority: row.get(15)?,
            }),
            Family::Files => {
                let options = file_options_of(db, id)?;
                SavedSettings::Files(SavedFilesSettings {
                    databases: files.remove(&id).unwrap_or_default(),
                    optimize: options.optimize,
                    allowed_folders_only: options.allowed_folders_only,
                    allowed_folders: options.allowed_folders,
                })
            }
        };
        Ok(ConnectionSummary {
            id,
            name: row.get(1)?,
            engine,
            capabilities: drivers::of(engine).capabilities(),
            settings,
            init_sql: row.get(7)?,
            session_timeout_minutes: row.get(8)?,
            show_system_schemas: row.get(9)?,
            probe,
            created_at: row.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Deletes connection `id` of user `user_id`, with its settings and its probe.
///
/// Returns `false` if the connection does not exist or belongs to another user.
///
/// # Errors
///
/// `ConnectionsError::InUse` if a document uses it, open or closed: the
/// foreign key of the table refuses the deletion too.
pub(crate) fn delete(db: &Connection, user_id: i64, id: i64) -> Result<bool, ConnectionsError> {
    let documents: Vec<String> = db
        .prepare(
            "SELECT name FROM documents
             WHERE user_id = ?2 AND id IN (
                 SELECT id FROM editors WHERE connection_id = ?1
                 UNION
                 SELECT notebook_id FROM notebook_cells JOIN notebook_sql_cells USING (id)
                 WHERE connection_id = ?1
             )
             ORDER BY closed_at != '', position, id",
        )?
        .query_map(params![id, user_id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    if !documents.is_empty() {
        return Err(ConnectionsError::InUse(documents));
    }
    let deleted = db.execute(
        "DELETE FROM connections WHERE id = ?1 AND user_id = ?2",
        params![id, user_id],
    )?;
    Ok(deleted == 1)
}
