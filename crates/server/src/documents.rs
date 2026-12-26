//! Documents of the user: what their kinds have in common
//! (`docs/roadmaps/NOTEBOOK.md`, decision 1). Each one has a tab at the top
//! of the screen, in one order for all, a name, and a place in the library
//! (`library.rs`). What a kind has of its own is in its module: the SQL
//! editors (`editors.rs`) and the notebooks (`notebooks.rs`).
//!
//! Closing a document marks it as closed (`closed_at`), with everything it
//! holds. A draft, never saved in the library, stays reopenable for the days
//! set in the preferences of the user (1 by default), then it is purged; a
//! draft closed while it holds nothing is deleted at once. A saved document
//! is kept, closed, in the library.
//!
//! Routes:
//!
//! | Method and path                     | Role                                                |
//! |-------------------------------------|-----------------------------------------------------|
//! | `GET /api/documents`                | Open documents, in order.                           |
//! | `PUT /api/documents/order`          | Orders the open documents as given (204).           |
//! | `DELETE /api/documents/{id}`        | Closes a document, reopenable unless empty (204).   |
//! | `POST /api/documents/{id}/reopen`   | Reopens a closed document (204).                    |

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::connections::count;
use crate::editors::{self, Editor};
use crate::error_detail::{ErrorDetail, Field};
use crate::notebooks::{self, Notebook};

/// Maximum length of the name of a document or a result tab, in characters.
const NAME_MAX_LENGTH: usize = 100;

/// Current instant, in the format of the internal database's date columns.
pub(crate) const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Errors managing documents.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DocumentsError {
    /// Invalid input: the message says which field and why.
    #[error("{0}")]
    Invalid(ErrorDetail),

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Unreadable saved display or result.
    #[error("unreadable saved display or result: {0}")]
    Json(#[from] serde_json::Error),
}

/// Open document, as the interface receives it, by its kind.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum OpenDocument {
    /// SQL editor.
    Editor(Box<Editor>),
    /// Notebook.
    Notebook(Notebook),
}

/// New order of a list: ids in display order.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct Order {
    /// Ids, from first to last.
    pub ids: Vec<i64>,
}

/// Checks the length of a name, blank for the default one.
pub(crate) fn check_name(name: &str) -> Result<(), DocumentsError> {
    check_name_length(name, 0)
}

/// Checks the length of a name that has no default one.
pub(crate) fn check_filled_name(name: &str) -> Result<(), DocumentsError> {
    check_name_length(name, 1)
}

/// Checks that a name has from `min` to `NAME_MAX_LENGTH` characters.
fn check_name_length(name: &str, min: usize) -> Result<(), DocumentsError> {
    let length = name.chars().count();
    if !(min..=NAME_MAX_LENGTH).contains(&length) {
        return Err(DocumentsError::Invalid(ErrorDetail::FieldLength {
            field: Field::Name,
            min: count(min),
            max: count(NAME_MAX_LENGTH),
            length: count(length),
        }));
    }
    Ok(())
}

