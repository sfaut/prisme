//! Notebooks (`docs/roadmaps/NOTEBOOK.md`): the documents (`documents.rs`)
//! made of cells (`notebooks/cells.rs`), with the display the user arranged
//! (`notebooks/display.rs`).
//!
//! The name of a notebook is that of its file: the characters that Windows
//! forbids there are refused (decision 9). The page gives the default name,
//! in the language of the interface: a blank name is refused.
//!
//! Routes:
//!
//! | Method and path                     | Role                                          |
//! |-------------------------------------|-----------------------------------------------|
//! | `POST /api/notebooks`               | Creates an empty notebook, after the others.  |
//! | `PUT /api/notebooks/{id}`           | Renames a notebook (204).                     |
//! | `DELETE /api/notebooks/{id}`        | Deletes a notebook and its file (204).        |
//! | `PUT /api/notebooks/{id}/display`   | Saves the display of a notebook (204).        |
//!
//! Those of the cells are in `notebooks/cells.rs`.

pub(crate) mod cells;
pub(crate) mod display;
pub(crate) mod files;
pub(crate) mod links;
pub(crate) mod runs;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{post, put};
use axum::{Json, Router};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::documents::{
    self, DocumentsError, NOW, check_filled_name, no_content_or_not_found, normalize_name,
};
use crate::error_detail::ErrorDetail;

use self::display::NotebookDisplay;

/// Characters that Windows forbids in the name of a file. The page refuses
/// the same ones as they are typed (`web/src/components/notebook/notebookName.ts`).
const FORBIDDEN_CHARACTERS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Open notebook, as the interface receives it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct Notebook {
    /// Id of the notebook, that of its document.
    pub id: i64,
    /// Name, never blank.
    pub name: String,
    /// Saved in the library: kept when closed. `false` for a draft, purged
    /// after its closing.
    pub saved: bool,
    /// Its display, `null` as long as none was saved.
    pub display: Option<NotebookDisplay>,
}

/// Name of a notebook, to create or rename it.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct NotebookInput {
    /// Name, with its blanks cleaned.
    pub name: String,
}

/// Name of a notebook, cleaned and checked: 1 to 100 characters, none of
/// those forbidden in the name of a file.
pub(crate) fn notebook_name(name: &str) -> Result<String, DocumentsError> {
    let name = normalize_name(name);
    check_filled_name(&name)?;
    match name.chars().find(|c| FORBIDDEN_CHARACTERS.contains(c)) {
        Some(character) => Err(DocumentsError::Invalid(ErrorDetail::NameCharacter {
            character: character.to_string(),
        })),
        None => Ok(name),
    }
}

/// Open notebooks of the user.
pub(crate) fn list_open(db: &Connection, user_id: i64) -> Result<Vec<Notebook>, DocumentsError> {
    let rows = db
        .prepare(
            "SELECT id, name, saved_at != '', display FROM notebooks JOIN documents USING (id)
             WHERE user_id = ?1 AND closed_at = ''",
        )?
        .query_map(params![user_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(id, name, saved, display)| {
            Ok(Notebook {
                id,
                name,
                saved,
                display: (!display.is_empty())
                    .then(|| serde_json::from_str(&display))
                    .transpose()?,
            })
        })
        .collect()
}

/// Creates an empty notebook, a draft, after the open documents.
pub(crate) fn create(
    db: &Connection,
    user_id: i64,
    input: &NotebookInput,
) -> Result<Notebook, DocumentsError> {
    let name = notebook_name(&input.name)?;
    let transaction = db.unchecked_transaction()?;
    let id = documents::insert(&transaction, user_id, &name)?;
    transaction.execute("INSERT INTO notebooks (id) VALUES (?1)", params![id])?;
    transaction.commit()?;
    Ok(Notebook {
        id,
        name,
        saved: false,
        display: None,
    })
}

/// Renames the notebook `id`. Returns `false` if it does not exist, is closed
/// or belongs to another user.
pub(crate) fn rename(
    db: &Connection,
    user_id: i64,
    id: i64,
    input: &NotebookInput,
) -> Result<bool, DocumentsError> {
    let name = notebook_name(&input.name)?;
    let renamed = db.execute(
        &format!(
            "UPDATE documents SET name = ?3, updated_at = {NOW}
             WHERE id = ?1 AND user_id = ?2 AND closed_at = ''
               AND id IN (SELECT id FROM notebooks)"
        ),
        params![id, user_id, name],
    )?;
    Ok(renamed == 1)
}

/// Deletes the notebook `id`, open or closed, with its cells and their runs.
/// Returns `false` if it does not exist or belongs to another user.
pub(crate) fn delete(db: &Connection, user_id: i64, id: i64) -> Result<bool, DocumentsError> {
    let deleted = db.execute(
        "DELETE FROM documents WHERE id = ?1 AND user_id = ?2
             AND id IN (SELECT id FROM notebooks)",
        params![id, user_id],
    )?;
    Ok(deleted == 1)
}

/// Saves the display of the open notebook `id`. Returns `false` if it does
/// not exist or belongs to another user.
pub(crate) fn save_display(
    db: &Connection,
    user_id: i64,
    id: i64,
    display: &NotebookDisplay,
) -> Result<bool, DocumentsError> {
    let updated = db.execute(
        "UPDATE notebooks SET display = ?3
         WHERE id = ?1
           AND id IN (SELECT id FROM documents WHERE user_id = ?2 AND closed_at = '')",
        params![id, user_id, serde_json::to_string(display)?],
    )?;
    Ok(updated == 1)
}

/// Routes of the notebooks and of their cells.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/notebooks", post(create_notebook))
        .route(
            "/api/notebooks/{id}",
            put(rename_notebook).delete(delete_notebook),
        )
        .route("/api/notebooks/{id}/display", put(update_display))
        .merge(cells::routes())
        .merge(links::routes())
}

