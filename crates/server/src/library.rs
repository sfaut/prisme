//! Library of the documents: those a user saved, sorted in folders and
//! marked with badges, and the drafts not purged yet.
//!
//! Every document is saved on the fly, with everything it holds
//! (`documents.rs`). A new one is a draft: closed, it is purged
//! after the retention of the closed documents. Saving it in the library, with
//! a card (name, description, badges, folder), keeps it: closed, it stays in
//! the library until its user takes it out, which makes it a closed draft
//! again, purged after the same retention. That retention is the only trash.
//!
//! Folders form a tree without depth limit; their root, "Mes documents", is
//! no row (`parent_id` and `folder_id` NULL). Only an empty folder is
//! deleted, so that nothing is lost by mistake. Badges are created as cards
//! name them, and deleted once no document carries them; each one takes a hue
//! of the palette in turn.
//!
//! Routes:
//!
//! | Method and path                          | Role                                                  |
//! |------------------------------------------|-------------------------------------------------------|
//! | `GET /api/library`                       | Folders, badges and documents of the user.              |
//! | `PUT /api/documents/{id}/save`             | Saves the card of a document; a draft becomes saved.   |
//! | `DELETE /api/documents/{id}/save`          | Takes a document out of the library: a draft again.    |
//! | `POST /api/library/folders`              | Creates a folder.                                     |
//! | `PUT /api/library/folders/{id}`          | Renames or moves a folder (204).                      |
//! | `DELETE /api/library/folders/{id}`       | Deletes an empty folder (204).                        |

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::connections::count;
use crate::documents::{
    self, DocumentsError, NOW, check_name, no_content_or_not_found, normalize_name,
};
use crate::editors::default_name;
use crate::error_detail::{ErrorDetail, Field};
use crate::notebooks::notebook_name;

/// Maximum length of the name of a folder, in characters.
const FOLDER_NAME_MAX_LENGTH: usize = 100;

/// Maximum length of the description of a document, in characters.
const DESCRIPTION_MAX_LENGTH: usize = 300;

/// Maximum length of the name of a badge, in characters.
const BADGE_MAX_LENGTH: usize = 50;

/// Errors of the library.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LibraryError {
    /// Invalid input: the message says which field and why.
    #[error("{0}")]
    Invalid(ErrorDetail),

    /// Conflict with what exists: a folder name taken, a folder not empty.
    #[error("{0}")]
    Conflict(ErrorDetail),

    /// Missing document or folder, or one of another user.
    #[error("not found")]
    NotFound,

    /// Error of the documents.
    #[error(transparent)]
    Documents(#[from] DocumentsError),

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// Hue of a badge, from the palette of the theme (`--hue-*` of
/// `web/src/assets/main.css`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BadgeHue {
    /// Blue.
    Blue,
    /// Violet.
    Violet,
    /// Green.
    Green,
    /// Amber.
    Amber,
    /// Red.
    Red,
    /// Teal.
    Teal,
    /// Pink.
    Pink,
    /// Cyan.
    Cyan,
}

/// Hues given in turn to the badges of a user, as they are created.
const HUES: [BadgeHue; 8] = [
    BadgeHue::Blue,
    BadgeHue::Violet,
    BadgeHue::Green,
    BadgeHue::Amber,
    BadgeHue::Red,
    BadgeHue::Teal,
    BadgeHue::Pink,
    BadgeHue::Cyan,
];

impl BadgeHue {
    /// Key of the hue in the column `document_badges.hue`.
    fn key(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Violet => "violet",
            Self::Green => "green",
            Self::Amber => "amber",
            Self::Red => "red",
            Self::Teal => "teal",
            Self::Pink => "pink",
            Self::Cyan => "cyan",
        }
    }

    /// Hue of a key of the column, checked by the table: blue for an
    /// unknown one.
    fn of_key(key: &str) -> Self {
        HUES.into_iter()
            .find(|hue| hue.key() == key)
            .unwrap_or(Self::Blue)
    }
}

/// Folder of the library.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct LibraryFolder {
    /// Id of the folder.
    pub id: i64,
    /// Folder holding it, absent at the root ("Mes documents").
    pub parent_id: Option<i64>,
    /// Name of the folder.
    pub name: String,
}

