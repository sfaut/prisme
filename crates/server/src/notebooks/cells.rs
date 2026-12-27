//! Cells of a notebook (`docs/roadmaps/NOTEBOOK.md`, decisions 2, 13 and 15
//! to 18): SQL, whose result the other cells read by its name, text, in
//! Markdown or in HTML, and charts, whose text is the name of the cell whose
//! result they draw (`docs/roadmaps/ABSCISSE.md`, step 14).
//!
//! The name of a cell is that of the table of its result (decision 10): unique
//! in its notebook, case ignored, and never ended by ` (partial)`, the mark of
//! a result being received (decision 12).
//!
//! Each thing of a cell has its own route, so that a name refused loses no
//! text:
//!
//! | Method and path                                    | Role                                        |
//! |----------------------------------------------------|---------------------------------------------|
//! | `GET /api/notebooks/{id}/cells`                    | Cells of the notebook, in order.            |
//! | `POST /api/notebooks/{id}/cells`                   | Inserts a cell at a rank.                   |
//! | `PUT /api/notebooks/{id}/cells/order`              | Orders the cells as given (204).            |
//! | `DELETE /api/notebooks/{id}/cells/{cell_id}`       | Deletes a cell (204).                       |
//! | `PUT /api/notebooks/{id}/cells/{cell_id}/name`     | Renames a cell.                             |
//! | `PUT /api/notebooks/{id}/cells/{cell_id}/text`     | Saves the text of a cell (204).             |
//! | `PUT /api/notebooks/{id}/cells/{cell_id}/source`   | Changes where a SQL cell runs (204).        |
//! | `PUT /api/notebooks/{id}/cells/{cell_id}/display`  | Saves the display of a cell (204).          |

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use prisme_connectors::api::Namespace;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::display::CellDisplay;
use super::files;
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::connections::count;
use crate::default_namespace::DefaultNamespace;
use crate::documents::{
    DocumentsError, NOW, Order, check_filled_name, no_content_or_not_found, normalize_name,
};
use crate::editors;
use crate::error_detail::{ErrorDetail, Field};

/// End of the name of a result being received (decision 12), which no cell
/// can have. The page refuses it as it is typed
/// (`web/src/components/notebook/cellName.ts`).
pub(crate) const PARTIAL_SUFFIX: &str = " (partial)";

/// Longest word of a default name, in characters.
const WORD_MAX_LENGTH: usize = 20;

/// What the text of a cell is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CellKind {
    /// SQL, which runs on the source of the cell.
    Sql,
    /// Markdown.
    Markdown,
    /// HTML.
    Html,
    /// Name of the cell whose result a chart draws, empty as long as none is
    /// chosen.
    Chart,
}

impl CellKind {
    /// Key of the kind in the internal database.
    fn key(self) -> &'static str {
        match self {
            Self::Sql => "sql",
            Self::Markdown => "markdown",
            Self::Html => "html",
            Self::Chart => "chart",
        }
    }

    /// Kind of the key `key`; the table holds no other than those of `key`.
    fn from_key(key: &str) -> Self {
        match key {
            "sql" => Self::Sql,
            "markdown" => Self::Markdown,
            "chart" => Self::Chart,
            _ => Self::Html,
        }
    }
}

/// Where a SQL cell runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum CellSource {
    /// On a connection.
    Connection {
        /// Connection, `null` as long as none is chosen.
        connection_id: Option<i64>,
        /// Database and schema of the run, empty for those of the connection.
        namespace: Namespace,
    },
    /// On the results of the other cells of the notebook.
    Notebook,
}

/// Cell, as the interface receives it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct NotebookCell {
    /// Id of the cell.
    pub id: i64,
    /// What its text is.
    pub kind: CellKind,
    /// Name, unique in the notebook.
    pub name: String,
    /// Text.
    pub text: String,
    /// Where it runs; `null` for a cell that is not SQL.
    pub source: Option<CellSource>,
    /// Its display, `null` as long as none was saved.
    pub display: Option<CellDisplay>,
}

