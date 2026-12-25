//! SQL editors of the user (tabs at the top of the screen) and their result
//! tabs, saved in the internal database: everything survives a page reload or
//! the browser being closed.
//!
//! Each editor has its text, its connection and its own query session
//! (`GET /api/editors/{id}/session`). The results are saved by the server
//! itself as the run goes (`recorder.rs`): the browser never sends them back.
//! Their rows are saved in chunks (`result_chunks`), which the page reads
//! one by one: neither a value of the internal database nor an answer holds
//! the rows of a whole result, whatever its size. Its display (panels,
//! object navigator) is saved with it (`editor_display.rs`). Closing an editor marks
//! it as closed (`closed_at`), with everything it holds. A draft, an editor
//! never saved in the library (`library.rs`), stays reopenable for the days
//! set in the preferences of the user (1 by default), then it is purged; a
//! draft closed with a blank text is deleted at once, results included. A
//! saved editor is kept, closed, in the library.
//!
//! Routes:
//!
//! | Method and path                          | Role                                                    |
//! |------------------------------------------|---------------------------------------------------------|
//! | `GET /api/editors`                       | Open editors, in order.                                 |
//! | `POST /api/editors`                      | Creates an empty editor, after the others.              |
//! | `PUT /api/editors/{id}`                  | Changes the name, the text or the connection (204).     |
//! | `PUT /api/editors/{id}/display`          | Saves the display of the editor (204).                  |
//! | `DELETE /api/editors/{id}`               | Closes the editor, reopenable unless blank (204).       |
//! | `PUT /api/editors/order`                 | Orders the open editors as given (204).                 |
//! | `POST /api/editors/{id}/reopen`          | Reopens a closed editor (204).                          |
//! | `GET /api/editors/{id}/results`          | Result tabs of the editor, with their number of chunks. |
//! | `PUT /api/editors/{id}/results/order`    | Orders the result tabs as given (204).                  |
//! | `PUT /api/results/{id}`                  | Renames or pins a result tab (204).                     |
//! | `GET /api/results/{id}/chunks/{position}`| A chunk of the rows of a result tab, as saved.          |
//! | `PUT /api/results/{id}/pivot`            | Saves the configuration of the Pivoteur of a tab (204). |
//! | `PUT /api/results/{id}/grid`             | Saves the display of the grid of a tab (204).           |
//! | `DELETE /api/results/{id}`               | Deletes a result tab and its rows (204).                |

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use prisme_connectors::api::{Engine, Namespace};
use prisme_connectors::columns::ColumnTypeInfo;
use prisme_connectors::flavor::Flavor;
use prisme_connectors::outcome::StatementOutcome;
use prisme_dialects::refresh::{RefreshRefusal, refresh_refusal};
use prisme_dialects::verb::StatementVerb;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::connections::count;
use crate::default_namespace::DefaultNamespace;
use crate::editor_display::EditorDisplay;
use crate::error_detail::{ErrorDetail, Field};
use crate::grid_display::GridDisplay;
use crate::query_session::LimitReport;
use crate::settings::{EDITOR_MAX_MEGABYTES, MEGABYTE};
use crate::tab_pivot::{ReplacedTab, TabPivot, carry_over};

/// Maximum length of the name of an editor or a result tab, in characters.
const NAME_MAX_LENGTH: usize = 100;

/// Name of an editor that has neither a name given by its user nor a connection.
const DEFAULT_NAME: &str = "Nouvel éditeur";

/// Largest body of `PUT /api/editors/{id}`, in bytes: the largest text of
/// the settings (`EDITOR_MAX_MEGABYTES`), twice for its escaping in JSON
/// (`"`, the backslash and the line ends take two bytes), plus 1 MB for the
/// rest: 101 MB. The default limit of axum, 2,097,152 bytes, refused a text
/// of about 1.9 MB. The setting of the user is checked on the text itself
/// (`check_text_size`).
const UPDATE_BODY_MAX_BYTES: usize = (2 * (*EDITOR_MAX_MEGABYTES.end() as usize) + 1) * MEGABYTE;

/// Current instant, in the format of the internal database's date columns.
pub(crate) const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Errors managing editors.
#[derive(Debug, thiserror::Error)]
pub(crate) enum EditorsError {
    /// Invalid input: the message says which field and why.
    #[error("{0}")]
    Invalid(ErrorDetail),

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Unreadable saved result.
    #[error("unreadable saved result: {0}")]
    Json(#[from] serde_json::Error),
}

/// Open editor, as the interface receives it.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct Editor {
    /// Id of the editor.
    pub id: i64,
    /// Name of the editor: never empty (`normalize_name`).
    pub name: String,
    /// Connection of the editor, absent as long as none is chosen.
    pub connection_id: Option<i64>,
    /// SQL text of the editor.
    pub sql: String,
    /// Its display, absent as long as none was saved.
    pub display: Option<EditorDisplay>,
    /// Saved in the library: kept when closed. `false` for a draft.
    pub saved: bool,
}

/// Saved result tab.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct ResultTab {
    /// Id of the tab.
    pub id: i64,
    /// Number of the query in its batch.
    pub query: u32,
    /// Number of the tab in its default label ("Résultat No 3"), from 1.
    pub ordinal: u32,
    /// Text of the query.
    pub sql: String,
    /// Name given by the user, empty string for the default label.
    pub name: String,
    /// Pinned tab: it stays when the queries are run again.
    pub pinned: bool,
    /// Configuration of the Pivoteur of the tab.
    pub pivot: TabPivot,
    /// Display of its grid, absent as long as none was saved.
    pub grid: Option<GridDisplay>,
    /// State of the result.
    pub result: SavedResult,
    /// Number of chunks of its saved rows, read one by one
    /// (`GET /api/results/{id}/chunks/{position}`).
    pub chunks: u32,
    /// Why the tab cannot run its query again (refresh), `null` when it can:
    /// its text read in the dialect of the flavor last detected on the
    /// connection of the editor. Without a flavor detected, `null`: the
    /// session checks a refresh again before it runs.
    pub refresh_refusal: Option<RefreshRefusal>,
}

/// Columns of a result and what comes with them (`columns` message).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct SavedColumns {
    /// Names of the columns.
    pub columns: Vec<String>,
    /// For each column, are its values right-aligned?
    pub right_aligned: Vec<bool>,
    /// Type of each column; empty for a result saved before columns were
    /// typed.
    #[serde(default)]
    pub types: Vec<ColumnTypeInfo>,
    /// Text actually run.
    pub sql: String,
    /// Handling of the row limit.
    pub limit: LimitReport,
    /// Maximum number of rows, `null` if unknown.
    pub expected_rows: Option<u64>,
    /// Execution time measured by the server, in microseconds.
    pub execution_us: u64,
    /// End of the execution, in milliseconds since the Unix epoch; 0 for a
    /// result saved before it was recorded.
    #[serde(default)]
    pub executed_at: u64,
}

/// Saved state of a result, filled as the session's messages arrive.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub(crate) struct SavedResult {
    /// Has the query started?
    pub started: bool,
    /// Has the query ended, successfully or not?
    pub done: bool,
    /// Failure message, in English, absent if the query succeeded or is still running.
    pub error: Option<String>,
    /// What went wrong, for the interface to tell the user; absent for a
    /// result saved before the details existed, whose `error` is shown as is.
    pub error_detail: Option<ErrorDetail>,
    /// Columns, absent as long as they are not received (or without a result).
    pub columns: Option<SavedColumns>,
    /// Number of rows received.
    pub row_count: usize,
    /// Was the result truncated by the limit?
    pub truncated: bool,
    /// What the statement does to the data, from its AST.
    pub verb: StatementVerb,
    /// What the statement did, as its engine reports it.
    pub outcome: StatementOutcome,
    /// Transfer time of the rows, measured by the server, in microseconds.
    pub transfer_us: u64,
    /// Size of the result's messages, in bytes.
    pub bytes: u64,
}

