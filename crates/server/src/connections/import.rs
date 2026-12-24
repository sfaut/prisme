//! Import of a remote database of a connection into a local file
//! (`docs/roadmaps/DUCKDB.md`, decision 35).

use prisme_connectors::location::{Location, LocationError, Remote, Scheme};
use rusqlite::{Connection, params};
use serde::Deserialize;
use ts_rs::TS;

use super::model::ConnectionsError;
use super::storage::files_of;
use super::targets::{SourceFolders, remote_of};
use crate::error_detail::ErrorDetail;

/// Import of a remote database of a connection into a local file, as
/// asked (`docs/roadmaps/DUCKDB.md`, decision 35).
#[derive(Deserialize, TS)]
#[ts(export)]
pub(crate) struct ImportRequest {
    /// Alias of the database, remote.
    pub alias: String,
    /// Absolute path of the file to create, which must not exist yet.
    pub path: String,
}

/// An import checked: the remote database, the file it is copied into, and
/// how its user reads the web.
pub(crate) struct Import {
    /// Location of the remote database.
    pub from: Location,
    /// Location of the file to create.
    pub to: Location,
    /// Cache and limits of the downloads of the user.
    pub remote: Remote,
}

/// Checks the import `request` of a database of connection `id` of user
/// `user_id`: a remote database, into a file. Returns `None` if the
/// connection does not exist, belongs to another user, or has no database
/// of that alias.
pub(crate) fn import_of(
    db: &Connection,
    user_id: i64,
    id: i64,
    request: &ImportRequest,
    folders: &SourceFolders,
) -> Result<Option<Import>, ConnectionsError> {
    let Some(database) = files_of(db, user_id, Some(id))?
        .remove(&id)
        .unwrap_or_default()
        .into_iter()
        .find(|database| database.alias == request.alias)
    else {
        return Ok(None);
    };
    let alias = database.alias;
    if !matches!(database.location.scheme, Scheme::Http | Scheme::Https) {
        return Err(ConnectionsError::Invalid(ErrorDetail::NotRemote { alias }));
    }
    let refused = |error| {
        ConnectionsError::Invalid(ErrorDetail::Location {
            alias: alias.clone(),
            error,
        })
    };
    let to = Location::parse(request.path.trim()).map_err(refused)?;
    if to.scheme != Scheme::File {
        return Err(refused(LocationError::NotCreatable { scheme: to.scheme }));
    }
    Ok(Some(Import {
        from: database.location,
        to,
        remote: remote_of(db, user_id, folders)?,
    }))
}

/// Points the database `alias` of connection `id` of user `user_id` to the
/// file `to`, where it was imported. Returns `false` if there is no such
/// database.
pub(crate) fn imported(
    db: &Connection,
    user_id: i64,
    id: i64,
    alias: &str,
    to: &Location,
) -> Result<bool, ConnectionsError> {
    let changed = db.execute(
        "UPDATE connection_files SET scheme = ?1, location = ?2
         WHERE connection_id = ?3 AND alias = ?4
           AND connection_id IN (SELECT id FROM connections WHERE user_id = ?5)",
        params![to.scheme.key(), to.address, id, alias, user_id],
    )?;
    Ok(changed == 1)
}