/// `POST /api/notebooks`: creates an empty notebook.
async fn create_notebook(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<NotebookInput>,
) -> Result<(StatusCode, Json<Notebook>), ApiError> {
    let notebook = state
        .with_db(move |db, _| create(db, user.id, &input))
        .await?;
    Ok((StatusCode::CREATED, Json(notebook)))
}

/// `PUT /api/notebooks/{id}`: renames a notebook.
async fn rename_notebook(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<NotebookInput>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| rename(db, user.id, id, &input))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/notebooks/{id}`: deletes the notebook, then its file.
async fn delete_notebook(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| delete(db, user.id, id)).await?;
    if found {
        files::close(&state, id);
    }
    no_content_or_not_found(found)
}

/// `PUT /api/notebooks/{id}/display`: saves the display of a notebook.
async fn update_display(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(display): Json<NotebookDisplay>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| save_display(db, user.id, id, &display))
        .await?;
    no_content_or_not_found(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::{OpenDocument, Order, close, reorder};
    use crate::editors::{self, NewEditor};
    use crate::store;

    /// Test database with one user.
    fn setup() -> (Connection, i64) {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        (db, user_id)
    }

    /// Input of the given name.
    fn named(name: &str) -> NotebookInput {
        NotebookInput {
            name: name.to_string(),
        }
    }

    /// Number of rows of the table `table`.
    fn rows(db: &Connection, table: &str) -> i64 {
        db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    }

    #[test]
    fn shares_one_order_of_tabs_with_the_editors() {
        let (db, user_id) = setup();
        let editor = editors::create(&db, user_id, &NewEditor::default()).unwrap();
        let notebook = create(&db, user_id, &named("  Ventes \t 2026 ")).unwrap();
        assert_eq!(notebook.name, "Ventes 2026");
        let kinds = || {
            documents::list_open(&db, user_id)
                .unwrap()
                .iter()
                .map(|document| match document {
                    OpenDocument::Editor(editor) => ("editor", editor.id),
                    OpenDocument::Notebook(notebook) => ("notebook", notebook.id),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(), [("editor", editor.id), ("notebook", notebook.id)]);
        let order = Order {
            ids: vec![notebook.id, editor.id],
        };
        reorder(&db, user_id, &order).unwrap();
        assert_eq!(kinds(), [("notebook", notebook.id), ("editor", editor.id)]);
    }

    #[test]
    fn refuses_a_blank_name_and_names_the_forbidden_character() {
        let (db, user_id) = setup();
        assert!(matches!(
            create(&db, user_id, &named(" \t ")),
            Err(DocumentsError::Invalid(ErrorDetail::FieldLength {
                min: 1,
                ..
            }))
        ));
        let notebook = create(&db, user_id, &named("Ventes")).unwrap();
        for character in FORBIDDEN_CHARACTERS {
            let refused = rename(&db, user_id, notebook.id, &named(&format!("a{character}b")));
            assert!(
                matches!(
                    refused,
                    Err(DocumentsError::Invalid(ErrorDetail::NameCharacter { character: ref c }))
                        if *c == character.to_string()
                ),
                "{character}"
            );
        }
        assert_eq!(list_open(&db, user_id).unwrap()[0].name, "Ventes");
        assert!(rename(&db, user_id, notebook.id, &named("Été – 100 % (v2)")).unwrap());
        assert_eq!(list_open(&db, user_id).unwrap()[0].name, "Été – 100 % (v2)");
    }

    #[test]
    fn renames_only_an_open_notebook_of_its_user() {
        let (db, user_id) = setup();
        let notebook = create(&db, user_id, &named("Ventes")).unwrap();
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!rename(&db, other, notebook.id, &named("Achats")).unwrap());
        let editor = editors::create(&db, user_id, &NewEditor::default()).unwrap();
        assert!(!rename(&db, user_id, editor.id, &named("Achats")).unwrap());
    }

    #[test]
    fn a_draft_without_cells_is_deleted_when_closed() {
        let (db, user_id) = setup();
        let notebook = create(&db, user_id, &named("Ventes")).unwrap();
        assert!(close(&db, user_id, notebook.id).unwrap());
        assert_eq!((rows(&db, "documents"), rows(&db, "notebooks")), (0, 0));
    }

    #[test]
    fn the_purge_takes_the_closed_drafts() {
        let (db, user_id) = setup();
        create(&db, user_id, &named("Ventes")).unwrap();
        db.execute(
            "UPDATE documents SET closed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-25 hours')",
            [],
        )
        .unwrap();
        documents::purge(&db).unwrap();
        assert_eq!((rows(&db, "documents"), rows(&db, "notebooks")), (0, 0));
    }
}