/// Change of an editor: name, text and connection, all sent.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct EditorUpdate {
    /// Name, with its blanks cleaned by `normalize_name`; empty or blank, the name of the connection.
    pub name: String,
    /// SQL text.
    pub sql: String,
    /// Connection, absent for none.
    pub connection_id: Option<i64>,
}

/// Change of a result tab.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct ResultTabUpdate {
    /// Name, empty string for the default label.
    pub name: String,
    /// Pinned tab?
    pub pinned: bool,
}

/// New order of a list: ids in display order.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct Order {
    /// Ids, from first to last.
    pub ids: Vec<i64>,
}

/// Creation of an editor.
#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub(crate) struct NewEditor {
    /// Initial connection, absent for none.
    #[ts(optional)]
    pub connection_id: Option<i64>,
    /// Namespace its first session opens on (`USE`), empty for that of the
    /// connection; ignored without a connection.
    pub namespace: Namespace,
}

/// Checks the length of a name.
pub(crate) fn check_name(name: &str) -> Result<(), EditorsError> {
    let length = name.chars().count();
    if length > NAME_MAX_LENGTH {
        return Err(EditorsError::Invalid(ErrorDetail::FieldLength {
            field: Field::Name,
            min: 0,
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

/// Name given to an editor that has none: the name of its connection, or
/// `DEFAULT_NAME` without a connection (or with one of another user).
pub(crate) fn default_name(
    db: &Connection,
    user_id: i64,
    connection_id: Option<i64>,
) -> Result<String, EditorsError> {
    let name = db
        .query_row(
            "SELECT name FROM connections WHERE id = ?1 AND user_id = ?2",
            params![connection_id, user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(name.unwrap_or_else(|| DEFAULT_NAME.to_string()))
}

/// Deletes the drafts closed for longer than the retention of their user
/// (`closed_editors_retention_days`), all users together, with their result
/// tabs: a saved editor is kept. Returns their number.
pub(crate) fn purge(db: &Connection) -> Result<usize, EditorsError> {
    Ok(db.execute(
        "DELETE FROM documents WHERE closed_at != '' AND saved_at = ''
         AND closed_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || (
             SELECT closed_editors_retention_days FROM users WHERE users.id = documents.user_id
         ) || ' days')",
        [],
    )?)
}

/// Open editors of the user, in order (without their result tabs, read
/// editor by editor: `results_of`).
pub(crate) fn list_open(db: &Connection, user_id: i64) -> Result<Vec<Editor>, EditorsError> {
    purge(db)?;
    let mut statement = db.prepare(
        "SELECT id, name, connection_id, sql, display, saved_at != ''
         FROM editors JOIN documents USING (id)
         WHERE user_id = ?1 AND closed_at = '' ORDER BY position, id",
    )?;
    let rows = statement
        .query_map(params![user_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get::<_, String>(4)?,
                row.get(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(id, name, connection_id, sql, display, saved)| {
            Ok(Editor {
                id,
                name,
                connection_id,
                sql,
                // Empty string: no display saved yet.
                display: (!display.is_empty())
                    .then(|| serde_json::from_str(&display))
                    .transpose()?,
                saved,
            })
        })
        .collect()
}

/// Result tabs of the open editor `editor_id`, if it belongs to the user;
/// `None` otherwise.
pub(crate) fn results_of(
    db: &Connection,
    user_id: i64,
    editor_id: i64,
) -> Result<Option<Vec<ResultTab>>, EditorsError> {
    if connection_of(db, user_id, editor_id)?.is_none() {
        return Ok(None);
    }
    Ok(Some(result_tabs(db, editor_id)?))
}

/// Result tabs of an editor, in display order, with the number of chunks of
/// their saved run and whether they can run their query again.
fn result_tabs(db: &Connection, editor_id: i64) -> Result<Vec<ResultTab>, EditorsError> {
    let flavor: Option<String> = db
        .query_row(
            "SELECT probes.flavor FROM editors
             JOIN connection_probes AS probes ON probes.connection_id = editors.connection_id
             WHERE editors.id = ?1",
            params![editor_id],
            |row| row.get(0),
        )
        .optional()?;
    let dialect = flavor
        .as_deref()
        .and_then(Flavor::from_key)
        .map(Flavor::dialect);
    let mut statement = db.prepare(
        "SELECT id, query, sql, name, pinned, pivot, result,
             (SELECT COUNT(*) FROM result_chunks
              WHERE tab_id = result_tabs.id AND run = result_tabs.run),
             grid, ordinal
         FROM result_tabs
         WHERE editor_id = ?1 ORDER BY position, id",
    )?;
    let rows = statement.query_map(params![editor_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, u32>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, bool>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, u32>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, u32>(9)?,
        ))
    })?;
    let mut tabs = Vec::new();
    for row in rows {
        let (id, query, sql, name, pinned, pivot, result, chunks, grid, ordinal) = row?;
        let refresh_refusal = dialect.and_then(|dialect| refresh_refusal(&sql, dialect));
        tabs.push(ResultTab {
            id,
            query,
            ordinal,
            sql,
            name,
            pinned,
            pivot: serde_json::from_str(&pivot)?,
            grid: read_grid(&grid)?,
            result: serde_json::from_str(&result)?,
            chunks,
            refresh_refusal,
        });
    }
    Ok(tabs)
}

/// Chunk `position` of the saved rows of the result tab `id`, if it belongs
/// to an editor of the user: the JSON text of its rows, as saved. `None`
/// otherwise.
pub(crate) fn saved_chunk(
    db: &Connection,
    user_id: i64,
    id: i64,
    position: u32,
) -> Result<Option<String>, EditorsError> {
    Ok(db
        .query_row(
            "SELECT result_chunks.rows FROM result_chunks
             JOIN result_tabs ON result_tabs.id = result_chunks.tab_id
                 AND result_tabs.run = result_chunks.run
             WHERE result_chunks.tab_id = ?1 AND result_chunks.position = ?3
               AND result_tabs.editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
            params![id, user_id, position],
            |row| row.get(0),
        )
        .optional()?)
}

/// Chunk `position` of the rows of run `run` of the result tab `tab_id`: the
/// JSON text of its rows, as saved. `None` if it does not exist.
pub(crate) fn chunk(
    db: &Connection,
    tab_id: i64,
    run: i64,
    position: u32,
) -> Result<Option<String>, EditorsError> {
    Ok(db
        .query_row(
            "SELECT rows FROM result_chunks WHERE tab_id = ?1 AND run = ?2 AND position = ?3",
            params![tab_id, run, position],
            |row| row.get(0),
        )
        .optional()?)
}

/// Connection of the open editor `id`, if it belongs to the user: `None` if
/// the editor does not exist, `Some(None)` if it has no connection.
pub(crate) fn connection_of(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Option<Option<i64>>, EditorsError> {
    Ok(db
        .query_row(
            "SELECT connection_id FROM editors JOIN documents USING (id)
             WHERE id = ?1 AND user_id = ?2 AND closed_at = ''",
            params![id, user_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Last current namespace saved for the open editor `id` (see
/// `save_namespace`), empty if none was, or if the editor does not exist or
/// belongs to another user: its session then opens on the namespace of the
/// connection.
pub(crate) fn namespace_of(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<Namespace, EditorsError> {
    let saved = db
        .query_row(
            "SELECT database_name, schema_name FROM editors JOIN documents USING (id)
             WHERE id = ?1 AND user_id = ?2 AND closed_at = ''",
            params![id, user_id],
            |row| {
                Ok(DefaultNamespace {
                    database_name: row.get(0)?,
                    schema_name: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(saved.unwrap_or_default().into_namespace())
}

/// Saves the current namespace of the query session of editor `id` (empty:
/// none), on which its next session opens when none is chosen.
pub(crate) fn save_namespace(
    db: &Connection,
    id: i64,
    namespace: &Namespace,
) -> Result<(), EditorsError> {
    let connection_id = db
        .query_row(
            "SELECT connection_id FROM editors WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let kept = default_namespace(db, connection_id, namespace)?;
    db.execute(
        "UPDATE editors SET database_name = ?2, schema_name = ?3 WHERE id = ?1",
        params![id, kept.database_name, kept.schema_name],
    )?;
    Ok(())
}

/// Forgets the namespace saved for editor `id` if one of its levels is
/// `name`, which no longer opens (database dropped, access withdrawn): its
/// next session opens on the namespace of the connection.
pub(crate) fn forget_namespace(db: &Connection, id: i64, name: &str) -> Result<(), EditorsError> {
    db.execute(
        "UPDATE editors SET database_name = '', schema_name = ''
         WHERE id = ?1 AND ?2 IN (database_name, schema_name)",
        params![id, name],
    )?;
    Ok(())
}

/// Database and schema of the path `namespace`, by the levels of the engine
/// of connection `connection_id`. Without a connection, the path means
/// nothing: both are empty.
fn default_namespace(
    db: &Connection,
    connection_id: Option<i64>,
    namespace: &Namespace,
) -> Result<DefaultNamespace, EditorsError> {
    let engine: Option<String> = db
        .query_row(
            "SELECT engine FROM connections WHERE id = ?1",
            params![connection_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(engine
        .as_deref()
        .and_then(Engine::from_key)
        .map(|engine| DefaultNamespace::of(namespace, engine))
        .unwrap_or_default())
}

/// Creates an empty editor after the open editors and returns it. Its name is
/// that of its connection; its session opens on the namespace chosen with the
/// connection, saved as the current one.
pub(crate) fn create(
    db: &Connection,
    user_id: i64,
    new: &NewEditor,
) -> Result<Editor, EditorsError> {
    let name = default_name(db, user_id, new.connection_id)?;
    let opening = default_namespace(db, new.connection_id, &new.namespace)?;
    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        "INSERT INTO documents (user_id, name, position)
         SELECT ?1, ?2, COALESCE(MAX(position) + 1, 0) FROM documents
         WHERE user_id = ?1 AND closed_at = ''",
        params![user_id, name],
    )?;
    let id = transaction.last_insert_rowid();
    transaction.execute(
        "INSERT INTO editors (id, connection_id, database_name, schema_name)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            new.connection_id,
            opening.database_name,
            opening.schema_name
        ],
    )?;
    transaction.commit()?;
    Ok(Editor {
        id,
        name,
        connection_id: new.connection_id,
        sql: String::new(),
        display: None,
        saved: false,
    })
}

/// Changes the open editor `id`. Its name is normalized (`normalize_name`);
/// a blank one becomes the name of its connection. Another connection forgets the database
/// saved for its session, which belonged to the previous one. Returns
/// `false` if it does not exist or belongs to another user.
///
/// # Errors
///
/// `EditorsError::Invalid` with `ErrorDetail::EditorTextTooLarge` for a text
/// larger than the setting of the user (`editor_max_megabytes`), with
/// `ErrorDetail::FieldLength` for a name too long.
pub(crate) fn update(
    db: &Connection,
    user_id: i64,
    id: i64,
    changed: &EditorUpdate,
) -> Result<bool, EditorsError> {
    check_text_size(db, user_id, &changed.sql)?;
    let mut name = normalize_name(&changed.name);
    if name.is_empty() {
        name = default_name(db, user_id, changed.connection_id)?;
    }
    check_name(&name)?;
    let transaction = db.unchecked_transaction()?;
    let updated = transaction.execute(
        "UPDATE editors SET sql = ?3, connection_id = ?4,
         database_name = CASE WHEN connection_id IS ?4 THEN database_name ELSE '' END,
         schema_name = CASE WHEN connection_id IS ?4 THEN schema_name ELSE '' END
         WHERE id = ?1
           AND id IN (SELECT id FROM documents WHERE user_id = ?2 AND closed_at = '')",
        params![id, user_id, changed.sql, changed.connection_id],
    )?;
    if updated == 0 {
        return Ok(false);
    }
    transaction.execute(
        &format!("UPDATE documents SET name = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![id, name],
    )?;
    transaction.commit()?;
    Ok(true)
}

/// Checks that the text of an editor stays within the largest text of the
/// settings of user `user_id`, in bytes of UTF-8.
fn check_text_size(db: &Connection, user_id: i64, sql: &str) -> Result<(), EditorsError> {
    let max_megabytes: u32 = db.query_row(
        "SELECT editor_max_megabytes FROM users WHERE id = ?1",
        params![user_id],
        |row| row.get(0),
    )?;
    if sql.len() > max_megabytes as usize * MEGABYTE {
        return Err(EditorsError::Invalid(ErrorDetail::EditorTextTooLarge {
            bytes: u32::try_from(sql.len()).unwrap_or(u32::MAX),
            max_megabytes,
        }));
    }
    Ok(())
}

/// Saves the display of the open editor `id`. Returns `false` if it does not
/// exist or belongs to another user.
pub(crate) fn update_display(
    db: &Connection,
    user_id: i64,
    id: i64,
    display: &EditorDisplay,
) -> Result<bool, EditorsError> {
    let updated = db.execute(
        "UPDATE editors SET display = ?3
         WHERE id = ?1
           AND id IN (SELECT id FROM documents WHERE user_id = ?2 AND closed_at = '')",
        params![id, user_id, serde_json::to_string(display)?],
    )?;
    Ok(updated == 1)
}

/// Orders the user's open editors as given.
pub(crate) fn reorder(db: &Connection, user_id: i64, order: &Order) -> Result<(), EditorsError> {
    for (position, id) in (0_i64..).zip(&order.ids) {
        db.execute(
            "UPDATE documents SET position = ?3 WHERE id = ?1 AND user_id = ?2",
            params![id, user_id, position],
        )?;
    }
    Ok(())
}

/// Is this text blank: made only of the characters of `\s` in a JavaScript
/// regular expression? They are Unicode's white space (`char::is_whitespace`)
/// without the next line (U+0085), plus the byte order mark (U+FEFF).
fn is_blank(text: &str) -> bool {
    text.chars()
        .all(|c| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// Closes editor `id`: a saved editor stays in the library, a draft stays
/// reopenable until its purge. A draft whose text is blank (`is_blank`) holds
/// nothing worth reopening: it is deleted at once, with its result tabs.
/// Returns `false` if it does not exist, is already closed or belongs to
/// another user.
pub(crate) fn close(db: &Connection, user_id: i64, id: i64) -> Result<bool, EditorsError> {
    let editor: Option<(String, bool)> = db
        .query_row(
            "SELECT sql, saved_at != '' FROM editors JOIN documents USING (id)
             WHERE id = ?1 AND user_id = ?2 AND closed_at = ''",
            params![id, user_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((text, saved)) = editor else {
        return Ok(false);
    };
    if !saved && is_blank(&text) {
        db.execute("DELETE FROM documents WHERE id = ?1", params![id])?;
    } else {
        db.execute(
            &format!("UPDATE documents SET closed_at = {NOW} WHERE id = ?1"),
            params![id],
        )?;
    }
    Ok(true)
}

/// Reopens the closed editor `id`, after the open editors. Returns `false` if
/// it does not exist, is already open or belongs to another user.
pub(crate) fn reopen(db: &Connection, user_id: i64, id: i64) -> Result<bool, EditorsError> {
    let reopened = db.execute(
        "UPDATE documents SET closed_at = '',
             position = (SELECT COALESCE(MAX(position) + 1, 0) FROM documents
                         WHERE user_id = ?2 AND closed_at = '')
         WHERE id = ?1 AND user_id = ?2 AND closed_at != ''",
        params![id, user_id],
    )?;
    Ok(reopened == 1)
}

/// Renames or pins the result tab `id`, if it belongs to an editor of the
/// user. Returns `false` otherwise.
pub(crate) fn update_result_tab(
    db: &Connection,
    user_id: i64,
    id: i64,
    changed: &ResultTabUpdate,
) -> Result<bool, EditorsError> {
    check_name(&changed.name)?;
    let updated = db.execute(
        "UPDATE result_tabs SET name = ?3, pinned = ?4
         WHERE id = ?1 AND editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
        params![id, user_id, changed.name, changed.pinned],
    )?;
    Ok(updated == 1)
}

/// Display of a grid as saved; `None` for the empty string, none saved.
fn read_grid(grid: &str) -> Result<Option<GridDisplay>, serde_json::Error> {
    (!grid.is_empty())
        .then(|| serde_json::from_str(grid))
        .transpose()
}

/// Saves the display of the grid of the result tab `id`, if it belongs to an
/// editor of the user. Returns `false` otherwise.
pub(crate) fn update_result_grid(
    db: &Connection,
    user_id: i64,
    id: i64,
    grid: &GridDisplay,
) -> Result<bool, EditorsError> {
    let updated = db.execute(
        "UPDATE result_tabs SET grid = ?3
         WHERE id = ?1 AND editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
        params![id, user_id, serde_json::to_string(grid)?],
    )?;
    Ok(updated == 1)
}

/// Saves the configuration of the Pivoteur of the result tab `id`, if it
/// belongs to an editor of the user. Returns `false` otherwise.
pub(crate) fn update_result_pivot(
    db: &Connection,
    user_id: i64,
    id: i64,
    pivot: &TabPivot,
) -> Result<bool, EditorsError> {
    let updated = db.execute(
        "UPDATE result_tabs SET pivot = ?3
         WHERE id = ?1 AND editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
        params![id, user_id, serde_json::to_string(pivot)?],
    )?;
    Ok(updated == 1)
}

/// Deletes the result tab `id` and its rows, if it belongs to an editor of
/// the user. Returns `false` otherwise.
pub(crate) fn delete_result_tab(
    db: &Connection,
    user_id: i64,
    id: i64,
) -> Result<bool, EditorsError> {
    let deleted = db.execute(
        "DELETE FROM result_tabs
         WHERE id = ?1 AND editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
        params![id, user_id],
    )?;
    Ok(deleted == 1)
}

/// Orders the result tabs of editor `editor_id` as given.
pub(crate) fn reorder_result_tabs(
    db: &Connection,
    user_id: i64,
    editor_id: i64,
    order: &Order,
) -> Result<(), EditorsError> {
    for (position, id) in (0_i64..).zip(&order.ids) {
        db.execute(
            "UPDATE result_tabs SET position = ?3
             WHERE id = ?1 AND editor_id = ?4
               AND editor_id IN (SELECT id FROM documents WHERE user_id = ?2)",
            params![id, user_id, position, editor_id],
        )?;
    }
    Ok(())
}

/// Unpinned result tabs of an editor, which the next batch replaces.
fn replaced_tabs(db: &Connection, editor_id: i64) -> Result<Vec<ReplacedTab>, EditorsError> {
    let mut statement = db.prepare(
        "SELECT query, sql, pivot, grid FROM result_tabs
         WHERE editor_id = ?1 AND pinned = 0 ORDER BY position, id",
    )?;
    let rows = statement.query_map(params![editor_id], |row| {
        Ok((
            row.get::<_, u32>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut tabs = Vec::new();
    for row in rows {
        let (query, sql, pivot, grid) = row?;
        tabs.push(ReplacedTab {
            query,
            sql,
            pivot: serde_json::from_str(&pivot)?,
            grid: read_grid(&grid)?,
        });
    }
    Ok(tabs)
}

/// Result tab created by a batch (`start_batch`).
#[derive(Debug)]
pub(crate) struct NewTab {
    /// Id of the tab.
    pub id: i64,
    /// Number of the tab in its default label, from 1.
    pub ordinal: u32,
    /// Configuration of the Pivoteur, taken from the tab it replaces.
    pub pivot: TabPivot,
    /// Display of the grid, taken from the tab it replaces, if it saved one.
    pub grid: Option<GridDisplay>,
}

/// Start of a batch in editor `editor_id`: the unpinned tabs disappear, one
/// tab per query is created after the pinned tabs, with the configuration of
/// the Pivoteur and the display of the grid of the tab it replaces. The new
/// tabs are numbered from the largest number among the tabs open before the
/// batch, pinned or not, plus 1: successive runs count up, and once every
/// tab is closed the count starts again at 1. Returns the new tabs, in the
/// order of the queries.
pub(crate) fn start_batch(
    db: &Connection,
    editor_id: i64,
    queries: &[(u32, String)],
) -> Result<Vec<NewTab>, EditorsError> {
    let carried = carry_over(replaced_tabs(db, editor_id)?, queries);
    let last: u32 = db.query_row(
        "SELECT COALESCE(MAX(ordinal), 0) FROM result_tabs WHERE editor_id = ?1",
        params![editor_id],
        |row| row.get(0),
    )?;
    db.execute(
        "DELETE FROM result_tabs WHERE editor_id = ?1 AND pinned = 0",
        params![editor_id],
    )?;
    let first: i64 = db.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM result_tabs WHERE editor_id = ?1",
        params![editor_id],
        |row| row.get(0),
    )?;
    let mut tabs = Vec::with_capacity(queries.len());
    for (((position, ordinal), (query, sql)), replaced) in
        (first..).zip(last + 1..).zip(queries).zip(carried)
    {
        let (pivot, grid) = replaced.map_or_else(Default::default, |tab| (tab.pivot, tab.grid));
        db.execute(
            "INSERT INTO result_tabs (editor_id, position, query, ordinal, sql, pivot, grid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                editor_id,
                position,
                query,
                ordinal,
                sql,
                serde_json::to_string(&pivot)?,
                grid.as_ref()
                    .map(serde_json::to_string)
                    .transpose()?
                    .unwrap_or_default()
            ],
        )?;
        tabs.push(NewTab {
            id: db.last_insert_rowid(),
            ordinal,
            pivot,
            grid,
        });
    }
    Ok(tabs)
}

/// Tab of a further result of a statement of the running batch of editor
/// `editor_id` (`ServerMessage::NextResult`), for its query `query` and
/// its text `sql`: after the tabs open, numbered after them, with the
/// default configuration of the Pivoteur. Returns its id and its number.
pub(crate) fn add_tab(
    db: &Connection,
    editor_id: i64,
    query: u32,
    sql: &str,
) -> Result<(i64, u32), EditorsError> {
    let (position, ordinal): (i64, u32) = db.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0), COALESCE(MAX(ordinal), 0) + 1
         FROM result_tabs WHERE editor_id = ?1",
        params![editor_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    db.execute(
        "INSERT INTO result_tabs (editor_id, position, query, ordinal, sql, pivot, grid)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, '')",
        params![
            editor_id,
            position,
            query,
            ordinal,
            sql,
            serde_json::to_string(&TabPivot::default())?
        ],
    )?;
    Ok((db.last_insert_rowid(), ordinal))
}

/// Starts the refresh of the result tab `tab_id`, if it belongs to editor
/// `editor_id` (a refresh only runs again a tab of its own editor). Returns
/// the run whose chunks the refresh writes, the one after the saved run,
/// and the number of the tab, which it keeps; `None` if the tab is not the
/// editor's. The chunks of a refresh that never
/// ended, Prisme stopped during it, are deleted.
pub(crate) fn start_refresh(
    db: &Connection,
    editor_id: i64,
    tab_id: i64,
) -> Result<Option<(i64, u32)>, EditorsError> {
    let saved: Option<(i64, u32)> = db
        .query_row(
            "SELECT run, ordinal FROM result_tabs WHERE id = ?1 AND editor_id = ?2",
            params![tab_id, editor_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((run, ordinal)) = saved else {
        return Ok(None);
    };
    db.execute(
        "DELETE FROM result_chunks WHERE tab_id = ?1 AND run <> ?2",
        params![tab_id, run],
    )?;
    Ok(Some((run + 1, ordinal)))
}

/// Saves the chunk `position` of the rows of run `run` of the result tab
/// `tab_id`; `rows` is their JSON text. Without effect if the tab was deleted
/// in the meantime (closed by the user).
pub(crate) fn save_chunk(
    db: &Connection,
    tab_id: i64,
    run: i64,
    position: u32,
    rows: &str,
) -> Result<(), EditorsError> {
    db.execute(
        "INSERT INTO result_chunks (tab_id, run, position, rows)
         SELECT id, ?2, ?3, ?4 FROM result_tabs WHERE id = ?1",
        params![tab_id, run, position, rows],
    )?;
    Ok(())
}

/// Saves the state of a result tab, whose rows are saved in chunks
/// (`save_chunk`). Without effect if the tab was deleted in the meantime.
pub(crate) fn save_result(
    db: &Connection,
    tab_id: i64,
    result: &SavedResult,
) -> Result<(), EditorsError> {
    db.execute(
        "UPDATE result_tabs SET result = ?2 WHERE id = ?1",
        params![tab_id, serde_json::to_string(result)?],
    )?;
    Ok(())
}

/// Ends the refresh of the result tab `tab_id`, which succeeded: its state
/// and the chunks of its run `run` replace the saved result, whose chunks are
/// deleted. Without effect if the tab was deleted in the meantime.
pub(crate) fn finish_refresh(
    db: &Connection,
    tab_id: i64,
    run: i64,
    result: &SavedResult,
) -> Result<(), EditorsError> {
    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        "UPDATE result_tabs SET result = ?2, run = ?3 WHERE id = ?1",
        params![tab_id, serde_json::to_string(result)?, run],
    )?;
    transaction.execute(
        "DELETE FROM result_chunks WHERE tab_id = ?1 AND run <> ?2",
        params![tab_id, run],
    )?;
    transaction.commit()?;
    Ok(())
}

/// Deletes the chunks of run `run` of the result tab `tab_id`: those of a
/// refresh that failed, or that the end of the session interrupted. The tab
/// keeps its saved result.
pub(crate) fn discard_run(db: &Connection, tab_id: i64, run: i64) -> Result<(), EditorsError> {
    db.execute(
        "DELETE FROM result_chunks WHERE tab_id = ?1 AND run = ?2",
        params![tab_id, run],
    )?;
    Ok(())
}

/// Routes of the editors.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/editors", get(list_editors).post(create_editor))
        .route("/api/editors/order", put(reorder_editors))
        .route(
            "/api/editors/{id}",
            put(update_editor)
                .layer(DefaultBodyLimit::max(UPDATE_BODY_MAX_BYTES))
                .delete(close_editor),
        )
        .route("/api/editors/{id}/reopen", post(reopen_editor))
        .route("/api/editors/{id}/display", put(save_display))
        .route("/api/editors/{id}/results", get(list_results))
        .route("/api/editors/{id}/results/order", put(reorder_results))
        .route(
            "/api/results/{id}",
            put(update_result).delete(delete_result),
        )
        .route("/api/results/{id}/chunks/{position}", get(read_chunk))
        .route("/api/results/{id}/pivot", put(update_pivot))
        .route("/api/results/{id}/grid", put(update_grid))
}

/// `GET /api/editors`: open editors, in order.
async fn list_editors(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<Editor>>, ApiError> {
    let editors = state.with_db(move |db, _| list_open(db, user.id)).await?;
    Ok(Json(editors))
}

/// `POST /api/editors`: creates an empty editor.
async fn create_editor(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(new): Json<NewEditor>,
) -> Result<(StatusCode, Json<Editor>), ApiError> {
    let editor = state
        .with_db(move |db, _| create(db, user.id, &new))
        .await?;
    Ok((StatusCode::CREATED, Json(editor)))
}

/// Empty response (204) or 404 depending on whether the target was found.
fn no_content_or_not_found(found: bool) -> Result<StatusCode, ApiError> {
    if found {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

/// `PUT /api/editors/{id}`: changes the name, the text or the connection.
async fn update_editor(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(changed): Json<EditorUpdate>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update(db, user.id, id, &changed))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/editors/{id}`: closes the editor.
async fn close_editor(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| close(db, user.id, id)).await?;
    if found {
        // A closed editor no longer has a session: its connection closes.
        state.sessions.stop_editor(id);
    }
    no_content_or_not_found(found)
}

/// `PUT /api/editors/order`: orders the open editors.
async fn reorder_editors(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(order): Json<Order>,
) -> Result<StatusCode, ApiError> {
    state
        .with_db(move |db, _| reorder(db, user.id, &order))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/editors/{id}/reopen`: reopens a closed editor.
async fn reopen_editor(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state.with_db(move |db, _| reopen(db, user.id, id)).await?;
    no_content_or_not_found(found)
}

/// `GET /api/editors/{id}/results`: result tabs of the editor.
async fn list_results(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ResultTab>>, ApiError> {
    let results = state
        .with_db(move |db, _| results_of(db, user.id, id))
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(results))
}

/// `PUT /api/editors/{id}/results/order`: orders the result tabs.
async fn reorder_results(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(order): Json<Order>,
) -> Result<StatusCode, ApiError> {
    state
        .with_db(move |db, _| reorder_result_tabs(db, user.id, id, &order))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/results/{id}`: renames or pins a result tab.
async fn update_result(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(changed): Json<ResultTabUpdate>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update_result_tab(db, user.id, id, &changed))
        .await?;
    no_content_or_not_found(found)
}

/// `GET /api/results/{id}/chunks/{position}`: a chunk of the saved rows of a
/// result tab, the JSON text of an array of rows, sent as saved, without
/// being decoded.
async fn read_chunk(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, position)): Path<(i64, u32)>,
) -> Result<impl IntoResponse, ApiError> {
    let rows = state
        .with_db(move |db, _| saved_chunk(db, user.id, id, position))
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "application/json")], rows))
}

/// `PUT /api/editors/{id}/display`: saves the display of an editor.
async fn save_display(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(display): Json<EditorDisplay>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update_display(db, user.id, id, &display))
        .await?;
    no_content_or_not_found(found)
}

/// `PUT /api/results/{id}/grid`: saves the display of the grid of a result
/// tab.
async fn update_grid(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(grid): Json<GridDisplay>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update_result_grid(db, user.id, id, &grid))
        .await?;
    no_content_or_not_found(found)
}

/// `PUT /api/results/{id}/pivot`: saves the configuration of the Pivoteur of
/// a result tab.
async fn update_pivot(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(pivot): Json<TabPivot>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| update_result_pivot(db, user.id, id, &pivot))
        .await?;
    no_content_or_not_found(found)
}

/// `DELETE /api/results/{id}`: deletes a result tab.
async fn delete_result(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let found = state
        .with_db(move |db, _| delete_result_tab(db, user.id, id))
        .await?;
    no_content_or_not_found(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_display::{NavigatorTree, Panel, Panels, SqlPosition};
    use crate::grid_display::{GridFilter, GridSort, SortDirection};
    use crate::store;
    use crate::tab_pivot::{DatePrecision, PivotConfig, PivotForm, PivotLevel, PivotValueSort};

    /// Test database with one user.
    fn setup() -> (Connection, i64) {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        (db, user_id)
    }

    /// Creates an editor of the user with a text: closing it keeps it reopenable.
    fn written(db: &Connection, user_id: i64) -> Editor {
        let editor = create(db, user_id, &NewEditor::default()).unwrap();
        let changed = EditorUpdate {
            name: String::new(),
            sql: "SELECT 1".to_string(),
            connection_id: None,
        };
        assert!(update(db, user_id, editor.id, &changed).unwrap());
        editor
    }

    #[test]
    fn creates_updates_orders_and_lists_editors() {
        let (db, user_id) = setup();
        let first = create(&db, user_id, &NewEditor::default()).unwrap();
        let second = create(&db, user_id, &NewEditor::default()).unwrap();
        let changed = EditorUpdate {
            name: "Sales".to_string(),
            sql: "SELECT 1".to_string(),
            connection_id: None,
        };
        assert!(update(&db, user_id, first.id, &changed).unwrap());
        reorder(
            &db,
            user_id,
            &Order {
                ids: vec![second.id, first.id],
            },
        )
        .unwrap();
        let editors = list_open(&db, user_id).unwrap();
        assert_eq!(
            editors.iter().map(|e| e.id).collect::<Vec<_>>(),
            [second.id, first.id]
        );
        assert_eq!(
            (editors[1].name.as_str(), editors[1].sql.as_str()),
            ("Sales", "SELECT 1")
        );
        // Another user neither sees nor changes anything.
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(list_open(&db, other).unwrap().is_empty());
        assert!(!update(&db, other, first.id, &changed).unwrap());
    }

    /// Number of the closed editors of the user still kept, after a purge.
    fn closed_count(db: &Connection, user_id: i64) -> i64 {
        purge(db).unwrap();
        db.query_row(
            "SELECT COUNT(*) FROM documents WHERE user_id = ?1 AND closed_at != ''",
            params![user_id],
            |row| row.get(0),
        )
        .unwrap()
    }

    #[test]
    fn closes_reopens_and_purges_after_the_retention_of_the_user() {
        let (db, user_id) = setup();
        let editor = written(&db, user_id);
        assert!(close(&db, user_id, editor.id).unwrap());
        assert!(list_open(&db, user_id).unwrap().is_empty());
        assert_eq!(closed_count(&db, user_id), 1);
        assert!(reopen(&db, user_id, editor.id).unwrap());
        assert_eq!(list_open(&db, user_id).unwrap().len(), 1);
        assert!(close(&db, user_id, editor.id).unwrap());

        // Closed more than 24 hours ago: purged.
        db.execute(
            "UPDATE documents SET closed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-25 hours')",
            [],
        )
        .unwrap();
        assert_eq!(closed_count(&db, user_id), 0);
        assert!(!reopen(&db, user_id, editor.id).unwrap());
    }

    #[test]
    fn a_blank_text_is_made_of_the_characters_of_backslash_s() {
        assert!(is_blank(""));
        assert!(is_blank(
            " \t\n\r\u{b}\u{c}\u{a0}\u{1680}\u{200a}\u{202f}\u{205f}\u{feff}"
        ));
        assert!(!is_blank(" SELECT 1 "));
        // Neither the next line (U+0085) nor the zero width space (U+200B) are in `\s`.
        assert!(!is_blank("\u{85}"));
        assert!(!is_blank("\u{200b}"));
    }

    #[test]
    fn deletes_an_editor_closed_with_a_blank_text_and_its_results() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let changed = EditorUpdate {
            name: String::new(),
            sql: " \n\t\r\u{b}\u{c}\u{a0}\u{2003}\u{2028}\u{3000}\u{feff}".to_string(),
            connection_id: None,
        };
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        db.execute(
            "INSERT INTO result_tabs (editor_id, query, sql) VALUES (?1, 0, 'SELECT 1')",
            params![editor.id],
        )
        .unwrap();

        // Another user closes nothing.
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!close(&db, other, editor.id).unwrap());

        assert!(close(&db, user_id, editor.id).unwrap());
        assert!(list_open(&db, user_id).unwrap().is_empty());
        assert_eq!(closed_count(&db, user_id), 0);
        assert!(!reopen(&db, user_id, editor.id).unwrap());
        let tabs: i64 = db
            .query_row("SELECT COUNT(*) FROM result_tabs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(tabs, 0);
    }

    #[test]
    fn keeps_a_closed_editor_for_the_retention_set_by_its_user() {
        let (db, user_id) = setup();
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        db.execute(
            "UPDATE users SET closed_editors_retention_days = 3 WHERE id = ?1",
            params![user_id],
        )
        .unwrap();
        let mine = written(&db, user_id);
        let theirs = written(&db, other);
        assert!(close(&db, user_id, mine.id).unwrap());
        assert!(close(&db, other, theirs.id).unwrap());
        db.execute(
            "UPDATE documents SET closed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-50 hours')",
            [],
        )
        .unwrap();

        // 50 hours: within the 3 days of the first user, past the 1 day of the other.
        assert_eq!(closed_count(&db, user_id), 1);
        assert_eq!(closed_count(&db, other), 0);
    }

    #[test]
    fn keeps_the_display_of_an_editor_through_its_reopening() {
        let (db, user_id) = setup();
        let editor = written(&db, user_id);
        assert_eq!(list_open(&db, user_id).unwrap()[0].display, None);

        let panel = |open, size| Panel { open, size };
        let display = EditorDisplay {
            panels: Panels {
                navigator: panel(false, Some(320.5)),
                explorer: panel(true, None),
                editor: panel(true, None),
                results: panel(true, Some(200.0)),
                pivot: panel(false, None),
                console: panel(false, Some(150.0)),
            },
            navigator: NavigatorTree {
                expanded: vec!["sources".to_string(), "source:1".to_string()],
                scroll_top: 48.0,
                tables_by_rows: vec!["folder:tables:1/shop".to_string()],
                comments: true,
            },
            active_result: Some(12),
            sql: SqlPosition {
                anchor: 3,
                head: 9,
                top: 40,
                folds: vec![(12, 30)],
            },
        };
        assert!(update_display(&db, user_id, editor.id, &display).unwrap());
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!update_display(&db, other, editor.id, &display).unwrap());

        assert!(close(&db, user_id, editor.id).unwrap());
        // A closed editor keeps its display, but does not take a new one.
        assert!(!update_display(&db, user_id, editor.id, &display).unwrap());
        assert!(reopen(&db, user_id, editor.id).unwrap());
        assert_eq!(list_open(&db, user_id).unwrap()[0].display, Some(display));
    }

    #[test]
    fn numbers_the_result_tabs_after_the_largest_one_still_open() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let run = |count: u32| -> Vec<(i64, u32)> {
            let queries: Vec<_> = (0..count).map(|query| (query, "SELECT 1".into())).collect();
            start_batch(&db, editor.id, &queries)
                .unwrap()
                .into_iter()
                .map(|tab| (tab.id, tab.ordinal))
                .collect()
        };
        let ordinals = |tabs: &[(i64, u32)]| tabs.iter().map(|tab| tab.1).collect::<Vec<_>>();

        // Successive runs count up, from the tabs they replace.
        assert_eq!(ordinals(&run(2)), [1, 2]);
        let second = run(1);
        assert_eq!(ordinals(&second), [3]);

        // A pinned tab stays open: the count goes on after it.
        let pin = ResultTabUpdate {
            name: String::new(),
            pinned: true,
        };
        assert!(update_result_tab(&db, user_id, second[0].0, &pin).unwrap());
        let third = run(2);
        assert_eq!(ordinals(&third), [4, 5]);
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(
            tabs.iter().map(|tab| tab.ordinal).collect::<Vec<_>>(),
            [3, 4, 5]
        );

        // Every tab closed: the count starts again at 1.
        for (id, _) in second.iter().chain(&third) {
            assert!(delete_result_tab(&db, user_id, *id).unwrap());
        }
        assert_eq!(ordinals(&run(1)), [1]);

        // A refresh keeps the number of its tab.
        let tab = run(1)[0];
        assert_eq!(tab.1, 2);
        assert_eq!(start_refresh(&db, editor.id, tab.0).unwrap(), Some((1, 2)));
    }

    #[test]
    fn adds_the_tab_of_a_further_result_after_the_tabs_open() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let queries = [(0, "CALL p()".into()), (1, "SELECT 2".into())];
        start_batch(&db, editor.id, &queries).unwrap();

        let (id, ordinal) = add_tab(&db, editor.id, 2, "CALL p()").unwrap();
        assert_eq!(ordinal, 3);
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(
            tabs.iter()
                .map(|tab| (tab.ordinal, tab.sql.as_str()))
                .collect::<Vec<_>>(),
            [(1, "CALL p()"), (2, "SELECT 2"), (3, "CALL p()")]
        );
        assert_eq!(tabs[2].id, id);

        // The next batch replaces it, as the other tabs.
        start_batch(&db, editor.id, &[(0, "SELECT 1".into())]).unwrap();
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(tabs.len(), 1);
    }

    #[test]
    fn keeps_pinned_result_tabs_when_a_batch_starts() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let first: Vec<i64> = start_batch(
            &db,
            editor.id,
            &[(0, "SELECT 1".into()), (1, "SELECT 2".into())],
        )
        .unwrap()
        .into_iter()
        .map(|tab| tab.id)
        .collect();
        let result = SavedResult {
            started: true,
            done: true,
            row_count: 1,
            ..SavedResult::default()
        };
        save_chunk(&db, first[0], 0, 0, r#"[["1"]]"#).unwrap();
        save_result(&db, first[0], &result).unwrap();
        let pin = ResultTabUpdate {
            name: "Kept".to_string(),
            pinned: true,
        };
        assert!(update_result_tab(&db, user_id, first[0], &pin).unwrap());

        let second = start_batch(&db, editor.id, &[(0, "SELECT 3".into())]).unwrap()[0].id;
        assert_eq!(start_refresh(&db, editor.id, second).unwrap(), Some((1, 3)));
        assert_eq!(start_refresh(&db, editor.id, second + 1).unwrap(), None);
        assert_eq!(start_refresh(&db, editor.id + 1, second).unwrap(), None);
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(
            tabs.iter().map(|t| (t.id, t.chunks)).collect::<Vec<_>>(),
            [(first[0], 1), (second, 0)]
        );
        assert!(tabs[0].result.done && tabs[0].pinned);
        assert_eq!(
            saved_chunk(&db, user_id, first[0], 0).unwrap().as_deref(),
            Some(r#"[["1"]]"#)
        );
        assert!(saved_chunk(&db, user_id, first[0], 1).unwrap().is_none());

        assert!(delete_result_tab(&db, user_id, second).unwrap());
        assert_eq!(
            results_of(&db, user_id, editor.id).unwrap().unwrap().len(),
            1
        );
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(results_of(&db, other, editor.id).unwrap().is_none());
        assert!(saved_chunk(&db, other, first[0], 0).unwrap().is_none());
    }

    #[test]
    fn a_refresh_replaces_the_saved_chunks_only_once_it_succeeds() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let tab = start_batch(&db, editor.id, &[(0, "SELECT x".into())]).unwrap()[0].id;
        let result = SavedResult {
            done: true,
            ..SavedResult::default()
        };
        save_chunk(&db, tab, 0, 0, r#"[["old"]]"#).unwrap();
        save_result(&db, tab, &result).unwrap();
        let saved = |db: &Connection| saved_chunk(db, user_id, tab, 0).unwrap();

        // A failed refresh leaves the saved chunks as they were.
        assert_eq!(start_refresh(&db, editor.id, tab).unwrap(), Some((1, 1)));
        save_chunk(&db, tab, 1, 0, r#"[["new"]]"#).unwrap();
        assert_eq!(saved(&db).as_deref(), Some(r#"[["old"]]"#));
        discard_run(&db, tab, 1).unwrap();
        assert!(chunk(&db, tab, 1, 0).unwrap().is_none());
        assert_eq!(saved(&db).as_deref(), Some(r#"[["old"]]"#));

        // A complete refresh replaces them.
        assert_eq!(start_refresh(&db, editor.id, tab).unwrap(), Some((1, 1)));
        save_chunk(&db, tab, 1, 0, r#"[["new"]]"#).unwrap();
        finish_refresh(&db, tab, 1, &result).unwrap();
        assert_eq!(saved(&db).as_deref(), Some(r#"[["new"]]"#));
        assert!(chunk(&db, tab, 0, 0).unwrap().is_none());

        // The chunks of a refresh that never ended go at the next one.
        save_chunk(&db, tab, 2, 0, r#"[["lost"]]"#).unwrap();
        assert_eq!(start_refresh(&db, editor.id, tab).unwrap(), Some((2, 1)));
        assert!(chunk(&db, tab, 2, 0).unwrap().is_none());

        // The chunks leave with their tab, and a closed tab receives no more.
        assert!(delete_result_tab(&db, user_id, tab).unwrap());
        save_chunk(&db, tab, 1, 1, r#"[["late"]]"#).unwrap();
        let left: i64 = db
            .query_row("SELECT COUNT(*) FROM result_chunks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn saves_the_grid_of_a_tab_and_carries_it_over_to_the_tab_that_replaces_it() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let queries = [(0, "SELECT a, b FROM t".to_string())];
        let NewTab {
            id: first,
            grid: none,
            ..
        } = start_batch(&db, editor.id, &queries).unwrap().remove(0);
        assert_eq!(none, None);
        assert_eq!(
            results_of(&db, user_id, editor.id).unwrap().unwrap()[0].grid,
            None
        );

        let grid = GridDisplay {
            columns: vec!["a".to_string(), "b".to_string()],
            widths: vec![None, Some("12rem".to_string())],
            order: vec![1, 0],
            sort: Some(GridSort {
                column: 1,
                direction: SortDirection::Desc,
            }),
            filter: GridFilter {
                text: "paris".to_string(),
                column: Some(0),
            },
            filter_open: true,
            scroll_top: 220.0,
            scroll_left: 40.5,
        };
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!update_result_grid(&db, other, first, &grid).unwrap());
        assert!(update_result_grid(&db, user_id, first, &grid).unwrap());
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(tabs[0].grid.as_ref(), Some(&grid));

        let NewTab {
            id: second,
            grid: carried,
            ..
        } = start_batch(&db, editor.id, &queries).unwrap().remove(0);
        assert_eq!(carried.as_ref(), Some(&grid));
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!((tabs[0].id, tabs[0].grid.as_ref()), (second, Some(&grid)));
    }

    #[test]
    fn saves_the_pivot_of_a_tab_and_carries_it_over_to_the_tab_that_replaces_it() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let pivot = TabPivot {
            fields: vec!["region".to_string()],
            config: PivotConfig {
                rows: vec![PivotLevel {
                    column: 0,
                    name: "Région".to_string(),
                    precision: DatePrecision::Month,
                    descending: true,
                    without_subtotal: true,
                    width: Some(30),
                    hidden: true,
                }],
                sort_lines: Some(PivotValueSort {
                    path: vec![Some("2026".to_string()), None],
                    measure: 0,
                    descending: false,
                }),
                form: PivotForm::Tabular,
                fields_px: Some(210.4),
                zones_px: Some(240.0),
                ..PivotConfig::default()
            },
        };
        let queries = [(0, "SELECT region FROM t".to_string())];
        let NewTab {
            id: first,
            pivot: empty,
            ..
        } = start_batch(&db, editor.id, &queries).unwrap().remove(0);
        assert_eq!(empty, TabPivot::default());

        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert!(!update_result_pivot(&db, other, first, &pivot).unwrap());
        assert!(update_result_pivot(&db, user_id, first, &pivot).unwrap());
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(tabs[0].pivot, pivot);

        // A pinned tab keeps its configuration, and gives it to no other.
        let NewTab {
            id: second,
            pivot: carried,
            ..
        } = start_batch(&db, editor.id, &queries).unwrap().remove(0);
        assert_eq!(carried, pivot);
        let pin = ResultTabUpdate {
            name: String::new(),
            pinned: true,
        };
        assert!(update_result_tab(&db, user_id, second, &pin).unwrap());
        let NewTab {
            id: third,
            pivot: none,
            ..
        } = start_batch(&db, editor.id, &queries).unwrap().remove(0);
        assert_eq!(none, TabPivot::default());
        let tabs = results_of(&db, user_id, editor.id).unwrap().unwrap();
        assert_eq!(
            tabs.iter()
                .map(|t| (t.id, t.pivot.clone()))
                .collect::<Vec<_>>(),
            [(second, pivot), (third, TabPivot::default())]
        );
    }

    /// Name of the editor `id`, read in the database.
    fn name_of(db: &Connection, id: i64) -> String {
        db.query_row(
            "SELECT name FROM documents WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .unwrap()
    }

    #[test]
    fn tells_which_saved_tabs_can_run_their_query_again() {
        let (db, user_id) = setup();
        let server = create_connection(&db, user_id, "server");
        let editor = create(
            &db,
            user_id,
            &NewEditor {
                connection_id: Some(server),
                ..NewEditor::default()
            },
        )
        .unwrap();
        let queries = [
            (0, "SELECT 1".to_string()),
            (1, "UPDATE t SET a = 1".to_string()),
            (2, "BEGIN NOT ATOMIC SELECT 1; END".to_string()),
        ];
        start_batch(&db, editor.id, &queries).unwrap();
        let refusals = |db: &Connection| -> Vec<Option<RefreshRefusal>> {
            results_of(db, user_id, editor.id)
                .unwrap()
                .unwrap()
                .iter()
                .map(|tab| tab.refresh_refusal)
                .collect()
        };
        // Without a flavor detected, the session checks the refresh alone.
        assert_eq!(refusals(&db), [None, None, None]);

        db.execute(
            "INSERT INTO connection_probes (connection_id, flavor, version) VALUES (?1, 'mariadb', '11.8.2-MariaDB')",
            params![server],
        )
        .unwrap();
        assert_eq!(
            refusals(&db),
            [
                None,
                Some(RefreshRefusal::Write),
                Some(RefreshRefusal::Block)
            ]
        );
    }

    #[test]
    fn names_a_new_editor_after_its_connection() {
        let (db, user_id) = setup();
        let local = create_connection(&db, user_id, "local");
        let with = create(
            &db,
            user_id,
            &NewEditor {
                connection_id: Some(local),
                ..NewEditor::default()
            },
        )
        .unwrap();
        assert_eq!(with.name, "local");
        assert_eq!(name_of(&db, with.id), "local");
        let without = create(&db, user_id, &NewEditor::default()).unwrap();
        assert_eq!(without.name, DEFAULT_NAME);
        assert_eq!(name_of(&db, without.id), DEFAULT_NAME);
        // The connection of another user gives nothing of its name.
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        let theirs = create_connection(&db, other, "theirs");
        let borrowed = NewEditor {
            connection_id: Some(theirs),
            ..NewEditor::default()
        };
        assert_eq!(create(&db, user_id, &borrowed).unwrap().name, DEFAULT_NAME);
    }

    #[test]
    fn a_blank_name_becomes_the_name_of_the_connection() {
        let (db, user_id) = setup();
        let local = create_connection(&db, user_id, "local");
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let mut changed = EditorUpdate {
            name: " \t\n ".to_string(),
            sql: String::new(),
            connection_id: Some(local),
        };
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        assert_eq!(name_of(&db, editor.id), "local");
        changed.name = String::new();
        changed.connection_id = None;
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        assert_eq!(name_of(&db, editor.id), DEFAULT_NAME);
    }

    #[test]
    fn cleans_the_blanks_of_a_name() {
        assert_eq!(
            normalize_name("  Sales \t  2026\n\r\nQ1  "),
            "Sales 2026 Q1"
        );
        assert_eq!(normalize_name("a\u{a0}b"), "a b");
        assert_eq!(normalize_name(" \t "), "");
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let changed = EditorUpdate {
            name: "  Sales \t  2026 ".to_string(),
            sql: String::new(),
            connection_id: None,
        };
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        assert_eq!(name_of(&db, editor.id), "Sales 2026");
    }

    #[test]
    fn the_database_refuses_a_name_of_blanks() {
        let (db, user_id) = setup();
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        for blank in ["", " ", "\t\n", " \r "] {
            let inserted = db.execute(
                "INSERT INTO documents (user_id, name) VALUES (?1, ?2)",
                params![user_id, blank],
            );
            assert!(inserted.is_err(), "insert of {blank:?}");
            let updated = db.execute(
                "UPDATE documents SET name = ?2 WHERE id = ?1",
                params![editor.id, blank],
            );
            assert!(updated.is_err(), "update to {blank:?}");
        }
        assert_eq!(name_of(&db, editor.id), DEFAULT_NAME);
    }

    /// Creates a connection of the user, named `name`, and returns its id.
    fn create_connection(db: &Connection, user_id: i64, name: &str) -> i64 {
        let new = crate::connections::NewConnection {
            name: name.to_string(),
            engine: prisme_connectors::api::Engine::Mysql,
            settings: crate::connections::NewSettings::Server(
                crate::connections::NewServerSettings {
                    host: "127.0.0.1".to_string(),
                    port: 3306,
                    username: "root".to_string(),
                    password: secrecy::SecretString::from(String::new()),
                    database_name: String::new(),
                    tls_mode: prisme_connectors::api::TlsMode::default(),
                    tls_authority: String::new(),
                },
            ),
            init_sql: String::new(),
            session_timeout_minutes: 5,
            show_system_schemas: false,
        };
        let key = crate::master_key::MasterKey::generate();
        crate::connections::insert(db, &key, user_id, &new).unwrap()
    }

    #[test]
    fn keeps_the_current_namespace_while_the_connection_stays() {
        let (db, user_id) = setup();
        let local = create_connection(&db, user_id, "local");
        let prod = create_connection(&db, user_id, "prod");
        let editor = create(&db, user_id, &NewEditor::default()).unwrap();
        let none = Namespace::default();
        let shop = Namespace::single("shop");
        let nested = Namespace(vec!["ventes".to_string(), "public".to_string()]);
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), none);

        let mut changed = EditorUpdate {
            name: String::new(),
            sql: String::new(),
            connection_id: Some(local),
        };
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        save_namespace(&db, editor.id, &shop).unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), shop);

        // Same connection (text typed): the namespace stays.
        changed.sql = "SELECT 1".to_string();
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), shop);

        // Another database than the saved one no longer opening: kept.
        forget_namespace(&db, editor.id, "billing").unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), shop);
        forget_namespace(&db, editor.id, "shop").unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), none);

        // A path of several levels, forgotten by any of them.
        db.execute(
            "UPDATE connections SET engine = 'postgresql' WHERE id = ?1",
            params![local],
        )
        .unwrap();
        save_namespace(&db, editor.id, &nested).unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), nested);
        forget_namespace(&db, editor.id, "ventes").unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), none);

        // Another connection forgets it.
        save_namespace(&db, editor.id, &shop).unwrap();
        changed.connection_id = Some(prod);
        assert!(update(&db, user_id, editor.id, &changed).unwrap());
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), none);

        // Another user does not read it.
        save_namespace(&db, editor.id, &shop).unwrap();
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        assert_eq!(namespace_of(&db, other, editor.id).unwrap(), none);
    }

    #[test]
    fn creates_an_editor_on_the_namespace_chosen_with_its_connection() {
        let (db, user_id) = setup();
        let local = create_connection(&db, user_id, "local");
        let shop = Namespace::single("shop");

        let chosen = NewEditor {
            connection_id: Some(local),
            namespace: shop.clone(),
        };
        let editor = create(&db, user_id, &chosen).unwrap();
        assert_eq!(namespace_of(&db, user_id, editor.id).unwrap(), shop);

        // Without a connection, the namespace means nothing.
        let alone = NewEditor {
            connection_id: None,
            namespace: shop,
        };
        let editor = create(&db, user_id, &alone).unwrap();
        assert_eq!(
            namespace_of(&db, user_id, editor.id).unwrap(),
            Namespace::default()
        );
    }
}