/// Cell to insert.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct NewCell {
    /// What its text is.
    pub kind: CellKind,
    /// Rank it takes, those after it moving down.
    pub position: u32,
    /// Word of its default name, before its id, in the language of the
    /// interface: `cellule_`.
    pub word: String,
    /// Where it runs, for a SQL cell; `null` for a text cell.
    pub source: Option<CellSource>,
}

/// Name of a cell.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct CellName {
    /// Name, with its blanks cleaned.
    pub name: String,
}

/// Text of a cell.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct CellText {
    /// Whole text.
    pub text: String,
}

/// Is `id` an open notebook of the user?
pub(crate) fn is_open(db: &Connection, user_id: i64, id: i64) -> Result<bool, DocumentsError> {
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM notebooks JOIN documents USING (id)
                        WHERE id = ?1 AND user_id = ?2 AND closed_at = '')",
        params![id, user_id],
        |row| row.get(0),
    )?)
}

/// Is `cell_id` a cell of the open notebook `id` of the user?
pub(crate) fn is_cell(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
) -> Result<bool, DocumentsError> {
    let held: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM notebook_cells WHERE id = ?1 AND notebook_id = ?2)",
        params![cell_id, id],
        |row| row.get(0),
    )?;
    Ok(held && is_open(db, user_id, id)?)
}

/// Notes the change of the notebook `id`.
fn touch(db: &Connection, id: i64) -> Result<(), DocumentsError> {
    db.execute(
        &format!("UPDATE documents SET updated_at = {NOW} WHERE id = ?1"),
        params![id],
    )?;
    Ok(())
}

