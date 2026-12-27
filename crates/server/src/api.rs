//! HTTP API of Prisme, in JSON, served by `axum`.
//!
//! Routes:
//!
//! | Method and path                     | Role                                                          |
//! |-------------------------------------|---------------------------------------------------------------|
//! | `GET /api/health`                   | Checks that the server answers.                               |
//! | `GET /api/engines`                  | Engines of Prisme: their flavors and capabilities.            |
//! | `GET /api/write-kinds`              | Statements under each write switch, with their flavors.       |
//! | `GET /api/connections`              | Lists the user's connections, without passwords.              |
//! | `POST /api/connections`             | Saves a connection, password encrypted.                       |
//! | `POST /api/connections/probe`       | Tests typed settings, before saving them.                     |
//! | `POST /api/connections/url`         | Fields of a connection URL pasted (see `connection_urls.rs`). |
//! | `PUT /api/connections/{id}`         | Changes a connection; empty password: unchanged (204).        |
//! | `DELETE /api/connections/{id}`      | Deletes a connection (204).                                   |
//! | `POST /api/connections/{id}/probe`  | Connects and returns the server's flavor and version.         |
//! | `POST /api/connections/{id}/copies` | Saves a copy; empty password: that of the copied connection (201). |
//! | `GET /api/connections/{id}/query`   | WebSocket: query session (see `query_session.rs`), closed with it. |
//! | `GET /api/connections/{id}/catalog` | Databases, tables and columns (see `navigator.rs`).           |
//! | `GET /api/settings`                 | Settings of the user: row limit (with the allowed choices), read-only sessions, retention of the console. |
//! | `PUT /api/settings`                 | Changes the settings, returns the updated settings.           |
//! | `GET /api/profile`                  | Profile of the user: names and email address.                 |
//! | `PUT /api/profile`                  | Changes the names, returns the profile.                       |
//! | `GET /api/display`                  | Display settings of the user: theme, active editor, console (`user_display.rs`). |
//! | `PUT /api/display`                  | Saves the display settings (204).                             |
//! | `POST /api/beautify`                | Beautifies SQL (keywords in capitals...).                     |
//! | `POST /api/analyze`                 | Analyses the editor's text (see `analyze.rs`).                |
//! | `GET /api/dialects/{flavor}/syntax` | Keywords of the dialect (`?version=`: those of the version) and lexical rules of its texts. |
//! | `GET /api/console/...`              | History of the queries, and its stream (see `console.rs`).    |
//! | `/api/exports...`                   | Exports of full results to CSV files (see `exports.rs`).      |
//! | `GET /` and any other path          | Files of the interface (see `web_assets.rs`).                 |

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use axum_extra::extract::Query;
use prisme_connectors::api::{Capabilities, Engine, Namespace, OpenOptions, SourceInfo};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use prisme_dialects::Dialect;
use prisme_dialects::analysis::CatalogNames;
use prisme_dialects::beautify::{BeautifyOptions, DEFAULT_INDENT_SIZE, beautify_with};
use prisme_dialects::classify::WriteKind;
use prisme_dialects::keywords::keywords;
use prisme_dialects::write_kinds::catalog;
use prisme_splitter::LexicalRules;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tracing::Instrument;
use ts_rs::TS;

use crate::analyze::{self, Analysis, AnalyzeRequest};
use crate::api_error::ApiError;
use crate::api_log;
use crate::auth::CurrentUser;
use crate::connection_urls;
use crate::connections::{
    self, ConnectionSummary, ConnectionsError, ImportRequest, NewConnection, ProbeRequest,
    SourceFolders,
};
use crate::console::{self, Action, ConsoleEvent};
use crate::documents;
use crate::editors;
use crate::error_detail::ErrorDetail;
use crate::exports::{self, Exports};
use crate::library;
use crate::master_key::MasterKey;
use crate::navigator;
use crate::new_files;
use crate::notebooks::{self, files::NotebookFiles};
use crate::profile::{self, Profile, ProfileUpdate};
use crate::query_session::{self, Source};
use crate::recorder::Recorder;
use crate::recorder::editor_tabs::EditorTabs;
use crate::recorder::notebook_cells::NotebookCells;
use crate::request_guard;
use crate::sessions::{Place, Sessions};
use crate::settings::{self, Settings, SettingsError, SettingsUpdate};
use crate::updater::{self, Updater};
use crate::user_display;
use crate::web_assets;

/// State shared by all the routes.
#[derive(Clone)]
pub(crate) struct AppState {
    /// Internal database. `rusqlite` is synchronous: one access at a time, in a blocking task.
    db: Arc<Mutex<Connection>>,
    /// Master key, to encrypt and decrypt the passwords.
    key: Arc<MasterKey>,
    /// Single user of the workstation mode (see `auth.rs`).
    pub local_user_id: i64,
    /// Query sessions of the editors, kept open beyond their WebSocket.
    pub sessions: Arc<Sessions>,
    /// Elements saved for the console, announced to the interfaces (`console.rs`).
    pub console: broadcast::Sender<ConsoleEvent>,
    /// Exports of full results to CSV files (`exports.rs`).
    pub exports: Arc<Exports>,
    /// Folders the sources read and write (`connections::load_target`).
    sources: Arc<SourceFolders>,
    /// Files of the results of the notebooks (`notebooks/files.rs`).
    pub notebooks: Arc<NotebookFiles>,
    /// Updates of Prisme: the newer versions published (`updater.rs`).
    pub updates: Arc<Updater>,
}

/// Folders of the data folder the server writes into.
pub(crate) struct Folders {
    /// Exports of full results (`exports::FOLDER`).
    pub exports: PathBuf,
    /// Files of the notebooks (`notebooks::files::FOLDER`).
    pub notebooks: PathBuf,
    /// Folders the sources read and write.
    pub sources: SourceFolders,
    /// Folder of the update (`updater::FOLDER_NAME`).
    pub updates: PathBuf,
}

impl Folders {
    /// Folders of the data folder `data_dir`.
    pub(crate) fn of(data_dir: &std::path::Path) -> Self {
        Self {
            exports: data_dir.join(exports::FOLDER),
            notebooks: data_dir.join(notebooks::files::FOLDER),
            sources: SourceFolders::of(data_dir),
            updates: data_dir.join(updater::FOLDER_NAME),
        }
    }

    /// Folders of the tests that neither export nor read a remote database:
    /// never created.
    #[cfg(test)]
    pub(crate) fn unused() -> Self {
        Self::of(&std::env::temp_dir().join("prisme-tests-without-files"))
    }
}

impl AppState {
    /// Builds the state from the open internal database, the key, the local
    /// user and the folders it writes into.
    pub(crate) fn new(
        db: Connection,
        key: MasterKey,
        local_user_id: i64,
        folders: Folders,
    ) -> Self {
        Self {
            db: Arc::new(Mutex::new(db)),
            key: Arc::new(key),
            local_user_id,
            sessions: Arc::default(),
            console: broadcast::Sender::new(console::EVENTS_CAPACITY),
            exports: Arc::new(Exports::new(folders.exports)),
            notebooks: Arc::new(NotebookFiles::new(folders.notebooks)),
            sources: Arc::new(folders.sources),
            updates: Arc::new(Updater::new(folders.updates)),
        }
    }