/// Badge of the library.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(crate) struct LibraryBadge {
    /// Id of the badge.
    pub id: i64,
    /// Name of the badge.
    pub name: String,
    /// Its hue.
    pub hue: BadgeHue,
}

/// Kind of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DocumentKind {
    /// SQL editor.
    Editor,
    /// Notebook.
    Notebook,
}

/// Document in the library: saved, or a draft not purged yet.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct LibraryDocument {
    /// Kind of the document.
    pub kind: DocumentKind,
    /// Id of the document.
    pub id: i64,
    /// Name of the document.
    pub name: String,
    /// Description written in its card, empty for none.
    pub description: String,
    /// Connection of the editor, absent for none.
    pub connection_id: Option<i64>,
    /// Folder of a saved document, absent at the root and for a draft.
    pub folder_id: Option<i64>,
    /// Ids of its badges, in the order of their names.
    pub badges: Vec<i64>,
    /// Saved in the library: `false` for a draft.
    pub saved: bool,
    /// Open in a tab.
    pub open: bool,
    /// Date of the last change of its text or its card, in UTC, ISO 8601.
    pub updated_at: String,
    /// Date of the purge of a closed draft, in UTC, ISO 8601: its closing
    /// plus the retention set by the user. Empty for an open or saved document.
    pub purge_at: String,
}

/// Library of a user.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct Library {
    /// Folders, in the order of their names.
    pub folders: Vec<LibraryFolder>,
    /// Badges carried by its documents, in the order of their names.
    pub badges: Vec<LibraryBadge>,
    /// Saved documents and drafts not purged yet, the most recently changed
    /// first.
    pub documents: Vec<LibraryDocument>,
}

/// Card of a document, sent whole when it is saved.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct DocumentCard {
    /// Name, with its blanks cleaned; blank, the name of the connection.
    pub name: String,
    /// Description, empty for none.
    pub description: String,
    /// Folder, absent for the root.
    pub folder_id: Option<i64>,
    /// Names of its badges; a new name creates the badge.
    pub badges: Vec<String>,
}

/// Name and place of a folder, to create or change it.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct FolderInput {
    /// Name, with its blanks cleaned.
    pub name: String,
    /// Folder holding it, absent for the root.
    pub parent_id: Option<i64>,
}

/// Error of a text longer than allowed.
///
/// # Arguments
///
/// * `field` - Field checked.
/// * `min` - Characters at least.
/// * `max` - Characters at most.
/// * `length` - Characters received.
fn length_error(field: Field, min: usize, max: usize, length: usize) -> LibraryError {
    LibraryError::Invalid(ErrorDetail::FieldLength {
        field,
        min: count(min),
        max: count(max),
        length: count(length),
    })
}

/// Deletes the badges of the user that no document carries any more.
fn forget_unused_badges(db: &Connection, user_id: i64) -> Result<(), LibraryError> {
    db.execute(
        "DELETE FROM document_badges WHERE user_id = ?1
         AND id NOT IN (SELECT badge_id FROM document_badge_links)",
        params![user_id],
    )?;
    Ok(())
}