/// Database and schema chosen by the SQL cell `cell_id` of the user, empty
/// for those of its connection.
pub(crate) fn namespace_of(
    db: &Connection,
    user_id: i64,
    cell_id: i64,
) -> Result<Namespace, DocumentsError> {
    let kept = db
        .query_row(
            "SELECT sql_cells.database_name, sql_cells.schema_name
             FROM notebook_sql_cells AS sql_cells
             JOIN notebook_cells AS cells USING (id)
             JOIN documents ON documents.id = cells.notebook_id
             WHERE cells.id = ?1 AND user_id = ?2",
            params![cell_id, user_id],
            |row| {
                Ok(DefaultNamespace {
                    database_name: row.get(0)?,
                    schema_name: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(kept.unwrap_or_default().into_namespace())
}

/// Cells of the notebook `id`, in order.
fn cells_of(db: &Connection, id: i64) -> Result<Vec<NotebookCell>, DocumentsError> {
    let rows = db
        .prepare(
            "SELECT id, kind, name, text, display, source, connection_id,
                    ifnull(database_name, ''), ifnull(schema_name, '')
             FROM notebook_cells LEFT JOIN notebook_sql_cells USING (id)
             WHERE notebook_id = ?1 ORDER BY position, id",
        )?
        .query_map(params![id], |row| {
            let source: Option<String> = row.get(5)?;
            let connection_id = row.get(6)?;
            let namespace = DefaultNamespace {
                database_name: row.get(7)?,
                schema_name: row.get(8)?,
            };
            Ok((
                NotebookCell {
                    id: row.get(0)?,
                    kind: CellKind::from_key(&row.get::<_, String>(1)?),
                    name: row.get(2)?,
                    text: row.get(3)?,
                    source: source.map(|source| match source.as_str() {
                        "notebook" => CellSource::Notebook,
                        _ => CellSource::Connection {
                            connection_id,
                            namespace: namespace.into_namespace(),
                        },
                    }),
                    display: None,
                },
                row.get::<_, String>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(cell, display)| {
            Ok(NotebookCell {
                display: (!display.is_empty())
                    .then(|| serde_json::from_str(&display))
                    .transpose()?,
                ..cell
            })
        })
        .collect()
}

/// Cells of the open notebook `id`, in order; `None` if it does not exist or
/// belongs to another user.
pub(crate) fn list(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Option<Vec<NotebookCell>>, DocumentsError> {
    if !is_open(db, user_id, id)? {
        return Ok(None);
    }
    Ok(Some(cells_of(db, id)?))
}

/// Has the notebook `id` a cell whose text is not blank?
pub(crate) fn has_text(db: &Connection, id: i64) -> Result<bool, DocumentsError> {
    let mut statement = db.prepare("SELECT text FROM notebook_cells WHERE notebook_id = ?1")?;
    let mut rows = statement.query(params![id])?;
    while let Some(row) = rows.next()? {
        if !editors::is_blank(&row.get::<_, String>(0)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Is the name `name` taken by a cell of the notebook `id` other than
/// `except`, case ignored?
fn is_taken(db: &Connection, id: i64, name: &str, except: i64) -> Result<bool, DocumentsError> {
    let wanted = name.to_lowercase();
    let names = db
        .prepare("SELECT name FROM notebook_cells WHERE notebook_id = ?1 AND id != ?2")?
        .query_map(params![id, except], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(names.iter().any(|taken| taken.to_lowercase() == wanted))
}

/// Name of the cell `cell_id` of the notebook `id`, cleaned and checked.
fn cell_name(db: &Connection, id: i64, cell_id: i64, name: &str) -> Result<String, DocumentsError> {
    let name = normalize_name(name);
    check_filled_name(&name)?;
    if name.to_lowercase().ends_with(PARTIAL_SUFFIX) {
        return Err(DocumentsError::Invalid(ErrorDetail::CellNameReserved {
            suffix: PARTIAL_SUFFIX.trim().to_string(),
        }));
    }
    if is_taken(db, id, &name, cell_id)? {
        return Err(DocumentsError::Invalid(ErrorDetail::DuplicateCellName {
            name,
        }));
    }
    Ok(name)
}

/// Default name of the cell `cell_id`: the word given by the page, then its
/// id; followed by a number when the user already gave this name.
fn default_name(
    db: &Connection,
    id: i64,
    cell_id: i64,
    word: &str,
) -> Result<String, DocumentsError> {
    let length = word.chars().count();
    if !(1..=WORD_MAX_LENGTH).contains(&length)
        || !word.chars().all(|c| c.is_ascii_lowercase() || c == '_')
    {
        return Err(DocumentsError::Invalid(ErrorDetail::FieldLength {
            field: Field::Name,
            min: 1,
            max: count(WORD_MAX_LENGTH),
            length: count(length),
        }));
    }
    let first = format!("{word}{cell_id}");
    let mut name = first.clone();
    let mut number = 2;
    while is_taken(db, id, &name, cell_id)? {
        name = format!("{first}_{number}");
        number += 1;
    }
    Ok(name)
}

/// Is `source` one the user can choose: the notebook, no connection yet, or
/// one of their connections?
fn is_reachable(
    db: &Connection,
    user_id: i64,
    source: &CellSource,
) -> Result<bool, DocumentsError> {
    let CellSource::Connection {
        connection_id: Some(connection_id),
        ..
    } = source
    else {
        return Ok(true);
    };
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM connections WHERE id = ?1 AND user_id = ?2)",
        params![connection_id, user_id],
        |row| row.get(0),
    )?)
}

/// Writes the source of the SQL cell `cell_id`, new or not.
fn write_source(db: &Connection, cell_id: i64, source: &CellSource) -> Result<(), DocumentsError> {
    let (key, connection_id, kept) = match source {
        CellSource::Notebook => ("notebook", None, DefaultNamespace::default()),
        CellSource::Connection {
            connection_id,
            namespace,
        } => (
            "connection",
            *connection_id,
            editors::default_namespace(db, *connection_id, namespace)?,
        ),
    };
    db.execute(
        "INSERT INTO notebook_sql_cells (id, source, connection_id, database_name, schema_name)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET source = excluded.source,
             connection_id = excluded.connection_id, database_name = excluded.database_name,
             schema_name = excluded.schema_name",
        params![
            cell_id,
            key,
            connection_id,
            kept.database_name,
            kept.schema_name
        ],
    )?;
    Ok(())
}

/// Inserts a cell in the open notebook `id` and returns it. A SQL cell given
/// no source has no connection yet. `None` if the notebook or the connection
/// does not exist or belongs to another user.
pub(crate) fn insert(
    db: &Connection,
    user_id: i64,
    id: i64,
    new: &NewCell,
) -> Result<Option<NotebookCell>, DocumentsError> {
    let source = (new.kind == CellKind::Sql).then(|| {
        new.source.clone().unwrap_or(CellSource::Connection {
            connection_id: None,
            namespace: Namespace::default(),
        })
    });
    if !is_open(db, user_id, id)? {
        return Ok(None);
    }
    if let Some(source) = &source
        && !is_reachable(db, user_id, source)?
    {
        return Ok(None);
    }
    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        "UPDATE notebook_cells SET position = position + 1
         WHERE notebook_id = ?1 AND position >= ?2",
        params![id, new.position],
    )?;
    // The default name holds the id, known once the row is written: a name no
    // other cell can have stands in until then.
    transaction.execute(
        "INSERT INTO notebook_cells (notebook_id, position, kind, name) VALUES (?1, ?2, ?3, ?4)",
        params![id, new.position, new.kind.key(), PARTIAL_SUFFIX],
    )?;
    let cell_id = transaction.last_insert_rowid();
    let name = default_name(&transaction, id, cell_id, &new.word)?;
    transaction.execute(
        "UPDATE notebook_cells SET name = ?2 WHERE id = ?1",
        params![cell_id, name],
    )?;
    if let Some(source) = &source {
        write_source(&transaction, cell_id, source)?;
    }
    touch(&transaction, id)?;
    transaction.commit()?;
    Ok(cells_of(db, id)?
        .into_iter()
        .find(|cell| cell.id == cell_id))
}

/// Orders the cells of the open notebook `id` as given. Returns `false` if it
/// does not exist or belongs to another user.
pub(crate) fn reorder(
    db: &Connection,
    user_id: i64,
    id: i64,
    order: &Order,
) -> Result<bool, DocumentsError> {
    if !is_open(db, user_id, id)? {
        return Ok(false);
    }
    let transaction = db.unchecked_transaction()?;
    for (position, cell_id) in (0_i64..).zip(&order.ids) {
        transaction.execute(
            "UPDATE notebook_cells SET position = ?3 WHERE id = ?1 AND notebook_id = ?2",
            params![cell_id, id, position],
        )?;
    }
    touch(&transaction, id)?;
    transaction.commit()?;
    Ok(true)
}

/// Deletes the cell `cell_id` of the open notebook `id`. Returns `false` if it
/// does not exist or belongs to another user.
pub(crate) fn delete_cell(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
) -> Result<bool, DocumentsError> {
    if !is_cell(db, user_id, id, cell_id)? {
        return Ok(false);
    }
    db.execute("DELETE FROM notebook_cells WHERE id = ?1", params![cell_id])?;
    touch(db, id)?;
    Ok(true)
}

/// Gives the charts of the notebook `id` that draw the cell named `former` its
/// new name, case ignored: their text is no writing of the user, which a
/// rename leaves as it is.
fn follow_name(db: &Connection, id: i64, former: &str, name: &str) -> Result<(), DocumentsError> {
    let charts = db
        .prepare("SELECT id, text FROM notebook_cells WHERE notebook_id = ?1 AND kind = 'chart'")?
        .query_map(params![id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<(i64, String)>, _>>()?;
    for (chart, drawn) in charts {
        if drawn.to_lowercase() == former.to_lowercase() {
            db.execute(
                "UPDATE notebook_cells SET text = ?2 WHERE id = ?1",
                params![chart, name],
            )?;
        }
    }
    Ok(())
}

/// Renames the cell `cell_id` of the open notebook `id`, which the charts that
/// draw it follow, and returns its name as cleaned; `None` if it does not exist or belongs to another user.
pub(crate) fn rename(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
    name: &str,
) -> Result<Option<String>, DocumentsError> {
    if !is_cell(db, user_id, id, cell_id)? {
        return Ok(None);
    }
    let name = cell_name(db, id, cell_id, name)?;
    let transaction = db.unchecked_transaction()?;
    let former: String = transaction.query_row(
        "SELECT name FROM notebook_cells WHERE id = ?1",
        params![cell_id],
        |row| row.get(0),
    )?;
    transaction.execute(
        "UPDATE notebook_cells SET name = ?2 WHERE id = ?1",
        params![cell_id, name],
    )?;
    follow_name(&transaction, id, &former, &name)?;
    touch(&transaction, id)?;
    transaction.commit()?;
    Ok(Some(name))
}

/// Saves the text of the cell `cell_id` of the open notebook `id`; the same
/// text again changes nothing, its date included. Returns `false` if the cell
/// does not exist or belongs to another user.
pub(crate) fn save_text(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
    text: &str,
) -> Result<bool, DocumentsError> {
    editors::check_text_size(db, user_id, text)?;
    if !is_cell(db, user_id, id, cell_id)? {
        return Ok(false);
    }
    let changed = db.execute(
        &format!(
            "UPDATE notebook_cells SET text = ?2, text_changed_at = {NOW}
             WHERE id = ?1 AND text != ?2"
        ),
        params![cell_id, text],
    )?;
    if changed == 1 {
        touch(db, id)?;
    }
    Ok(true)
}

/// Changes where the SQL cell `cell_id` of the open notebook `id` runs.
/// Returns `false` if the cell or the connection does not exist or belongs to
/// another user, or if it is a text cell.
pub(crate) fn change_source(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
    source: &CellSource,
) -> Result<bool, DocumentsError> {
    let is_sql = db
        .query_row(
            "SELECT 1 FROM notebook_sql_cells WHERE id = ?1",
            params![cell_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !is_sql || !is_cell(db, user_id, id, cell_id)? || !is_reachable(db, user_id, source)? {
        return Ok(false);
    }
    write_source(db, cell_id, source)?;
    touch(db, id)?;
    Ok(true)
}

/// Saves the display of the cell `cell_id` of the open notebook `id`. Returns
/// `false` if it does not exist or belongs to another user.
pub(crate) fn save_display(
    db: &Connection,
    user_id: i64,
    id: i64,
    cell_id: i64,
    display: &CellDisplay,
) -> Result<bool, DocumentsError> {
    if !display.chart.is_valid() {
        return Err(DocumentsError::Invalid(ErrorDetail::InvalidCharts));
    }
    if !is_cell(db, user_id, id, cell_id)? {
        return Ok(false);
    }
    db.execute(
        "UPDATE notebook_cells SET display = ?2 WHERE id = ?1",
        params![cell_id, serde_json::to_string(display)?],
    )?;
    Ok(true)
}

/// Routes of the cells.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/notebooks/{id}/cells", get(list_cells).post(add_cell))
        .route("/api/notebooks/{id}/cells/order", put(reorder_cells))
        .route("/api/notebooks/{id}/cells/{cell_id}", delete(remove_cell))
        .route("/api/notebooks/{id}/cells/{cell_id}/name", put(rename_cell))
        .route(
            "/api/notebooks/{id}/cells/{cell_id}/text",
            put(update_text).layer(DefaultBodyLimit::max(editors::UPDATE_BODY_MAX_BYTES)),
        )
        .route(
            "/api/notebooks/{id}/cells/{cell_id}/source",
            put(update_source),
        )
        .route(
            "/api/notebooks/{id}/cells/{cell_id}/display",
            put(update_display),
        )
}

/// `GET /api/notebooks/{id}/cells`: cells of the notebook, in order.
async fn list_cells(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Vec<NotebookCell>>, ApiError> {
    let cells = state.with_db(move |db, _| list(db, user.id, id)).await?;
    cells.map(Json).ok_or(ApiError::NotFound)
}

/// `POST /api/notebooks/{id}/cells`: inserts a cell.
async fn add_cell(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(new): Json<NewCell>,
) -> Result<(StatusCode, Json<NotebookCell>), ApiError> {
    let cell = state
        .with_db(move |db, _| insert(db, user.id, id, &new))
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(cell)))
}

/// `PUT /api/notebooks/{id}/cells/order`: orders the cells.
async fn reorder_cells(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(order): Json<Order>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| reorder(db, user.id, id, &order))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/notebooks/{id}/cells/{cell_id}`: deletes a cell.
async fn remove_cell(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| delete_cell(db, user.id, id, cell_id))
        .await?;
    if found {
        files::agree(&state, id).await;
    }
    no_content_or_not_found(found)
}

/// `PUT /api/notebooks/{id}/cells/{cell_id}/name`: renames a cell, and gives
/// its name back as cleaned.
async fn rename_cell(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
    Json(input): Json<CellName>,
) -> Result<Json<CellName>, ApiError> {
    let name = state
        .with_db(move |db, _| rename(db, user.id, id, cell_id, &input.name))
        .await?
        .ok_or(ApiError::NotFound)?;
    files::agree(&state, id).await;
    Ok(Json(CellName { name }))
}

/// `PUT /api/notebooks/{id}/cells/{cell_id}/text`: saves the text of a cell.
async fn update_text(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
    Json(input): Json<CellText>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| save_text(db, user.id, id, cell_id, &input.text))
        .await?;
    no_content_or_not_found(found)
}

/// `PUT /api/notebooks/{id}/cells/{cell_id}/source`: changes where a SQL cell
/// runs.
async fn update_source(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
    Json(source): Json<CellSource>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| change_source(db, user.id, id, cell_id, &source))
        .await?;
    no_content_or_not_found(found)
}

/// `PUT /api/notebooks/{id}/cells/{cell_id}/display`: saves the display of a
/// cell.
async fn update_display(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, cell_id)): Path<(i64, i64)>,
    Json(display): Json<CellDisplay>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| save_display(db, user.id, id, cell_id, &display))
        .await?;
    no_content_or_not_found(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connections::{self, ConnectionsError};
    use crate::documents::close;
    use crate::notebooks::display::CellView;
    use crate::notebooks::{NotebookInput, create};
    use crate::result_chart::ResultChart;
    use crate::store;

    /// Test database with one user and one open notebook.
    fn setup() -> (Connection, i64, i64) {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let input = NotebookInput {
            name: "Ventes".to_string(),
        };
        let notebook = create(&db, user_id, &input).unwrap();
        (db, user_id, notebook.id)
    }

    /// Cell of the kind `kind` to insert at the rank `position`.
    fn new_cell(kind: CellKind, position: u32) -> NewCell {
        NewCell {
            kind,
            position,
            word: "cellule_".to_string(),
            source: None,
        }
    }

    /// Names of the cells of the notebook, in order.
    fn names(db: &Connection, id: i64) -> Vec<String> {
        cells_of(db, id)
            .unwrap()
            .into_iter()
            .map(|cell| cell.name)
            .collect()
    }

    /// Connection `id` of the user, without its settings.
    fn connection(db: &Connection, user_id: i64, id: i64) {
        db.execute(
            "INSERT INTO connections (id, user_id, name, engine) VALUES (?1, ?2, ?3, 'mysql')",
            params![id, user_id, format!("boutique {id}")],
        )
        .unwrap();
    }

    #[test]
    fn inserts_orders_and_deletes_the_cells() {
        let (db, user_id, id) = setup();
        for (kind, position) in [
            (CellKind::Sql, 0),
            (CellKind::Markdown, 0),
            (CellKind::Html, 1),
        ] {
            insert(&db, user_id, id, &new_cell(kind, position))
                .unwrap()
                .unwrap();
        }
        assert_eq!(names(&db, id), ["cellule_2", "cellule_3", "cellule_1"]);
        let cells = cells_of(&db, id).unwrap();
        assert_eq!(cells[0].source, None);
        assert_eq!(
            cells[2].source,
            Some(CellSource::Connection {
                connection_id: None,
                namespace: Namespace::default()
            })
        );

        let order = Order { ids: vec![1, 2, 3] };
        assert!(reorder(&db, user_id, id, &order).unwrap());
        assert!(delete_cell(&db, user_id, id, 2).unwrap());
        assert!(!delete_cell(&db, user_id, id, 2).unwrap());
        assert_eq!(names(&db, id), ["cellule_1", "cellule_3"]);

        // The number of a deleted cell is never given again.
        delete_cell(&db, user_id, id, 3).unwrap();
        let cell = insert(&db, user_id, id, &new_cell(CellKind::Sql, 1)).unwrap();
        assert_eq!(cell.unwrap().name, "cellule_4");
    }

    #[test]
    fn a_name_is_unique_whatever_its_case_and_never_that_of_a_partial_result() {
        let (db, user_id, id) = setup();
        for _ in 0..2 {
            insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        }
        let renamed = |cell_id, name: &str| rename(&db, user_id, id, cell_id, name);
        assert_eq!(renamed(1, "  Été  2026 ").unwrap().unwrap(), "Été 2026");
        assert!(matches!(
            renamed(2, "éTÉ 2026"),
            Err(DocumentsError::Invalid(ErrorDetail::DuplicateCellName { name })) if name == "éTÉ 2026"
        ));
        // Its own name, in another case, is free.
        assert!(renamed(1, "été 2026").unwrap().is_some());
        assert!(matches!(
            renamed(2, "clients (Partial)"),
            Err(DocumentsError::Invalid(
                ErrorDetail::CellNameReserved { .. }
            ))
        ));
        assert!(matches!(
            renamed(2, " \t"),
            Err(DocumentsError::Invalid(ErrorDetail::FieldLength { .. }))
        ));
        // A default name already taken gets a number.
        renamed(1, "cellule_3").unwrap();
        let cell = insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        assert_eq!(cell.unwrap().name, "cellule_3_2");
        // The word of the default name comes from the page: letters only.
        let mut odd = new_cell(CellKind::Sql, 0);
        odd.word = "x'; --".to_string();
        assert!(insert(&db, user_id, id, &odd).is_err());
    }

    #[test]
    fn a_text_saved_again_keeps_its_date() {
        let (db, user_id, id) = setup();
        insert(&db, user_id, id, &new_cell(CellKind::Markdown, 0)).unwrap();
        db.execute("UPDATE notebook_cells SET text_changed_at = 'before'", [])
            .unwrap();
        let date = || -> String {
            db.query_row("SELECT text_changed_at FROM notebook_cells", [], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert!(save_text(&db, user_id, id, 1, "").unwrap());
        assert_eq!(date(), "before");
        assert!(save_text(&db, user_id, id, 1, "# Ventes").unwrap());
        assert_ne!(date(), "before");
    }

    #[test]
    fn a_sql_cell_runs_on_a_connection_or_on_the_notebook() {
        let (db, user_id, id) = setup();
        connection(&db, user_id, 7);
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        connection(&db, other, 8);
        insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        insert(&db, user_id, id, &new_cell(CellKind::Html, 1)).unwrap();
        let on = |connection_id, names: &[&str]| CellSource::Connection {
            connection_id: Some(connection_id),
            namespace: Namespace(names.iter().map(ToString::to_string).collect()),
        };
        let source = |index: usize| cells_of(&db, id).unwrap()[index].source.clone();

        assert!(change_source(&db, user_id, id, 1, &on(7, &["shop"])).unwrap());
        assert_eq!(source(0), Some(on(7, &["shop"])));
        assert!(!change_source(&db, user_id, id, 1, &on(8, &[])).unwrap());
        assert!(!change_source(&db, user_id, id, 2, &on(7, &[])).unwrap());

        // The connection is in use: the message names the notebook, once.
        insert(
            &db,
            user_id,
            id,
            &NewCell {
                source: Some(on(7, &[])),
                ..new_cell(CellKind::Sql, 0)
            },
        )
        .unwrap();
        assert!(matches!(
            connections::delete(&db, user_id, 7),
            Err(ConnectionsError::InUse(documents)) if documents == ["Ventes"]
        ));

        assert!(change_source(&db, user_id, id, 1, &CellSource::Notebook).unwrap());
        assert_eq!(source(1), Some(CellSource::Notebook));
        delete_cell(&db, user_id, id, 3).unwrap();
        assert!(connections::delete(&db, user_id, 7).unwrap());
    }

    #[test]
    fn keeps_the_display_of_a_cell() {
        let (db, user_id, id) = setup();
        insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        let display = CellDisplay {
            folded: true,
            view: CellView::Result,
            sql_height: None,
            grid_height: Some(320.5),
            grid: None,
            chart: ResultChart::default(),
        };
        assert!(save_display(&db, user_id, id, 1, &display).unwrap());
        assert_eq!(cells_of(&db, id).unwrap()[0].display, Some(display.clone()));

        let color = ("France".to_string(), "red".to_string());
        let chart = ResultChart {
            colors: [color].into(),
            ..ResultChart::default()
        };
        assert!(matches!(
            save_display(&db, user_id, id, 1, &CellDisplay { chart, ..display }),
            Err(DocumentsError::Invalid(ErrorDetail::InvalidCharts))
        ));
    }

    #[test]
    fn the_charts_of_a_cell_follow_its_name() {
        let (db, user_id, id) = setup();
        insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        for text in ["CELLULE_1", "autre"] {
            let chart = insert(&db, user_id, id, &new_cell(CellKind::Chart, 1)).unwrap();
            let chart = chart.unwrap();
            assert_eq!(chart.source, None);
            save_text(&db, user_id, id, chart.id, text).unwrap();
        }
        rename(&db, user_id, id, 1, "ventes").unwrap();
        let texts: Vec<_> = cells_of(&db, id)
            .unwrap()
            .into_iter()
            .map(|cell| cell.text)
            .collect();
        assert_eq!(texts, ["", "autre", "ventes"]);
    }

    #[test]
    fn a_notebook_of_another_user_shows_and_changes_nothing() {
        let (db, user_id, id) = setup();
        insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(list(&db, other, id).unwrap().is_none());
        assert!(
            insert(&db, other, id, &new_cell(CellKind::Sql, 0))
                .unwrap()
                .is_none()
        );
        assert!(rename(&db, other, id, 1, "x").unwrap().is_none());
        assert!(!save_text(&db, other, id, 1, "x").unwrap());
        assert!(!change_source(&db, other, id, 1, &CellSource::Notebook).unwrap());
        assert!(!delete_cell(&db, other, id, 1).unwrap());
        assert_eq!(names(&db, id), ["cellule_1"]);
    }

    #[test]
    fn a_draft_closed_is_kept_as_soon_as_a_cell_has_a_text() {
        let (db, user_id, id) = setup();
        insert(&db, user_id, id, &new_cell(CellKind::Sql, 0)).unwrap();
        save_text(&db, user_id, id, 1, "SELECT 1").unwrap();
        close(&db, user_id, id).unwrap();
        crate::documents::reopen(&db, user_id, id).unwrap();
        assert_eq!(names(&db, id), ["cellule_1"]);
        save_text(&db, user_id, id, 1, " \n").unwrap();
        close(&db, user_id, id).unwrap();
        assert!(!crate::documents::reopen(&db, user_id, id).unwrap());
        assert_eq!(names(&db, id), Vec::<String>::new());
    }
}