    /// Folders the sources read and write (`Folders::sources`).
    pub(crate) fn sources(&self) -> Arc<SourceFolders> {
        Arc::clone(&self.sources)
    }

    /// Internal database, for the console's writer: it must not write to the
    /// log on failure, as `with_db` does, since it saves the log itself.
    pub(crate) fn database(&self) -> Arc<Mutex<Connection>> {
        Arc::clone(&self.db)
    }

    /// Runs `task` on the internal database in a blocking task, outside `tokio`'s threads.
    pub(crate) async fn with_db<T, E, F>(&self, task: F) -> Result<T, ApiError>
    where
        F: FnOnce(&Connection, &MasterKey) -> Result<T, E> + Send + 'static,
        E: Into<ApiError>,
        T: Send + 'static,
    {
        let db = Arc::clone(&self.db);
        let key = Arc::clone(&self.key);
        tokio::task::spawn_blocking(move || {
            let db = db.lock().map_err(|_| {
                tracing::error!("internal database lock poisoned");
                ApiError::Internal
            })?;
            task(&db, &key).map_err(Into::into)
        })
        .await
        .map_err(|error| {
            tracing::error!("internal database task interrupted: {error}");
            ApiError::Internal
        })?
    }
}

/// Response to the creation of a resource.
#[derive(Serialize, TS)]
#[ts(export)]
struct Created {
    /// Id of the created resource.
    id: i64,
}

/// Version of Prisme, as returned by the API.
#[derive(Serialize, TS)]
#[ts(export)]
struct AppVersion {
    /// Version of the executable (`version` of `Cargo.toml`), for example `0.2.0`.
    version: &'static str,
}

/// Engine of Prisme, as returned by the API: what the interface tells of it
/// before any session, such as the switches of the writes that concern it.
#[derive(Serialize, TS)]
#[ts(export)]
struct EngineInfo {
    /// Engine.
    engine: Engine,
    /// Is it in this build?
    built: bool,
    /// Does it hold the results of the notebooks? Without it in the build,
    /// Prisme has no notebook.
    notebooks: bool,
    /// Flavors it serves, in the order of `Flavor::ALL`.
    flavors: Vec<Flavor>,
    /// What it can do.
    capabilities: Capabilities,
}

/// Statement under write switches, as the settings show it in the tooltip
/// of each switch (`crates/dialects/write_kinds.yaml`).
#[derive(Serialize, TS)]
#[ts(export)]
struct WriteKindStatement {
    /// Statement (`COPY … FROM`).
    statement: String,
    /// Switches it needs, all of them.
    kinds: Vec<WriteKind>,
    /// Flavors that have it, in the order of `Flavor::ALL`.
    flavors: Vec<Flavor>,
    /// Is it named by the title of its switch already?
    title: bool,
}

/// Builds the router of the API.
pub(crate) fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/version", get(version))
        .route("/api/engines", get(engines))
        .route("/api/write-kinds", get(write_kinds))
        .route(
            "/api/connections",
            get(list_connections).post(create_connection),
        )
        .route("/api/connections/probe", post(probe_settings))
        .route(
            "/api/connections/{id}",
            put(update_connection).delete(delete_connection),
        )
        .route("/api/connections/{id}/probe", post(probe_connection))
        .route("/api/connections/{id}/copies", post(copy_connection))
        .route("/api/connections/{id}/imports", post(import_database))
        .route("/api/connections/{id}/query", get(query_socket))
        .route(
            "/api/editors/{id}/session",
            get(editor_session).delete(close_editor_session),
        )
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/profile", get(get_profile).put(put_profile))
        .route("/api/beautify", post(beautify_sql))
        .route("/api/analyze", post(analyze_sql))
        .route("/api/dialects/{flavor}/syntax", get(dialect_syntax))
        .merge(connection_urls::routes())
        .merge(navigator::routes())
        .merge(console::routes())
        .merge(documents::routes())
        .merge(editors::routes())
        .merge(notebooks::routes())
        .merge(notebooks::runs::routes())
        .route(
            "/api/notebooks/{id}/sessions/{connection_id}",
            get(notebook_session),
        )
        .route("/api/notebooks/{id}/sessions/results", get(results_session))
        .merge(library::routes())
        .merge(user_display::routes())
        .merge(updater::routes())
        .merge(exports::routes())
        .fallback(web_assets::serve)
        .layer(middleware::from_fn(request_guard::local_only))
        // Outermost layer: the requests refused by the guard are written too.
        .layer(middleware::from_fn(api_log::requests))
        .with_state(state)
}

/// `GET /api/health`: answers `ok`.
async fn health() -> &'static str {
    "ok"
}