/// Library of the user, after the purge of the old drafts.
pub(crate) fn load(db: &Connection, user_id: i64) -> Result<Library, LibraryError> {
    documents::purge(db)?;
    forget_unused_badges(db, user_id)?;
    let folders = db
        .prepare(
            "SELECT id, parent_id, name FROM document_folders
             WHERE user_id = ?1 ORDER BY lower(name), id",
        )?
        .query_map(params![user_id], |row| {
            Ok(LibraryFolder {
                id: row.get(0)?,
                parent_id: row.get(1)?,
                name: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let badges = db
        .prepare(
            "SELECT id, name, hue FROM document_badges
             WHERE user_id = ?1 ORDER BY name, id",
        )?
        .query_map(params![user_id], |row| {
            Ok(LibraryBadge {
                id: row.get(0)?,
                name: row.get(1)?,
                hue: BadgeHue::of_key(&row.get::<_, String>(2)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut links: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT document_badge_links.document_id, document_badge_links.badge_id
         FROM document_badge_links
         JOIN document_badges ON document_badges.id = document_badge_links.badge_id
         WHERE document_badges.user_id = ?1
         ORDER BY document_badges.name",
    )?;
    for link in statement.query_map(params![user_id], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (document_id, badge_id) = link?;
        links.entry(document_id).or_default().push(badge_id);
    }
    let documents = db
        .prepare(
            "SELECT documents.id, documents.name, documents.description, editors.connection_id,
                    documents.folder_id, documents.saved_at != '', documents.closed_at = '',
                    documents.updated_at,
                    CASE WHEN documents.closed_at != '' AND documents.saved_at = ''
                         THEN strftime('%Y-%m-%dT%H:%M:%fZ', documents.closed_at,
                                       '+' || users.closed_editors_retention_days || ' days')
                         ELSE '' END,
                    editors.id IS NOT NULL
             FROM documents
             LEFT JOIN editors ON editors.id = documents.id
             JOIN users ON users.id = documents.user_id
             WHERE documents.user_id = ?1
             ORDER BY documents.updated_at DESC, documents.id DESC",
        )?
        .query_map(params![user_id], |row| {
            let id = row.get(0)?;
            Ok(LibraryDocument {
                kind: if row.get(9)? {
                    DocumentKind::Editor
                } else {
                    DocumentKind::Notebook
                },
                id,
                name: row.get(1)?,
                description: row.get(2)?,
                connection_id: row.get(3)?,
                folder_id: row.get(4)?,
                badges: links.remove(&id).unwrap_or_default(),
                saved: row.get(5)?,
                open: row.get(6)?,
                updated_at: row.get(7)?,
                purge_at: row.get(8)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Library {
        folders,
        badges,
        documents,
    })
}

/// Checks that a folder belongs to the user; `None`, the root, always does.
fn check_folder(db: &Connection, user_id: i64, folder_id: Option<i64>) -> Result<(), LibraryError> {
    let Some(folder_id) = folder_id else {
        return Ok(());
    };
    db.query_row(
        "SELECT 1 FROM document_folders WHERE id = ?1 AND user_id = ?2",
        params![folder_id, user_id],
        |_| Ok(()),
    )
    .optional()?
    .ok_or(LibraryError::NotFound)
}

/// Badge names of a card, cleaned: blanks gathered, empty ones dropped, each
/// name once (case ignored), every one checked in length.
fn badge_names(names: &[String]) -> Result<Vec<String>, LibraryError> {
    let mut kept: Vec<String> = Vec::new();
    for name in names {
        let name = normalize_name(name);
        let length = name.chars().count();
        if length > BADGE_MAX_LENGTH {
            return Err(length_error(Field::Badge, 1, BADGE_MAX_LENGTH, length));
        }
        if !name.is_empty()
            && !kept
                .iter()
                .any(|other| other.to_lowercase() == name.to_lowercase())
        {
            kept.push(name);
        }
    }
    Ok(kept)
}

/// Id of the badge `name` of the user, created with the next hue of the
/// palette if it does not exist yet.
fn badge_id(db: &Connection, user_id: i64, name: &str) -> Result<i64, LibraryError> {
    let existing = db
        .query_row(
            "SELECT id FROM document_badges WHERE user_id = ?1 AND name = ?2",
            params![user_id, name],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let created: i64 = db.query_row(
        "SELECT COUNT(*) FROM document_badges WHERE user_id = ?1",
        params![user_id],
        |row| row.get(0),
    )?;
    // The count is never negative.
    let hue = HUES[usize::try_from(created).unwrap_or_default() % HUES.len()];
    db.execute(
        "INSERT INTO document_badges (user_id, name, hue) VALUES (?1, ?2, ?3)",
        params![user_id, name, hue.key()],
    )?;
    Ok(db.last_insert_rowid())
}

/// Name of an editor, cleaned and checked: that of its connection when blank.
fn editor_name(
    db: &Connection,
    user_id: i64,
    connection_id: Option<i64>,
    name: &str,
) -> Result<String, LibraryError> {
    let name = normalize_name(name);
    if name.is_empty() {
        return Ok(default_name(db, user_id, connection_id)?);
    }
    check_name(&name)?;
    Ok(name)
}

/// Saves the card of document `id`, open or closed: its name, description,
/// badges and folder. A draft becomes a saved document, kept in the library.
/// Returns `false` if the document does not exist or belongs to another user.
pub(crate) fn save_card(
    db: &Connection,
    user_id: i64,
    id: i64,
    card: &DocumentCard,
) -> Result<bool, LibraryError> {
    let found: Option<(bool, Option<i64>)> = db
        .query_row(
            "SELECT editors.id IS NOT NULL, editors.connection_id
             FROM documents LEFT JOIN editors USING (id)
             WHERE documents.id = ?1 AND documents.user_id = ?2",
            params![id, user_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((is_editor, connection_id)) = found else {
        return Ok(false);
    };
    let name = if is_editor {
        editor_name(db, user_id, connection_id, &card.name)?
    } else {
        notebook_name(&card.name)?
    };
    let description = card.description.trim();
    let length = description.chars().count();
    if length > DESCRIPTION_MAX_LENGTH {
        return Err(length_error(
            Field::Description,
            0,
            DESCRIPTION_MAX_LENGTH,
            length,
        ));
    }
    check_folder(db, user_id, card.folder_id)?;
    let badges = badge_names(&card.badges)?;

    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        &format!(
            "UPDATE documents SET name = ?2, description = ?3, folder_id = ?4,
             saved_at = CASE WHEN saved_at = '' THEN {NOW} ELSE saved_at END,
             updated_at = {NOW}
             WHERE id = ?1"
        ),
        params![id, name, description, card.folder_id],
    )?;
    transaction.execute(
        "DELETE FROM document_badge_links WHERE document_id = ?1",
        params![id],
    )?;
    for badge in &badges {
        let badge_id = badge_id(&transaction, user_id, badge)?;
        transaction.execute(
            "INSERT INTO document_badge_links (document_id, badge_id) VALUES (?1, ?2)",
            params![id, badge_id],
        )?;
    }
    forget_unused_badges(&transaction, user_id)?;
    transaction.commit()?;
    Ok(true)
}

/// Takes document `id` out of the library: it becomes a draft again, without
/// folder nor badges, and keeps its name and description. Closed, it is
/// purged after the retention, counted from now: until then, saving it
/// again brings it back. Returns `false` if it is not a saved document of the
/// user.
pub(crate) fn unsave(db: &Connection, user_id: i64, id: i64) -> Result<bool, LibraryError> {
    let transaction = db.unchecked_transaction()?;
    let updated = transaction.execute(
        &format!(
            "UPDATE documents SET saved_at = '', folder_id = NULL,
             closed_at = CASE WHEN closed_at = '' THEN '' ELSE {NOW} END
             WHERE id = ?1 AND user_id = ?2 AND saved_at != ''"
        ),
        params![id, user_id],
    )?;
    if updated == 0 {
        return Ok(false);
    }
    transaction.execute(
        "DELETE FROM document_badge_links WHERE document_id = ?1",
        params![id],
    )?;
    forget_unused_badges(&transaction, user_id)?;
    transaction.commit()?;
    Ok(true)
}

/// Name of a folder, cleaned and checked: 1 to 100 characters.
fn folder_name(name: &str) -> Result<String, LibraryError> {
    let name = normalize_name(name);
    let length = name.chars().count();
    if length == 0 || length > FOLDER_NAME_MAX_LENGTH {
        return Err(length_error(Field::Name, 1, FOLDER_NAME_MAX_LENGTH, length));
    }
    Ok(name)
}

/// Checks that no other folder of the place `parent_id` is named `name`,
/// case ignored, as the table requires.
///
/// # Arguments
///
/// * `db` - Internal database.
/// * `user_id` - Owner of the folders.
/// * `parent_id` - Place of the folder, `None` for the root.
/// * `name` - Name wanted.
/// * `except` - Folder renamed or moved, which does not count.
fn check_free_name(
    db: &Connection,
    user_id: i64,
    parent_id: Option<i64>,
    name: &str,
    except: Option<i64>,
) -> Result<(), LibraryError> {
    let taken = db
        .query_row(
            "SELECT 1 FROM document_folders
             WHERE user_id = ?1 AND ifnull(parent_id, 0) = ifnull(?2, 0)
               AND lower(name) = lower(?3) AND id IS NOT ?4",
            params![user_id, parent_id, name, except],
            |_| Ok(()),
        )
        .optional()?;
    match taken {
        Some(()) => Err(LibraryError::Conflict(
            ErrorDetail::DuplicateLibraryFolder {
                name: name.to_string(),
            },
        )),
        None => Ok(()),
    }
}

/// Creates a folder of the user, and returns it.
pub(crate) fn create_folder(
    db: &Connection,
    user_id: i64,
    input: &FolderInput,
) -> Result<LibraryFolder, LibraryError> {
    let name = folder_name(&input.name)?;
    check_folder(db, user_id, input.parent_id)?;
    check_free_name(db, user_id, input.parent_id, &name, None)?;
    db.execute(
        "INSERT INTO document_folders (user_id, parent_id, name) VALUES (?1, ?2, ?3)",
        params![user_id, input.parent_id, name],
    )?;
    Ok(LibraryFolder {
        id: db.last_insert_rowid(),
        parent_id: input.parent_id,
        name,
    })
}

/// Renames or moves folder `id`, with its content. A folder never moves into
/// itself nor into one of its subfolders. Returns `false` if it does not
/// exist or belongs to another user.
pub(crate) fn update_folder(
    db: &Connection,
    user_id: i64,
    id: i64,
    input: &FolderInput,
) -> Result<bool, LibraryError> {
    let name = folder_name(&input.name)?;
    if check_folder(db, user_id, Some(id)).is_err() {
        return Ok(false);
    }
    check_folder(db, user_id, input.parent_id)?;
    if let Some(parent_id) = input.parent_id {
        let inside = db
            .query_row(
                "WITH RECURSIVE inner_folders (id) AS (
                     SELECT ?1
                     UNION SELECT document_folders.id FROM document_folders
                     JOIN inner_folders ON document_folders.parent_id = inner_folders.id
                 )
                 SELECT 1 FROM inner_folders WHERE id = ?2",
                params![id, parent_id],
                |_| Ok(()),
            )
            .optional()?;
        if inside.is_some() {
            return Err(LibraryError::Invalid(ErrorDetail::LibraryFolderCycle));
        }
    }
    check_free_name(db, user_id, input.parent_id, &name, Some(id))?;
    db.execute(
        "UPDATE document_folders SET name = ?2, parent_id = ?3 WHERE id = ?1",
        params![id, name, input.parent_id],
    )?;
    Ok(true)
}

/// Deletes folder `id`, if it is empty: neither folder nor editor in it.
/// Returns `false` if it does not exist or belongs to another user.
pub(crate) fn delete_folder(db: &Connection, user_id: i64, id: i64) -> Result<bool, LibraryError> {
    if check_folder(db, user_id, Some(id)).is_err() {
        return Ok(false);
    }
    let used: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM document_folders WHERE parent_id = ?1)
             OR EXISTS (SELECT 1 FROM documents WHERE folder_id = ?1)",
        params![id],
        |row| row.get(0),
    )?;
    if used {
        return Err(LibraryError::Conflict(ErrorDetail::LibraryFolderNotEmpty));
    }
    db.execute("DELETE FROM document_folders WHERE id = ?1", params![id])?;
    Ok(true)
}

/// Routes of the library.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/library", get(get_library))
        .route(
            "/api/documents/{id}/save",
            put(save_document).delete(unsave_document),
        )
        .route("/api/library/folders", post(post_folder))
        .route(
            "/api/library/folders/{id}",
            put(put_folder).delete(remove_folder),
        )
}

/// `GET /api/library`: folders, badges and editors of the user.
async fn get_library(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Library>, ApiError> {
    let library = state.with_db(move |db, _| load(db, user.id)).await?;
    Ok(Json(library))
}

/// `PUT /api/documents/{id}/save`: saves the card of a document.
async fn save_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(card): Json<DocumentCard>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| save_card(db, user.id, id, &card))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/documents/{id}/save`: takes a document out of the library.
async fn unsave_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| unsave(db, user.id, id)).await?;
    no_content_or_not_found(found)
}

/// `POST /api/library/folders`: creates a folder.
async fn post_folder(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<FolderInput>,
) -> Result<(StatusCode, Json<LibraryFolder>), ApiError> {
    let folder = state
        .with_db(move |db, _| create_folder(db, user.id, &input))
        .await?;
    Ok((StatusCode::CREATED, Json(folder)))
}

/// `PUT /api/library/folders/{id}`: renames or moves a folder.
async fn put_folder(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<FolderInput>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update_folder(db, user.id, id, &input))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/library/folders/{id}`: deletes an empty folder.
async fn remove_folder(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| delete_folder(db, user.id, id))
        .await?;
    no_content_or_not_found(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::{close, reopen};
    use crate::editors::{EditorUpdate, NewEditor, create, list_open, update};
    use crate::notebooks::{self, NotebookInput};
    use crate::store;

    /// Test database with one user.
    fn setup() -> (Connection, i64) {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        (db, user_id)
    }

    /// Creates an editor of the user with a text, and returns its id.
    fn written(db: &Connection, user_id: i64) -> i64 {
        let editor = create(db, user_id, &NewEditor::default()).unwrap();
        let changed = EditorUpdate {
            name: String::new(),
            sql: "SELECT 1".to_string(),
            connection_id: None,
        };
        assert!(update(db, user_id, editor.id, &changed).unwrap());
        editor.id
    }

    /// Card of the given name, folder and badges, without description.
    fn card(name: &str, folder_id: Option<i64>, badges: &[&str]) -> DocumentCard {
        DocumentCard {
            name: name.to_string(),
            description: String::new(),
            folder_id,
            badges: badges.iter().map(ToString::to_string).collect(),
        }
    }

    /// Folder of the given name and place.
    fn folder(name: &str, parent_id: Option<i64>) -> FolderInput {
        FolderInput {
            name: name.to_string(),
            parent_id,
        }
    }

    /// Closes every editor of the user, as closed 30 days ago.
    fn closed_long_ago(db: &Connection, user_id: i64) {
        db.execute(
            "UPDATE documents SET closed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-30 days')
             WHERE user_id = ?1",
            params![user_id],
        )
        .unwrap();
    }

    #[test]
    fn a_saved_editor_outlives_the_purge_and_a_draft_does_not() {
        let (db, user_id) = setup();
        let saved = written(&db, user_id);
        let draft = written(&db, user_id);
        assert!(save_card(&db, user_id, saved, &card("Sales", None, &[])).unwrap());
        let open = list_open(&db, user_id).unwrap();
        assert_eq!(
            open.iter().map(|e| e.saved).collect::<Vec<_>>(),
            [true, false]
        );

        assert!(close(&db, user_id, saved).unwrap());
        assert!(close(&db, user_id, draft).unwrap());
        // The purge date of the draft is its closing plus the retention (1 day).
        let library = load(&db, user_id).unwrap();
        let of = |id| library.documents.iter().find(|e| e.id == id).unwrap();
        assert_eq!(of(saved).purge_at, "");
        let expected: String = db
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', closed_at, '+1 days') FROM documents WHERE id = ?1",
                params![draft],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(of(draft).purge_at, expected);

        closed_long_ago(&db, user_id);
        let library = load(&db, user_id).unwrap();
        assert_eq!(
            library.documents.iter().map(|e| e.id).collect::<Vec<_>>(),
            [saved]
        );
        assert!(!library.documents[0].open);
        assert!(reopen(&db, user_id, saved).unwrap());
        assert!(load(&db, user_id).unwrap().documents[0].open);
    }

    #[test]
    fn a_notebook_is_saved_under_a_name_its_file_can_take() {
        let (db, user_id) = setup();
        let input = NotebookInput {
            name: "Ventes".to_string(),
        };
        let id = notebooks::create(&db, user_id, &input).unwrap().id;
        for refused in ["", "Ventes: 2026"] {
            assert!(matches!(
                save_card(&db, user_id, id, &card(refused, None, &[])),
                Err(LibraryError::Documents(DocumentsError::Invalid(_)))
            ));
        }
        assert!(save_card(&db, user_id, id, &card("Ventes 2026", None, &["Rapport"])).unwrap());
        assert!(close(&db, user_id, id).unwrap());

        let saved = load(&db, user_id).unwrap().documents.remove(0);
        assert_eq!(saved.kind, DocumentKind::Notebook);
        assert_eq!((saved.name.as_str(), saved.open), ("Ventes 2026", false));
        assert_eq!(saved.badges.len(), 1);
        assert!(reopen(&db, user_id, id).unwrap());
        assert_eq!(notebooks::list_open(&db, user_id).unwrap().len(), 1);
    }

    #[test]
    fn a_saved_editor_with_a_blank_text_is_kept_when_closed() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        assert!(save_card(&db, user_id, editor.id, &card("Empty", None, &[])).unwrap());
        assert!(close(&db, user_id, editor.id).unwrap());
        assert_eq!(load(&db, user_id).unwrap().documents.len(), 1);
    }

    #[test]
    fn saves_the_card_and_creates_the_badges_it_names() {
        let (db, user_id) = setup();
        let first = written(&db, user_id);
        let second = written(&db, user_id);
        let mut first_card = card(
            "  Top   clients ",
            None,
            &["rapport", " Mensuel ", "RAPPORT", ""],
        );
        first_card.description = "  Clients by revenue. ".to_string();
        assert!(save_card(&db, user_id, first, &first_card).unwrap());
        assert!(save_card(&db, user_id, second, &card("Carts", None, &["Rapport"])).unwrap());

        let library = load(&db, user_id).unwrap();
        // One badge per name, case ignored, in the order of the names, each with its own hue.
        let names: Vec<_> = library.badges.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Mensuel", "rapport"]);
        assert_eq!(
            library.badges.iter().map(|b| b.hue).collect::<Vec<_>>(),
            [BadgeHue::Violet, BadgeHue::Blue]
        );
        let of = |id| library.documents.iter().find(|e| e.id == id).unwrap();
        assert_eq!(of(first).name, "Top clients");
        assert_eq!(of(first).description, "Clients by revenue.");
        assert_eq!(
            of(first).badges,
            [library.badges[0].id, library.badges[1].id]
        );
        assert_eq!(of(second).badges, [library.badges[1].id]);

        // A badge no editor carries any more goes away.
        assert!(
            save_card(
                &db,
                user_id,
                first,
                &card("Top clients", None, &["rapport"])
            )
            .unwrap()
        );
        let library = load(&db, user_id).unwrap();
        assert_eq!(library.badges.len(), 1);

        // Another user changes nothing.
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!save_card(&db, other, first, &card("Theirs", None, &[])).unwrap());
        assert!(load(&db, other).unwrap().documents.is_empty());
    }

    #[test]
    fn refuses_a_card_too_long_or_in_a_folder_of_another_user() {
        let (db, user_id) = setup();
        let editor = written(&db, user_id);
        let mut long = card("Sales", None, &[]);
        long.description = "é".repeat(301);
        assert!(matches!(
            save_card(&db, user_id, editor, &long),
            Err(LibraryError::Invalid(ErrorDetail::FieldLength {
                field: Field::Description,
                ..
            }))
        ));
        let badge = "b".repeat(51);
        assert!(matches!(
            save_card(&db, user_id, editor, &card("Sales", None, &[&badge])),
            Err(LibraryError::Invalid(ErrorDetail::FieldLength {
                field: Field::Badge,
                ..
            }))
        ));
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        let theirs = create_folder(&db, other, &folder("Theirs", None)).unwrap();
        assert!(matches!(
            save_card(&db, user_id, editor, &card("Sales", Some(theirs.id), &[])),
            Err(LibraryError::NotFound)
        ));
        // Nothing was saved.
        assert!(!load(&db, user_id).unwrap().documents[0].saved);
    }

    #[test]
    fn taking_an_editor_out_makes_it_a_draft_purged_after_the_retention() {
        let (db, user_id) = setup();
        let editor = written(&db, user_id);
        let sales = create_folder(&db, user_id, &folder("Sales", None)).unwrap();
        assert!(
            save_card(
                &db,
                user_id,
                editor,
                &card("Sales", Some(sales.id), &["rapport"])
            )
            .unwrap()
        );
        assert!(close(&db, user_id, editor).unwrap());
        closed_long_ago(&db, user_id);

        // Closed 30 days ago, taken out now: the retention counts from now.
        assert!(unsave(&db, user_id, editor).unwrap());
        assert!(!unsave(&db, user_id, editor).unwrap());
        let library = load(&db, user_id).unwrap();
        let draft = &library.documents[0];
        assert!(!draft.saved);
        assert_eq!((draft.folder_id, draft.badges.len()), (None, 0));
        assert!(!draft.purge_at.is_empty());
        assert!(library.badges.is_empty());
        // Saved again before its purge, it comes back.
        assert!(save_card(&db, user_id, editor, &card("Sales", None, &[])).unwrap());
        assert!(load(&db, user_id).unwrap().documents[0].saved);
    }

    #[test]
    fn creates_renames_and_moves_folders_without_cycle() {
        let (db, user_id) = setup();
        let sales = create_folder(&db, user_id, &folder(" Ventes ", None)).unwrap();
        let reports = create_folder(&db, user_id, &folder("Rapports", Some(sales.id))).unwrap();
        assert_eq!(sales.name, "Ventes");

        // Same name at the same place, case ignored: refused; elsewhere: allowed.
        assert!(matches!(
            create_folder(&db, user_id, &folder("ventes", None)),
            Err(LibraryError::Conflict(
                ErrorDetail::DuplicateLibraryFolder { .. }
            ))
        ));
        assert!(create_folder(&db, user_id, &folder("Ventes", Some(sales.id))).is_ok());
        assert!(matches!(
            create_folder(&db, user_id, &folder("  ", None)),
            Err(LibraryError::Invalid(ErrorDetail::FieldLength {
                field: Field::Name,
                ..
            }))
        ));

        // Into itself or one of its subfolders: refused.
        for parent in [sales.id, reports.id] {
            assert!(matches!(
                update_folder(&db, user_id, sales.id, &folder("Ventes", Some(parent))),
                Err(LibraryError::Invalid(ErrorDetail::LibraryFolderCycle))
            ));
        }
        assert!(update_folder(&db, user_id, reports.id, &folder("Mensuels", None)).unwrap());
        let folders = load(&db, user_id).unwrap().folders;
        assert_eq!(
            folders,
            [
                LibraryFolder {
                    id: reports.id,
                    parent_id: None,
                    name: "Mensuels".to_string()
                },
                LibraryFolder {
                    id: sales.id,
                    parent_id: None,
                    name: "Ventes".to_string()
                },
                LibraryFolder {
                    id: folders[2].id,
                    parent_id: Some(sales.id),
                    name: "Ventes".to_string()
                },
            ]
        );
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!update_folder(&db, other, sales.id, &folder("Mine", None)).unwrap());
    }

    #[test]
    fn deletes_only_an_empty_folder() {
        let (db, user_id) = setup();
        let sales = create_folder(&db, user_id, &folder("Ventes", None)).unwrap();
        let reports = create_folder(&db, user_id, &folder("Rapports", Some(sales.id))).unwrap();
        let editor = written(&db, user_id);
        assert!(save_card(&db, user_id, editor, &card("Top", Some(reports.id), &[])).unwrap());

        for id in [sales.id, reports.id] {
            assert!(matches!(
                delete_folder(&db, user_id, id),
                Err(LibraryError::Conflict(ErrorDetail::LibraryFolderNotEmpty))
            ));
        }
        assert!(save_card(&db, user_id, editor, &card("Top", None, &[])).unwrap());
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!delete_folder(&db, other, reports.id).unwrap());
        assert!(delete_folder(&db, user_id, reports.id).unwrap());
        assert!(delete_folder(&db, user_id, sales.id).unwrap());
        assert!(load(&db, user_id).unwrap().folders.is_empty());
    }
}