/// Cleans a name typed by the user: every run of blanks (space, tab, line
/// breaks...) becomes a single space, and the ends are trimmed.
pub(crate) fn normalize_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Empty response (204) or 404 depending on whether the target was found.
pub(crate) fn no_content_or_not_found(found: bool) -> Result<StatusCode, ApiError> {
    if found {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

/// Creates a document named `name` after the open ones, and returns its id.
/// The row of its kind follows, in the same transaction.
pub(crate) fn insert(db: &Connection, user_id: i64, name: &str) -> Result<i64, DocumentsError> {
    db.execute(
        "INSERT INTO documents (user_id, name, position)
         SELECT ?1, ?2, COALESCE(MAX(position) + 1, 0) FROM documents
         WHERE user_id = ?1 AND closed_at = ''",
        params![user_id, name],
    )?;
    Ok(db.last_insert_rowid())
}

/// Deletes the drafts closed for longer than the retention of their user
/// (`closed_editors_retention_days`), all users together, with everything
/// they hold: a saved document is kept. Returns their number.
pub(crate) fn purge(db: &Connection) -> Result<usize, DocumentsError> {
    Ok(db.execute(
        "DELETE FROM documents WHERE closed_at != '' AND saved_at = ''
         AND closed_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || (
             SELECT closed_editors_retention_days FROM users WHERE users.id = documents.user_id
         ) || ' days')",
        [],
    )?)
}

/// Open documents of the user, all kinds together, in the order of the tabs.
pub(crate) fn list_open(
    db: &Connection,
    user_id: i64,
) -> Result<Vec<OpenDocument>, DocumentsError> {
    purge(db)?;
    let mut documents: HashMap<i64, OpenDocument> = editors::list_open(db, user_id)?
        .into_iter()
        .map(|editor| (editor.id, OpenDocument::Editor(Box::new(editor))))
        .collect();
    documents.extend(
        notebooks::list_open(db, user_id)?
            .into_iter()
            .map(|notebook| (notebook.id, OpenDocument::Notebook(notebook))),
    );
    let order = db
        .prepare(
            "SELECT id FROM documents WHERE user_id = ?1 AND closed_at = '' ORDER BY position, id",
        )?
        .query_map(params![user_id], |row| row.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;
    Ok(order.iter().filter_map(|id| documents.remove(id)).collect())
}

/// Orders the user's open documents as given.
pub(crate) fn reorder(db: &Connection, user_id: i64, order: &Order) -> Result<(), DocumentsError> {
    for (position, id) in (0_i64..).zip(&order.ids) {
        db.execute(
            "UPDATE documents SET position = ?3 WHERE id = ?1 AND user_id = ?2",
            params![id, user_id, position],
        )?;
    }
    Ok(())
}

/// Does the document `id` hold nothing worth reopening: an editor with a
/// blank text, or a notebook whose cells all have one?
fn is_empty(db: &Connection, id: i64) -> Result<bool, DocumentsError> {
    match editors::text_of(db, id)? {
        Some(sql) => Ok(editors::is_blank(&sql)),
        None => Ok(!notebooks::cells::has_text(db, id)?),
    }
}

/// Closes document `id`: a saved one stays in the library, a draft stays
/// reopenable until its purge. A draft that holds nothing worth reopening is
/// deleted at once, with its row of its kind. Returns `false` if it does not
/// exist, is already closed or belongs to another user.
pub(crate) fn close(db: &Connection, user_id: i64, id: i64) -> Result<bool, DocumentsError> {
    let saved: Option<bool> = db
        .query_row(
            "SELECT saved_at != '' FROM documents
             WHERE id = ?1 AND user_id = ?2 AND closed_at = ''",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(saved) = saved else {
        return Ok(false);
    };
    if !saved && is_empty(db, id)? {
        db.execute("DELETE FROM documents WHERE id = ?1", params![id])?;
    } else {
        db.execute(
            &format!("UPDATE documents SET closed_at = {NOW} WHERE id = ?1"),
            params![id],
        )?;
    }
    Ok(true)
}

/// Reopens the closed document `id`, after the open ones. Returns `false` if
/// it does not exist, is already open or belongs to another user.
pub(crate) fn reopen(db: &Connection, user_id: i64, id: i64) -> Result<bool, DocumentsError> {
    let reopened = db.execute(
        "UPDATE documents SET closed_at = '',
             position = (SELECT COALESCE(MAX(position) + 1, 0) FROM documents
                         WHERE user_id = ?2 AND closed_at = '')
         WHERE id = ?1 AND user_id = ?2 AND closed_at != ''",
        params![id, user_id],
    )?;
    Ok(reopened == 1)
}

/// Name of the document `id`.
pub(crate) fn name_of(db: &Connection, id: i64) -> Result<String, DocumentsError> {
    Ok(db.query_row(
        "SELECT name FROM documents WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?)
}

/// Routes of the documents.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/documents", get(list_documents))
        .route("/api/documents/order", put(reorder_documents))
        .route("/api/documents/{id}", delete(close_document))
        .route("/api/documents/{id}/reopen", post(reopen_document))
}

/// `GET /api/documents`: open documents, in order.
async fn list_documents(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<OpenDocument>>, ApiError> {
    let documents = state.with_db(move |db, _| list_open(db, user.id)).await?;
    Ok(Json(documents))
}

/// `PUT /api/documents/order`: orders the open documents.
async fn reorder_documents(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(order): Json<Order>,
) -> Result<StatusCode, ApiError> {
    state
        .with_db(move |db, _| reorder(db, user.id, &order))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/documents/{id}`: closes the document.
async fn close_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| close(db, user.id, id)).await?;
    if found {
        // A closed document no longer has a session: its connections close.
        state.sessions.stop_document(id);
        notebooks::files::close(&state, id);
    }
    no_content_or_not_found(found)
}

/// `POST /api/documents/{id}/reopen`: reopens a closed document.
async fn reopen_document(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| reopen(db, user.id, id)).await?;
    no_content_or_not_found(found)
}