/// `GET /api/version`: version of Prisme, that of the executable, the engine:
/// the interface shows it beneath the name.
async fn version() -> Json<AppVersion> {
    Json(AppVersion {
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// `GET /api/engines`: each engine of Prisme, with its flavors and its
/// capabilities, in the order of `Engine::ALL`.
async fn engines() -> Json<Vec<EngineInfo>> {
    Json(
        Engine::ALL
            .into_iter()
            .map(|engine| EngineInfo {
                engine,
                built: engine.is_built(),
                notebooks: engine == notebooks::files::FLAVOR.engine(),
                flavors: Flavor::ALL
                    .into_iter()
                    .filter(|flavor| flavor.engine() == engine)
                    .collect(),
                capabilities: drivers::of(engine).capabilities(),
            })
            .collect(),
    )
}

/// `GET /api/write-kinds`: the statements of the catalog of the write
/// switches, in its order.
async fn write_kinds() -> Json<Vec<WriteKindStatement>> {
    Json(
        catalog()
            .iter()
            .map(|entry| WriteKindStatement {
                statement: entry.statement.clone(),
                kinds: entry.kinds.clone(),
                flavors: Flavor::ALL
                    .into_iter()
                    .filter(|flavor| entry.dialects.contains(&flavor.dialect()))
                    .collect(),
                title: entry.title,
            })
            .collect(),
    )
}

/// `GET /api/connections`: connections of the current user, without passwords.
async fn list_connections(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<ConnectionSummary>>, ApiError> {
    let summaries = state
        .with_db(move |db, _key| connections::list(db, user.id))
        .await?;
    Ok(Json(summaries))
}

/// Saves `connection` by `save`, once the empty databases it asks for are
/// created (`new_files`); they are removed again if it is not saved.
/// `save` returns `None` when the connection to change or copy does not
/// exist.
async fn save_with_files<T: Send + 'static>(
    state: &AppState,
    connection: NewConnection,
    save: impl FnOnce(&Connection, &MasterKey, &NewConnection) -> Result<Option<T>, ConnectionsError>
    + Send
    + 'static,
) -> Result<T, ApiError> {
    connection.validate()?;
    let files: new_files::NewFiles = new_files::create(&connection).await?;
    let saved = state
        .with_db(move |db, key| save(db, key, &connection))
        .await;
    match saved {
        Ok(Some(saved)) => Ok(saved),
        Ok(None) => {
            files.discard();
            Err(ApiError::NotFound)
        }
        Err(error) => {
            files.discard();
            Err(error)
        }
    }
}

/// `POST /api/connections`: saves a connection and returns its id (201).
async fn create_connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(new): Json<NewConnection>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let id = save_with_files(&state, new, move |db, key, new| {
        connections::insert(db, key, user.id, new).map(Some)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// `POST /api/connections/{id}/copies`: saves a copy of a connection of the
/// current user, with the settings received, and returns its id (201). An
/// empty password takes that of the copied connection.
async fn copy_connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(new): Json<NewConnection>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let id = save_with_files(&state, new, move |db, key, new| {
        connections::insert_copy(db, key, user.id, id, new)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// `PUT /api/connections/{id}`: changes a connection of the current user (204).
/// An empty password keeps the saved password.
async fn update_connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(changed): Json<NewConnection>,
) -> Result<StatusCode, ApiError> {
    save_with_files(&state, changed, move |db, key, changed| {
        let updated = connections::update(db, key, user.id, id, changed)?;
        Ok(updated.then_some(()))
    })
    .await?;
    // The sessions opened with the old settings close.
    state.sessions.stop_connection(id);
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/connections/{id}/imports`: downloads a remote database of a
/// connection of the current user into a new local file, within the limits
/// of their preferences, then makes that file its location; returns the
/// connection changed. Its sessions close, as after any change.
async fn import_database(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(request): Json<ImportRequest>,
) -> Result<Json<ConnectionSummary>, ApiError> {
    let user_id = user.id;
    let folders = state.sources();
    let alias = request.alias.clone();
    let import = state
        .with_db(move |db, _key| connections::import_of(db, user_id, id, &request, &folders))
        .await?
        .ok_or(ApiError::NotFound)?;
    prisme_connectors::location::import(&import.from, &import.to, &import.remote)
        .await
        .map_err(|error| {
            ApiError::BadRequest(ErrorDetail::Location {
                alias: alias.clone(),
                error,
            })
        })?;
    let to = import.to;
    let summary = state
        .with_db(move |db, _key| {
            if !connections::imported(db, user_id, id, &alias, &to)? {
                return Ok(None);
            }
            let summary = connections::list(db, user_id)?
                .into_iter()
                .find(|summary| summary.id == id);
            Ok::<_, ConnectionsError>(summary)
        })
        .await?
        .ok_or(ApiError::NotFound)?;
    state.sessions.stop_connection(id);
    Ok(Json(summary))
}

/// `DELETE /api/connections/{id}`: deletes a connection of the current user (204).
async fn delete_connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let deleted = state
        .with_db(move |db, _key| connections::delete(db, user.id, id))
        .await?;
    if deleted {
        state.sessions.stop_connection(id);
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

/// `GET /api/connections/{id}/query`: opens a query session over a
/// WebSocket, which closes with it (without a keep-alive delay).
async fn query_socket(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let user_id = user.id;
    let folders = state.sources();
    let (target, opening, name) = state
        .with_db(move |db, key| {
            let target = connections::load_target(db, key, user_id, id, &folders)?;
            let opening = settings::load(db, user_id)?.open_options();
            let name = connections::name_of(db, user_id, id)?;
            Ok::<_, ApiError>((target, opening, name))
        })
        .await?;
    let source = Source::new(Some(id), target.ok_or(ApiError::NotFound)?, opening, None);
    Ok(query_session::sized(upgrade).on_upgrade(move |socket| {
        let span = api_log::connection_span(id);
        let history = span.in_scope(|| console::connection_span(user_id, &name));
        async move {
            let on_end = Box::new(|| {});
            query_session::start(socket, state, user_id, source, None, Duration::ZERO, on_end);
        }
        .instrument(history)
        .instrument(span)
    }))
}

/// Namespace a session of an editor opens on, in place of the
/// connection's: the one `chosen` (`?namespace=`, an empty path for none),
/// else the last current namespace of the editor's sessions, if one was
/// `saved` (`editors::namespace_of`, empty if none); `None`: the
/// connection's.
fn opening_namespace(chosen: Option<Namespace>, saved: Namespace) -> Option<Namespace> {
    chosen.or_else(|| (!saved.is_empty()).then_some(saved))
}

/// Namespace chosen by `?namespace=`, a JSON array of names
/// (`["ventes","public"]`), `None` when absent.
///
/// # Errors
///
/// `BadRequest` when the parameter is not such an array.
fn chosen_namespace(text: Option<&str>) -> Result<Option<Namespace>, ApiError> {
    text.map(serde_json::from_str::<Namespace>)
        .transpose()
        .map_err(|error| {
            ApiError::BadRequest(ErrorDetail::InvalidMessage {
                cause: error.to_string(),
            })
        })
}

/// `GET /api/editors/{id}/session`: WebSocket, query session of an editor, on
/// the editor's connection; its results are saved. If the editor's session is
/// still open (page reloaded), the WebSocket reattaches to it; otherwise it
/// opens, kept after a disconnection for the delay set on the connection (see
/// `sessions.rs`). A session that opens does so on the database of
/// `?namespace=` when given, else on the last current namespace of the
/// editor's sessions (`opening_namespace`), else on the connection's.
async fn editor_session(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<SessionQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let user_id = user.id;
    let connection_id = state
        .with_db(move |db, _| editors::connection_of(db, user_id, id))
        .await?
        .ok_or(ApiError::NotFound)?
        .ok_or(ApiError::BadRequest(ErrorDetail::NoConnection))?;
    let chosen = chosen_namespace(query.namespace.as_deref())?;
    let folders = state.sources();
    let (target, minutes, opening, name, saved_namespace) = state
        .with_db(move |db, key| {
            let target = connections::load_target(db, key, user_id, connection_id, &folders)?;
            let minutes = connections::session_timeout(db, user_id, connection_id)?;
            let opening = settings::load(db, user_id)?.open_options();
            let name = connections::name_of(db, user_id, connection_id)?;
            let saved_namespace = editors::namespace_of(db, user_id, id)?;
            Ok::<_, ApiError>(
                target
                    .zip(minutes)
                    .map(|(target, minutes)| (target, minutes, opening, name, saved_namespace)),
            )
        })
        .await?
        .ok_or(ApiError::NotFound)?;
    let namespace = opening_namespace(chosen, saved_namespace);
    let source = Source::new(Some(connection_id), target, opening, namespace);
    let keep_alive = Duration::from_secs(u64::from(minutes) * 60);
    Ok(query_session::sized(upgrade).on_upgrade(move |socket| {
        let span = api_log::editor_span(id);
        let history = span.in_scope(|| console::editor_span(user_id, &name, id));
        async move {
            let sessions = Arc::clone(&state.sessions);
            let shared = Arc::clone(&source.shared);
            sessions.attach(
                Place::Editor(id),
                Some(connection_id),
                shared,
                socket,
                |socket, on_end| {
                    let recorder = Recorder::new(EditorTabs::new(state.clone(), id));
                    query_session::start(
                        socket,
                        state,
                        user_id,
                        source,
                        Some(recorder),
                        keep_alive,
                        on_end,
                    )
                },
            );
        }
        .instrument(history)
        .instrument(span)
    }))
}

/// `GET /api/notebooks/{id}/sessions/{connection_id}`: WebSocket, query
/// session of the cells of a notebook on a connection. It opens, reattaches
/// and stays open as that of an editor (`editor_session`); a notebook has one
/// per connection its cells use.
async fn notebook_session(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, connection_id)): Path<(i64, i64)>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let user_id = user.id;
    let folders = state.sources();
    let (target, minutes, opening, name) = state
        .with_db(move |db, key| {
            if !notebooks::cells::is_open(db, user_id, id)? {
                return Ok(None);
            }
            let target = connections::load_target(db, key, user_id, connection_id, &folders)?;
            let minutes = connections::session_timeout(db, user_id, connection_id)?;
            let opening = settings::load(db, user_id)?.open_options();
            let name = connections::name_of(db, user_id, connection_id)?;
            Ok::<_, ApiError>(
                target
                    .zip(minutes)
                    .map(|(target, minutes)| (target, minutes, opening, name)),
            )
        })
        .await?
        .ok_or(ApiError::NotFound)?;
    let source = Source::new(Some(connection_id), target, opening, None);
    let keep_alive = Duration::from_secs(u64::from(minutes) * 60);
    Ok(open_notebook_session(
        upgrade, state, user_id, id, source, name, keep_alive,
    ))
}

/// Time a session on the results of a notebook stays open without a page.
const RESULTS_KEEP_ALIVE: Duration = Duration::from_secs(10 * 60);

/// `GET /api/notebooks/{id}/sessions/results`: WebSocket, query session of the
/// cells that read the results of their notebook, on its file, which its first
/// session creates.
async fn results_session(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let user_id = user.id;
    let (opening, name) = state
        .with_db(move |db, _| {
            if !notebooks::cells::is_open(db, user_id, id)? {
                return Ok(None);
            }
            let opening = settings::load(db, user_id)?.open_options();
            let name = documents::name_of(db, id)?;
            Ok::<_, ApiError>(Some((opening, name)))
        })
        .await?
        .ok_or(ApiError::NotFound)?;
    let file = notebooks::files::open(&state, id, true)
        .await?
        .ok_or(ApiError::NotFound)?;
    let (target, opening) = file.source(opening);
    let source = Source::new(None, target, opening, None);
    Ok(open_notebook_session(
        upgrade,
        state,
        user_id,
        id,
        source,
        name,
        RESULTS_KEEP_ALIVE,
    ))
}

/// Opens the session of the cells of the notebook `id` on `source`, whose
/// queries the console names after `name`, or reattaches the WebSocket to the
/// one that is open.
fn open_notebook_session(
    upgrade: WebSocketUpgrade,
    state: AppState,
    user_id: i64,
    id: i64,
    source: Source,
    name: String,
    keep_alive: Duration,
) -> Response {
    query_session::sized(upgrade).on_upgrade(move |socket| {
        let connection_id = source.connection_id;
        let span = api_log::notebook_span(id, connection_id);
        let history = span.in_scope(|| console::connection_span(user_id, &name));
        async move {
            let sessions = Arc::clone(&state.sessions);
            let shared = Arc::clone(&source.shared);
            let place = Place::Notebook { id, connection_id };
            sessions.attach(place, connection_id, shared, socket, |socket, on_end| {
                let engine = source.target.engine;
                let cells = NotebookCells::new(state.clone(), id, connection_id, engine);
                query_session::start(
                    socket,
                    state,
                    user_id,
                    source,
                    Some(Recorder::new(cells)),
                    keep_alive,
                    on_end,
                )
            });
        }
        .instrument(history)
        .instrument(span)
    })
}

/// `DELETE /api/editors/{id}/session`: closes the query session of an editor
/// at once ("Déconnecter" of the object navigator): its running queries are
/// interrupted, its connection to the target server closed, and its
/// WebSocket with them. The editor keeps its connection: a new WebSocket
/// opens another session. Without an open session, nothing to close.
async fn close_editor_session(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let user_id = user.id;
    state
        .with_db(move |db, _| editors::connection_of(db, user_id, id))
        .await?
        .ok_or(ApiError::NotFound)?;
    state.sessions.stop_document(id);
    Ok(StatusCode::NO_CONTENT)
}

/// Beautified SQL.
#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct SqlText {
    /// SQL text, one or more queries.
    sql: String,
}

/// Names of the connection's catalog, as defined (with their case), for the
/// beautifier. Empty if the catalog is not loaded.
#[derive(Debug, Default, Deserialize, Serialize, TS)]
#[ts(export)]
#[serde(default)]
struct BeautifyCatalog {
    /// Databases.
    schemas: Vec<String>,
    /// Tables and views, all databases together.
    tables: Vec<String>,
    /// Columns, all tables together.
    columns: Vec<String>,
    /// Stored functions and procedures.
    routines: Vec<String>,
}

/// SQL to beautify, with the server's context.
#[derive(Deserialize, Serialize, TS)]
#[ts(export)]
struct BeautifyRequest {
    /// SQL text, one or more queries.
    sql: String,
    /// Names of the catalog: the names of the query take their spelling.
    #[serde(default)]
    #[ts(optional)]
    catalog: Option<BeautifyCatalog>,
    /// Flavor of the server, for its keywords; when absent, MySQL.
    #[serde(default)]
    #[ts(optional)]
    flavor: Option<Flavor>,
    /// Version announced by the server; when absent, all the dialect's keywords.
    #[serde(default)]
    #[ts(optional)]
    version: Option<String>,
    /// Width of an indentation level, in spaces (`settings::INDENT_SIZE`):
    /// that of the SQL editor; when absent, 4.
    #[serde(default)]
    #[ts(optional)]
    indent_size: Option<u8>,
}

/// `POST /api/beautify`: beautifies MySQL / MariaDB SQL (see `prisme_dialects::beautify`).
/// The work is CPU-bound: it runs in a blocking task, off the threads of `tokio`.
async fn beautify_sql(Json(request): Json<BeautifyRequest>) -> Result<Json<SqlText>, ApiError> {
    let indent_size = match request.indent_size {
        None => DEFAULT_INDENT_SIZE,
        Some(size) if settings::INDENT_SIZE.contains(&size) => size.into(),
        Some(_) => {
            return Err(ApiError::BadRequest(
                SettingsError::IndentSizeOutOfRange.detail(),
            ));
        }
    };
    let sql = tokio::task::spawn_blocking(move || {
        let catalog = request.catalog.unwrap_or_default();
        let names = CatalogNames {
            schemas: catalog.schemas,
            tables: catalog.tables,
            columns: catalog.columns,
            routines: catalog.routines,
        };
        let options = BeautifyOptions {
            dialect: request.flavor.map_or(Dialect::MySql, Flavor::dialect),
            version: request.version.as_deref(),
            catalog: &names,
            indent_size,
        };
        beautify_with(&request.sql, options)
    })
    .await
    .map_err(|error| {
        tracing::error!("beautify task interrupted: {error}");
        ApiError::Internal
    })?;
    Ok(Json(SqlText { sql }))
}

/// Namespace to open an editor's session on.
#[derive(Debug, Deserialize)]
struct SessionQuery {
    /// Namespace selected on connection, a JSON array of names
    /// (`chosen_namespace`); when absent, the last current namespace of the
    /// editor's sessions, else that of the connection.
    namespace: Option<String>,
}

/// Server version whose keywords are wanted.
#[derive(Debug, Deserialize)]
struct KeywordsQuery {
    /// Version announced by the server (`10.11.11-MariaDB`); when absent, all the words.
    version: Option<String>,
}

/// What the editor's highlighting reads of a dialect: its keywords, in
/// capitals, by category (`crates/dialects/keywords/*.yaml` files), which it
/// sorts into its word classes, and the lexical rules of its texts, which the
/// splitter follows too.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct DialectSyntax {
    /// Reserved words.
    reserved: Vec<String>,
    /// Non-reserved keywords.
    keywords: Vec<String>,
    /// Column types.
    types: Vec<String>,
    /// Words that designate a value (`NULL`, `CURRENT_DATE`...).
    literals: Vec<String>,
    /// Lexical rules of the texts: comments, quotes, escapes.
    lexical: LexicalRules,
}

/// `GET /api/dialects/{flavor}/syntax`: keywords of the dialect, limited to
/// those of the requested version, and lexical rules of its texts.
async fn dialect_syntax(
    Path(flavor): Path<Flavor>,
    Query(query): Query<KeywordsQuery>,
) -> Json<DialectSyntax> {
    let dialect = flavor.dialect();
    let words = keywords(dialect, query.version.as_deref());
    Json(DialectSyntax {
        reserved: words.reserved,
        keywords: words.keywords,
        types: words.types,
        literals: words.literals,
        lexical: *dialect.lexical_rules(),
    })
}

/// `POST /api/analyze`: analyses the editor's text (see `analyze.rs`), in a
/// blocking task: the text is parsed on each pause of the typing.
async fn analyze_sql(Json(request): Json<AnalyzeRequest>) -> Result<Json<Analysis>, ApiError> {
    let analysis = tokio::task::spawn_blocking(move || analyze::analyze(&request))
        .await
        .map_err(|error| {
            tracing::error!("analysis task interrupted: {error}");
            ApiError::Internal
        })?;
    Ok(Json(analysis))
}

/// `GET /api/settings`: settings of the current user.
async fn get_settings(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Settings>, ApiError> {
    let settings = state
        .with_db(move |db, _key| settings::load(db, user.id))
        .await?;
    Ok(Json(settings))
}

/// `PUT /api/settings`: changes the settings of the current user and returns them.
async fn put_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(update): Json<SettingsUpdate>,
) -> Result<Json<Settings>, ApiError> {
    let settings = state
        .with_db(move |db, _key| settings::update(db, user.id, &update))
        .await?;
    Ok(Json(settings))
}

/// `GET /api/profile`: profile of the current user.
async fn get_profile(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Profile>, ApiError> {
    let profile = state
        .with_db(move |db, _key| profile::load(db, user.id))
        .await?;
    Ok(Json(profile))
}

/// `PUT /api/profile`: changes the names of the current user and returns the profile.
async fn put_profile(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(update): Json<ProfileUpdate>,
) -> Result<Json<Profile>, ApiError> {
    let profile = state
        .with_db(move |db, _key| profile::update(db, user.id, &update))
        .await?;
    Ok(Json(profile))
}

/// `POST /api/connections/probe`: connects with typed settings, not saved yet,
/// and returns the server's identity.
async fn probe_settings(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(request): Json<ProbeRequest>,
) -> Result<Json<SourceInfo>, ApiError> {
    let user_id = user.id;
    let name = request.connection.name.clone();
    let folders = state.sources();
    let saved_id = request.saved_id;
    let (target, read_only_sessions) = state
        .with_db(move |db, key| {
            let target = connections::probe_target(db, key, user_id, request, &folders)?;
            let read_only = settings::load(db, user_id)?.read_only_session;
            Ok::<_, ApiError>(target.map(|target| (target, read_only)))
        })
        .await?
        .ok_or(ApiError::NotFound)?;

    let span = console::sql_span(user_id, &name, None, Action::Probe);
    let options = state
        .sessions
        .for_typed(target.engine, saved_id, read_only_sessions);
    let probing = drivers::of(target.engine).probe(&target, options);
    Ok(Json(probing.instrument(span).await?))
}

/// `POST /api/connections/{id}/probe`: connects to the server and returns its identity.
async fn probe_connection(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<SourceInfo>, ApiError> {
    let user_id = user.id;
    let folders = state.sources();
    let (target, name, read_only_sessions) = state
        .with_db(move |db, key| {
            let target = connections::load_target(db, key, user_id, id, &folders)?;
            let name = connections::name_of(db, user_id, id)?;
            let read_only = settings::load(db, user_id)?.read_only_session;
            Ok::<_, ApiError>(target.map(|target| (target, name, read_only)))
        })
        .await?
        .ok_or(ApiError::NotFound)?;

    let span = console::sql_span(user_id, &name, None, Action::Probe);
    let (target, options) =
        state
            .sessions
            .for_editor(None, id, target, OpenOptions::default(), read_only_sessions);
    let probing = drivers::of(target.engine).probe(&target, options);
    let info = probing.instrument(span).await?;
    let server = info.clone();
    state
        .with_db(move |db, _| connections::remember_server(db, user_id, id, &server))
        .await?;
    Ok(Json(info))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::store;

    fn test_app() -> Router {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        router(state)
    }

    /// Sends a request to the application and returns the status and the JSON body (Null if empty or text).
    async fn send(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("host", "localhost:8484")
            .body(body.map_or_else(Body::empty, |json| Body::from(json.to_string())))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    fn connection_json(name: &str, port: u16) -> Value {
        json!({
            "name": name,
            "engine": "mysql",
            "settings": {
                "family": "server",
                "host": "127.0.0.1",
                "port": port,
                "username": "root",
                "password": "secret",
            },
        })
    }

    #[tokio::test]
    async fn health_answers() {
        let (status, _) = send(&test_app(), "GET", "/api/health", None).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn answers_the_engines_with_their_flavors_and_capabilities() {
        let (status, body) = send(&test_app(), "GET", "/api/engines", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body[0]["engine"], "mysql");
        assert_eq!(body[0]["flavors"], serde_json::json!(["mysql", "mariadb"]));
        assert_eq!(body[1]["engine"], "postgresql");
        assert_eq!(body[1]["flavors"], serde_json::json!(["postgresql"]));
        assert_eq!(body[2]["engine"], "clickhouse");
        assert_eq!(body[2]["flavors"], serde_json::json!(["clickhouse"]));
        assert_eq!(body[3]["engine"], "sqlite");
        let notebooks: Vec<_> = body
            .as_array()
            .unwrap()
            .iter()
            .filter(|engine| engine["notebooks"] == true)
            .map(|engine| &engine["flavors"])
            .collect();
        assert_eq!(notebooks, [&serde_json::json!(["duckdb"])]);
        let kinds = body[3]["capabilities"]["write_kinds"].as_array().unwrap();
        assert!(kinds.contains(&serde_json::json!("attach")));
        assert!(!kinds.contains(&serde_json::json!("truncate_table")));
    }

    #[tokio::test]
    async fn answers_the_statements_of_the_write_switches() {
        let (status, body) = send(&test_app(), "GET", "/api/write-kinds", None).await;
        assert_eq!(status, StatusCode::OK);
        let tablespace = body
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["statement"] == "CREATE UNDO TABLESPACE")
            .unwrap();
        assert_eq!(
            tablespace["kinds"],
            serde_json::json!(["create_tablespace"])
        );
        assert_eq!(tablespace["flavors"], serde_json::json!(["mysql"]));
        assert_eq!(tablespace["title"], false);
    }

    #[tokio::test]
    async fn answers_the_version_of_the_executable() {
        let (status, body) = send(&test_app(), "GET", "/api/version", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn answers_the_state_of_the_updates_before_any_check() {
        let (status, body) = send(&test_app(), "GET", "/api/update", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["current"], env!("CARGO_PKG_VERSION"));
        assert_eq!(
            body["platform"],
            format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
        );
        assert_eq!(body["enabled"], true);
        assert_eq!(body["checked_at"], 0);
        assert_eq!(body["available"], serde_json::Value::Null);
    }

    #[tokio::test]
    async fn keeps_the_settings_of_the_update() {
        let app = test_app();
        let (_, body) = send(&app, "GET", "/api/update/settings", None).await;
        assert_eq!(
            body,
            serde_json::json!({
                "check": true,
                "mode": "offer",
                "ignored_version": "",
                "seen_version": ""
            })
        );
        let changed = serde_json::json!({
            "check": false,
            "mode": "auto",
            "ignored_version": "0.21.0",
            "seen_version": "0.20.0"
        });
        let (status, _) = send(&app, "PUT", "/api/update/settings", Some(changed.clone())).await;
        assert_eq!(status, StatusCode::OK);
        let (_, body) = send(&app, "GET", "/api/update/settings", None).await;
        assert_eq!(body, changed);
    }

    #[tokio::test]
    async fn refuses_an_ignored_version_that_is_no_version() {
        let refused = serde_json::json!({
            "check": true,
            "mode": "offer",
            "ignored_version": "latest",
            "seen_version": ""
        });
        let (status, _) = send(&test_app(), "PUT", "/api/update/settings", Some(refused)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn unknown_api_path_is_not_found() {
        // The fallback to the interface's files does not hide a missing route.
        let (status, _) = send(&test_app(), "GET", "/api/absent", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn saves_an_editor_in_a_folder_of_the_library() {
        let app = test_app();
        let (_, created) = send(&app, "POST", "/api/editors", Some(json!({}))).await;
        let id = created["id"].as_i64().unwrap();
        let (status, folder) = send(
            &app,
            "POST",
            "/api/library/folders",
            Some(json!({ "name": "Ventes", "parent_id": null })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let card = json!({
            "name": "Top",
            "description": "",
            "folder_id": folder["id"],
            "badges": ["rapport"],
        });
        let (status, _) = send(
            &app,
            "PUT",
            &format!("/api/documents/{id}/save"),
            Some(card),
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, editors) = send(&app, "GET", "/api/documents", None).await;
        assert_eq!(editors[0]["saved"], true);
        let (_, library) = send(&app, "GET", "/api/library", None).await;
        assert_eq!(library["documents"][0]["folder_id"], folder["id"]);
        assert_eq!(library["badges"][0]["name"], "rapport");

        // A folder that holds an editor stays: 409.
        let folder_uri = format!("/api/library/folders/{}", folder["id"]);
        let (status, error) = send(&app, "DELETE", &folder_uri, None).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["detail"]["code"], "library_folder_not_empty");

        let (status, _) = send(&app, "DELETE", &format!("/api/documents/{id}/save"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(&app, "DELETE", &folder_uri, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(&app, "DELETE", "/api/documents/999/save", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn creates_renames_closes_and_reopens_editors() {
        let app = test_app();
        let (status, created) = send(&app, "POST", "/api/editors", Some(json!({}))).await;
        assert_eq!(status, StatusCode::CREATED);
        let id = created["id"].as_i64().unwrap();
        let uri = format!("/api/editors/{id}");
        let change = json!({ "name": "Sales", "sql": "SELECT 1", "connection_id": null });
        let (status, _) = send(&app, "PUT", &uri, Some(change)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, editors) = send(&app, "GET", "/api/documents", None).await;
        assert_eq!(editors[0]["name"], "Sales");

        assert_eq!(editors[0]["kind"], "editor");

        let document = format!("/api/documents/{id}");
        let (status, _) = send(&app, "DELETE", &document, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, library) = send(&app, "GET", "/api/library", None).await;
        assert_eq!(library["documents"][0]["name"], "Sales");
        assert_eq!(library["documents"][0]["open"], false);
        let (status, _) = send(&app, "POST", &format!("{document}/reopen"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, editors) = send(&app, "GET", "/api/documents", None).await;
        assert_eq!(editors.as_array().unwrap().len(), 1);

        // Without a chosen connection, the editor has no session.
        let (status, _) = send(&app, "GET", &format!("{uri}/session"), None).await;
        assert_ne!(status, StatusCode::OK);
        // Closing its session: nothing to close, but the editor exists.
        let (status, _) = send(&app, "DELETE", &format!("{uri}/session"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(&app, "DELETE", "/api/editors/999/session", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn saves_the_text_of_an_editor_up_to_the_size_of_the_settings() {
        let app = test_app();
        let (_, created) = send(&app, "POST", "/api/editors", Some(json!({}))).await;
        let uri = format!("/api/editors/{}", created["id"]);
        let megabyte = crate::settings::MEGABYTE;
        let save = |bytes: usize| {
            // Quotes, escaped in JSON: the body is twice as large as the text.
            json!({ "name": "big", "sql": "\"".repeat(bytes), "connection_id": null })
        };

        // Above the default limit of axum (2,097,152 bytes of body), within
        // the default setting (10 MB of text).
        let (status, _) = send(&app, "PUT", &uri, Some(save(3 * megabyte))).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(&app, "PUT", &uri, Some(save(10 * megabyte))).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, refused) = send(&app, "PUT", &uri, Some(save(10 * megabyte + 1))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            refused["detail"],
            json!({ "code": "editor_text_too_large", "bytes": 10 * megabyte + 1, "max_megabytes": 10 })
        );
        let (_, editors) = send(&app, "GET", "/api/documents", None).await;
        assert_eq!(
            editors[0]["sql"].as_str().map(str::len),
            Some(10 * megabyte)
        );

        // The largest setting, its text escaped twice over in the body.
        let (_, mut settings) = send(&app, "GET", "/api/settings", None).await;
        settings["editor_max_megabytes"] = json!(50);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(settings)).await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = send(&app, "PUT", &uri, Some(save(50 * megabyte))).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, refused) = send(&app, "PUT", &uri, Some(save(50 * megabyte + 1))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["detail"]["code"], "editor_text_too_large");

        // A body beyond the limit of the route is refused by axum.
        let (status, _) = send(&app, "PUT", &uri, Some(save(51 * megabyte))).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn sends_the_saved_rows_of_a_tab_chunk_by_chunk() {
        use crate::editors::{self, NewEditor};

        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let editor = editors::create(&db, user_id, &NewEditor::default()).unwrap();
        let tab = editors::start_batch(&db, editor.id, &[(0, "SELECT 1".into())]).unwrap()[0].id;
        editors::save_chunk(&db, tab, 0, 0, r#"[["1",null]]"#).unwrap();
        let state = AppState::new(db, MasterKey::generate(), user_id, Folders::unused());
        let app = router(state);

        let uri = format!("/api/editors/{}/results", editor.id);
        let (status, tabs) = send(&app, "GET", &uri, None).await;
        assert_eq!((status, &tabs[0]["chunks"]), (StatusCode::OK, &json!(1)));
        assert!(tabs[0].get("rows").is_none());
        let (status, rows) = send(&app, "GET", &format!("/api/results/{tab}/chunks/0"), None).await;
        assert_eq!((status, rows), (StatusCode::OK, json!([["1", null]])));
        let (status, _) = send(&app, "GET", &format!("/api/results/{tab}/chunks/1"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn gives_the_syntax_of_a_dialect_and_version() {
        let app = test_app();
        let (status, all) = send(&app, "GET", "/api/dialects/mysql/syntax", None).await;
        assert_eq!(status, StatusCode::OK);
        let has = |body: &Value, category: &str, word: &str| {
            body[category].as_array().unwrap().contains(&json!(word))
        };
        assert!(has(&all, "reserved", "SELECT") && has(&all, "reserved", "WINDOW"));
        assert!(has(&all, "types", "VARCHAR") && has(&all, "literals", "NULL"));
        assert_eq!(all["lexical"]["hash_comments"], true);
        assert_eq!(all["lexical"]["identifier_quotes"], "`");

        // MySQL 5.7: the reserved words that appeared with MySQL 8.0 are not kept.
        let uri = "/api/dialects/mysql/syntax?version=5.7.44";
        let (_, old) = send(&app, "GET", uri, None).await;
        assert!(has(&old, "reserved", "SELECT") && !has(&old, "reserved", "WINDOW"));

        let (status, _) = send(&app, "GET", "/api/dialects/mariadb/syntax", None).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn create_then_list_without_password() {
        let app = test_app();

        let (status, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert!(created["id"].is_i64());

        let (status, list) = send(&app, "GET", "/api/connections", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list[0]["name"], "prod");
        assert!(!list.to_string().contains("secret"));
    }

    #[tokio::test]
    async fn delete_then_not_found() {
        let app = test_app();
        let (_, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        let uri = format!("/api/connections/{}", created["id"]);

        let (status, _) = send(&app, "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = send(&app, "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_connection_in_use_is_kept_and_names_its_documents() {
        let app = test_app();
        let (_, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        let id = &created["id"];
        let uri = format!("/api/connections/{id}");
        let new = json!({ "connection_id": id, "namespace": [] });
        let (_, editor) = send(&app, "POST", "/api/editors", Some(new)).await;
        let editor_uri = format!("/api/editors/{}", editor["id"]);
        let mut changed = json!({ "name": "Sales", "sql": "SELECT 1", "connection_id": id });
        send(&app, "PUT", &editor_uri, Some(changed.clone())).await;

        let (status, refused) = send(&app, "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(refused["detail"]["code"], "connection_in_use");
        assert_eq!(refused["detail"]["documents"], json!(["Sales"]));

        // Another connection for the editor, here none: the deletion goes on.
        changed["connection_id"] = json!(null);
        send(&app, "PUT", &editor_uri, Some(changed)).await;
        let (status, _) = send(&app, "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn copy_then_list() {
        let app = test_app();
        let (_, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        let mut copy = connection_json("prod (copie)", 3306);
        copy["settings"]["password"] = json!("");
        let uri = format!("/api/connections/{}/copies", created["id"]);

        let (status, copied) = send(&app, "POST", &uri, Some(copy.clone())).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_ne!(copied["id"], created["id"]);
        let (_, list) = send(&app, "GET", "/api/connections", None).await;
        assert_eq!(list[1]["name"], "prod (copie)");

        copy["name"] = json!("other");
        let (status, _) = send(&app, "POST", "/api/connections/999/copies", Some(copy)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_then_list() {
        let app = test_app();
        let (_, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        let uri = format!("/api/connections/{}", created["id"]);

        let (status, _) = send(&app, "PUT", &uri, Some(connection_json("staging", 3307))).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, list) = send(&app, "GET", "/api/connections", None).await;
        assert_eq!(list[0]["name"], "staging");
        assert_eq!(list[0]["settings"]["family"], "server");
        assert_eq!(list[0]["settings"]["port"], 3307);

        let (status, _) = send(
            &app,
            "PUT",
            "/api/connections/999",
            Some(connection_json("other", 3306)),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn probe_of_an_unknown_saved_connection_gives_not_found() {
        let mut connection = connection_json("prod", 3306);
        connection["settings"]["password"] = json!("");
        let (status, _) = send(
            &test_app(),
            "POST",
            "/api/connections/probe",
            Some(json!({ "connection": connection, "saved_id": 999 })),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn duplicate_name_gives_conflict() {
        let app = test_app();
        send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;

        let (status, body) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("prod", 3306)),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"].as_str().unwrap().contains("prod"));
    }

    #[tokio::test]
    async fn invalid_input_gives_bad_request() {
        let (status, body) = send(
            &test_app(),
            "POST",
            "/api/connections",
            Some(connection_json("", 3306)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().starts_with("name"));
    }

    #[tokio::test]
    async fn beautifies_sql() {
        let (status, body) = send(
            &test_app(),
            "POST",
            "/api/beautify",
            Some(json!({ "sql": "select a from t" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["sql"], "SELECT ALL a\nFROM t");
    }

    #[tokio::test]
    async fn beautifies_with_the_indentation_of_the_editor() {
        let request =
            |indent_size: u8| json!({ "sql": "select a, b from t", "indent_size": indent_size });
        let (status, body) = send(&test_app(), "POST", "/api/beautify", Some(request(2))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["sql"], "SELECT ALL\n  a,\n  b\nFROM t");

        let (status, _) = send(&test_app(), "POST", "/api/beautify", Some(request(9))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn beautifies_names_in_their_catalog_case() {
        let request = json!({
            "sql": "select now(), myfunction(ID) from CLIENTS",
            "catalog": { "tables": ["Clients"], "columns": ["id"], "routines": ["MyFunction"] },
            "flavor": "mariadb",
            "version": "10.11.11-MariaDB",
        });
        let (status, body) = send(&test_app(), "POST", "/api/beautify", Some(request)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body["sql"],
            "SELECT ALL\n    NOW(),\n    MyFunction(id)\nFROM Clients"
        );
    }

    #[tokio::test]
    async fn settings_round_trip() {
        let app = test_app();

        let (status, settings) = send(&app, "GET", "/api/settings", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(settings["row_limit"], 1000);
        assert_eq!(
            settings["row_limit_choices"],
            json!([1000, 2000, 5000, 10000, 50000])
        );
        assert_eq!(settings["read_only_session"], true);
        assert_eq!(settings["allowed_writes"], json!([]));
        // Every guard on by default.
        assert_eq!(settings["qualified_names"].as_array().unwrap().len(), 7);
        assert_eq!(settings["history_retention_days"], 30);
        assert_eq!(settings["debug_retention_days"], 30);
        assert_eq!(settings["closed_editors_retention_days"], 1);
        assert_eq!(settings["indent_size"], 4);
        assert_eq!(settings["editor_save_ms"], 1000);
        assert_eq!(settings["editor_max_megabytes"], 10);
        assert_eq!(settings["concat_max_bytes"], 1000);
        assert_eq!(settings["pivot_refresh_ms"], 1000);
        assert_eq!(settings["remote_max_megabytes"], 1000);
        assert_eq!(settings["language"], "");

        let update = |row_limit: u32, history_retention_days: u16| {
            json!({
                "row_limit": row_limit,
                "read_only_session": false,
                "allowed_writes": ["delete", "insert"],
                "qualified_names": ["truncate_table", "drop_table"],
                "history_retention_days": history_retention_days,
                "debug_retention_days": 7,
                "closed_editors_retention_days": 3,
                "indent_size": 2,
                "editor_save_ms": 1500,
                "editor_max_megabytes": 20,
                "concat_max_bytes": 4000,
                "pivot_refresh_ms": 2500,
                "remote_connect_timeout_seconds": 10,
                "remote_download_timeout_minutes": 5,
                "remote_max_megabytes": 1000,
                "remote_cache_days": 30,
                "time_zone": "Europe/Paris",
                "zoned_text": "utc",
                "language": "es",
                "notebook_sql_lines": 12,
                "notebook_result_rows": 9,
                "notebook_width_percent": 80,
                "notebook_link_levels": 6,
                "notebook_link_gap": 4,
                "charts": { "values": { "line.width": 3 }, "palettes": [] },
            })
        };
        let (status, settings) = send(&app, "PUT", "/api/settings", Some(update(10000, 90))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(settings["row_limit"], 10000);
        assert_eq!(settings["read_only_session"], false);
        assert_eq!(settings["time_zone"], "Europe/Paris");
        assert_eq!(settings["zoned_text"], "utc");
        assert_eq!(settings["language"], "es");
        assert_eq!(settings["notebook_sql_lines"], 12);
        assert_eq!(settings["notebook_result_rows"], 9);
        assert_eq!(settings["notebook_width_percent"], 80);
        assert_eq!(settings["notebook_link_levels"], 6);
        assert_eq!(settings["notebook_link_gap"], 4);
        assert_eq!(settings["charts"]["values"]["line.width"], 3.0);
        assert_eq!(settings["allowed_writes"], json!(["insert", "delete"]));
        // In the order of the kinds, the others switched off.
        assert_eq!(
            settings["qualified_names"],
            json!(["drop_table", "truncate_table"])
        );
        assert_eq!(settings["history_retention_days"], 90);
        assert_eq!(settings["debug_retention_days"], 7);
        assert_eq!(settings["closed_editors_retention_days"], 3);
        assert_eq!(settings["indent_size"], 2);
        assert_eq!(settings["editor_save_ms"], 1500);
        assert_eq!(settings["editor_max_megabytes"], 20);
        assert_eq!(settings["concat_max_bytes"], 4000);
        assert_eq!(settings["pivot_refresh_ms"], 2500);

        let (status, _) = send(&app, "PUT", "/api/settings", Some(update(3, 90))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(update(1000, 0))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut wide = update(1000, 90);
        wide["indent_size"] = json!(9);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(wide)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut large = update(1000, 90);
        large["editor_max_megabytes"] = json!(51);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(large)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut short = update(1000, 90);
        short["concat_max_bytes"] = json!(99);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(short)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut foreign = update(1000, 90);
        foreign["language"] = json!("fr-CA");
        let (status, _) = send(&app, "PUT", "/api/settings", Some(foreign)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut fast = update(1000, 90);
        fast["pivot_refresh_ms"] = json!(199);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(fast)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut hasty = update(1000, 90);
        hasty["editor_save_ms"] = json!(99);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(hasty)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut patient = update(1000, 90);
        patient["remote_connect_timeout_seconds"] = json!(301);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(patient)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let mut unknown = update(1000, 90);
        unknown["allowed_writes"] = json!(["schemas"]);
        let (status, _) = send(&app, "PUT", "/api/settings", Some(unknown)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn probe_unknown_connection_gives_not_found() {
        let (status, _) = send(&test_app(), "POST", "/api/connections/42/probe", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn probe_unreachable_server_gives_bad_gateway() {
        let app = test_app();
        // Port 1: no server listens there, the connection is refused.
        let (_, created) = send(
            &app,
            "POST",
            "/api/connections",
            Some(connection_json("closed", 1)),
        )
        .await;
        let uri = format!("/api/connections/{}/probe", created["id"]);

        let (status, _) = send(&app, "POST", &uri, None).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
    }

    #[test]
    fn a_session_opens_on_the_chosen_namespace_then_on_the_saved_one() {
        let shop = Namespace::single("shop");
        let chosen = Some(Namespace(vec!["ventes".to_string(), "public".to_string()]));
        assert_eq!(opening_namespace(chosen.clone(), shop.clone()), chosen);
        assert_eq!(
            opening_namespace(Some(Namespace::default()), shop.clone()),
            Some(Namespace::default())
        );
        assert_eq!(opening_namespace(None, shop.clone()), Some(shop));
        assert_eq!(opening_namespace(None, Namespace::default()), None);
    }

    #[test]
    fn reads_the_chosen_namespace_as_a_json_array() {
        assert_eq!(chosen_namespace(None).unwrap(), None);
        assert_eq!(
            chosen_namespace(Some(r#"["ventes","public"]"#)).unwrap(),
            Some(Namespace(vec!["ventes".to_string(), "public".to_string()]))
        );
        assert_eq!(
            chosen_namespace(Some("[]")).unwrap(),
            Some(Namespace::default())
        );
        assert!(chosen_namespace(Some("shop")).is_err());
    }
}
