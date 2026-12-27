//! Object navigator: catalog of a saved connection, sent progressively.
//!
//! Route: `GET /api/connections/{id}/catalog`. The response is a stream of
//! JSON lines (`application/x-ndjson`), one `CatalogEvent` message per line,
//! sent as soon as it is ready:
//!
//! 1. `namespaces`: all the namespaces of the source (databases of a server),
//!    with the identity of the source (also remembered on the connection,
//!    for the navigator's badge), whose capabilities tell the levels of the
//!    namespaces and the kinds of objects;
//! 2. `objects`: objects of each namespace (tables, views, routines,
//!    events...), namespace by namespace, after those of the outer levels
//!    the engine defines objects at (`Capabilities::object_depths`): the
//!    server itself (the empty namespace: databases, roles, tablespaces of
//!    PostgreSQL) and its database (extensions...);
//! 3. `details`: columns, indexes, foreign keys and triggers of the tables,
//!    namespace by namespace;
//! 4. `done`, or `error` if a read fails.
//!
//! The interface therefore shows the namespaces almost at once, then the
//! objects and their details as they arrive. `?editor=` names the editor
//! whose navigator reads the catalog: its queries go to the console of that
//! editor, and its connection opens on the databases of the session of that
//! editor, its databases in memory and those it attached
//! (`query_session::Shared`). The namespace chosen in the connection is read first, those the
//! source provides itself (`information_schema`, `mysql`...) last.
//!
//! `?database=` opens the connection on another database of the server than
//! that of its settings: an engine that binds the database to its
//! connection (PostgreSQL) only reads the catalog of that one, and the
//! navigator reads each database it opens this way.
//!
//! Route: `GET /api/connections/{id}/namespaces`. Only the namespaces of the
//! source and its identity, in one JSON answer (`NamespaceList`), without
//! their objects: what a menu that opens an editor on one of them needs;
//! `?database=` as for the catalog.

use std::convert::Infallible;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::stream;
use prisme_connectors::api::{
    Capabilities, CatalogReader, ConnectorError, Namespace, OpenOptions, Session, Settings,
    SourceInfo, Target,
};
use prisme_connectors::catalog::{NamespaceInfo, ObjectInfo, TableDetails};
use prisme_connectors::drivers;
use prisme_connectors::flavor::Flavor;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{Instrument, Span};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::connections;
use crate::console::{self, Action};
use crate::error_detail::ErrorDetail;
use crate::settings;

mod extensions;
mod folder_files;

/// Number of messages waiting to be sent beyond which reading waits.
const BUFFER: usize = 16;

/// Message of the catalog stream.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum CatalogEvent {
    /// All the namespaces, in alphabetical order, and the identity of the
    /// source, boxed: the other messages are much smaller.
    Namespaces {
        source: Box<SourceInfo>,
        namespaces: Vec<NamespaceInfo>,
    },
    /// Objects of a namespace: tables, views, routines, events...
    Objects {
        namespace: Namespace,
        objects: Vec<ObjectInfo>,
    },
    /// Details of the tables of a namespace: columns, indexes, foreign keys,
    /// triggers.
    Details {
        namespace: Namespace,
        tables: Vec<TableDetails>,
    },
    /// Failure of a read; the stream goes on with the next namespace. The
    /// English message of the logs, and the detail for the interface.
    Error {
        message: String,
        detail: ErrorDetail,
    },
    /// End of the catalog.
    Done,
}

/// Editor whose navigator reads a catalog, and the database it reads, from
/// the query string (`editor=3&database=sales`).
#[derive(Debug, Default, Deserialize)]
struct CatalogQuery {
    /// Id of the editor; absent, the queries go outside the editors.
    editor: Option<i64>,
    /// Database of the server to read; absent, that of the settings.
    database: Option<String>,
}

/// Database of the server that the namespaces of a source are read from,
/// from the query string (`database=sales`).
#[derive(Debug, Default, Deserialize)]
struct NamespacesQuery {
    /// Database of the server to read; absent, that of the settings.
    database: Option<String>,
}

/// Routes of the navigator, to merge into the API router.
pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/connections/{id}/catalog", get(stream_catalog))
        .route("/api/connections/{id}/namespaces", get(list_namespaces))
        .merge(folder_files::routes())
        .merge(extensions::routes())
}

/// `GET /api/connections/{id}/catalog`: stream of the server's catalog.
///
/// The connection to the target server opens before the stream starts: a
/// connection failure stays an HTTP error response (502, 504).
async fn stream_catalog(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<CatalogQuery>,
) -> Result<Response, ApiError> {
    let user_id = user.id;
    let Opened {
        target,
        mut connection,
        span,
    } = prepare(&state, user_id, id, query.editor)
        .await?
        .on_database(query.database)
        .open()
        .await?;
    let driver = drivers::of(target.engine);
    let server = connection.info().clone();
    let remembered = server.clone();
    state
        .with_db(move |db, _| connections::remember_server(db, user_id, id, &remembered))
        .await?;

    let (sender, receiver) = mpsc::channel(BUFFER);
    let preferred = driver.namespace(&target);
    tokio::spawn(
        async move {
            read_catalog(
                connection.catalog().as_mut(),
                preferred.as_ref(),
                server,
                &sender,
            )
            .await;
            connection.close().await;
        }
        .instrument(span),
    );

    let lines = stream::unfold(receiver, |mut receiver| async move {
        let event = receiver.recv().await?;
        let json = serde_json::to_string(&event)
            .expect("a navigator event always serialises: its fields are plain data");
        let line = format!("{json}\n");
        Some((Ok::<_, Infallible>(line), receiver))
    });
    Ok((
        [(CONTENT_TYPE, "application/x-ndjson")],
        Body::from_stream(lines),
    )
        .into_response())
}

/// Namespaces of a source, without their objects, and its identity, whose
/// capabilities tell the levels of the namespaces.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct NamespaceList {
    /// Identity of the source.
    source: SourceInfo,
    /// All the namespaces, in alphabetical order.
    namespaces: Vec<NamespaceInfo>,
}

/// `GET /api/connections/{id}/namespaces`: namespaces of the source.
///
/// A connection opens for the time of the read, outside the editors: its
/// failure is an HTTP error response (502, 504), as for the catalog.
async fn list_namespaces(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<NamespacesQuery>,
) -> Result<Json<NamespaceList>, ApiError> {
    let user_id = user.id;
    let Opened {
        mut connection,
        span,
        ..
    } = prepare(&state, user_id, id, None)
        .await?
        .on_database(query.database)
        .open()
        .await?;
    let source = connection.info().clone();
    let remembered = source.clone();
    state
        .with_db(move |db, _| connections::remember_server(db, user_id, id, &remembered))
        .await?;
    let namespaces = connection
        .catalog()
        .namespaces()
        .instrument(span.clone())
        .await;
    connection.close().instrument(span).await;
    Ok(Json(NamespaceList {
        source,
        namespaces: namespaces?,
    }))
}

/// Target of a saved connection for the navigator of an editor, before a
/// connection opens on it.
pub(crate) struct Prepared {
    /// Target of the connection, with the databases of the session of the
    /// editor.
    pub target: Target,
    /// How a connection opens on it.
    pub options: OpenOptions,
    /// Span of its queries, which go to the history of the queries of the
    /// editor.
    pub span: Span,
}

/// Connection the navigator opened on a saved connection, for an editor.
pub(crate) struct Opened {
    /// Target of the connection, with the databases of the session of the
    /// editor.
    pub target: Target,
    /// Session on the source.
    pub connection: Box<dyn Session>,
    /// Span of its queries, which go to the history of the queries of the
    /// editor.
    pub span: Span,
}

/// Target of the connection `id` of the user `user_id` for the navigator of
/// `editor`: on the databases of the session of that editor, its queries
/// going to its console. It only reads, whatever its mode, which counts for
/// the engines that share it (`Sessions::for_editor`).
///
/// # Errors
///
/// `NotFound` for a connection of another user.
pub(crate) async fn prepare(
    state: &AppState,
    user_id: i64,
    id: i64,
    editor: Option<i64>,
) -> Result<Prepared, ApiError> {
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
    let span = console::sql_span(user_id, &name, editor, Action::Navigator);
    let (target, options) = state.sessions.for_editor(
        editor,
        id,
        target,
        OpenOptions::default(),
        read_only_sessions,
    );
    Ok(Prepared {
        target,
        options,
        span,
    })
}

impl Prepared {
    /// The same target, on the database `database` of its server when
    /// given; a source held in files keeps its databases.
    fn on_database(mut self, database: Option<String>) -> Self {
        if let (Some(database), Settings::Server(server)) = (database, &mut self.target.settings) {
            server.database_name = database;
        }
        self
    }

    /// Opens a connection on its target.
    ///
    /// # Errors
    ///
    /// The failure of the source (502, 504).
    pub(crate) async fn open(self) -> Result<Opened, ApiError> {
        let connection = drivers::of(self.target.engine)
            .open(&self.target, self.options)
            .instrument(self.span.clone())
            .await?;
        Ok(Opened {
            target: self.target,
            connection,
            span: self.span,
        })
    }
}

/// Reads the catalog namespace by namespace and sends each part as soon as it
/// is read.
///
/// Stops as soon as the client has closed the response.
async fn read_catalog(
    catalog: &mut dyn CatalogReader,
    preferred: Option<&Namespace>,
    source: SourceInfo,
    sender: &mpsc::Sender<CatalogEvent>,
) {
    let flavor = source.flavor;
    let namespaces = match catalog.namespaces().await {
        Ok(namespaces) => namespaces,
        Err(error) => {
            let _ = sender.send(error_event(None, flavor, &error)).await;
            return;
        }
    };
    let order = reading_order(&namespaces, preferred);
    let outer = outer_namespaces(&namespaces, &source.capabilities);
    if sender
        .send(CatalogEvent::Namespaces {
            source: Box::new(source),
            namespaces,
        })
        .await
        .is_err()
    {
        return;
    }

    for namespace in outer.iter().chain(&order) {
        let event = match catalog.objects(namespace).await {
            Ok(objects) => CatalogEvent::Objects {
                namespace: namespace.clone(),
                objects,
            },
            Err(error) => error_event(Some(namespace), flavor, &error),
        };
        if sender.send(event).await.is_err() {
            return;
        }
    }
    for namespace in &order {
        let event = match catalog.details(namespace).await {
            Ok(tables) => CatalogEvent::Details {
                namespace: namespace.clone(),
                tables,
            },
            Err(error) => error_event(Some(namespace), flavor, &error),
        };
        if sender.send(event).await.is_err() {
            return;
        }
    }
    let _ = sender.send(CatalogEvent::Done).await;
}

/// Error message for a failed catalog read: of the list of the namespaces
/// (`namespace` absent), or of a namespace.
fn error_event(
    namespace: Option<&Namespace>,
    flavor: Flavor,
    error: &ConnectorError,
) -> CatalogEvent {
    let detail = ErrorDetail::CatalogUnreadable {
        schema: namespace.map(|namespace| namespace.name().to_string()),
        flavor,
        cause: error.cause(),
    };
    CatalogEvent::Error {
        message: detail.to_string(),
        detail,
    }
}

/// Namespaces of the outer levels whose objects the engine lists
/// (`Capabilities::object_depths`), from the outermost: the server itself
/// (the empty namespace) at depth 0, then each prefix of the namespaces
/// read, once.
fn outer_namespaces(namespaces: &[NamespaceInfo], capabilities: &Capabilities) -> Vec<Namespace> {
    let innermost = capabilities.namespace_levels.len();
    let mut outer: Vec<Namespace> = Vec::new();
    for depth in capabilities
        .object_depths
        .iter()
        .map(|depth| usize::from(*depth))
    {
        if depth >= innermost {
            continue;
        }
        for info in namespaces {
            let prefix = Namespace(info.namespace.0.iter().take(depth).cloned().collect());
            if !outer.contains(&prefix) {
                outer.push(prefix);
            }
        }
    }
    outer
}

/// Reading order of the namespaces: the preferred one, then the user's, then
/// those the source provides itself.
fn reading_order(namespaces: &[NamespaceInfo], preferred: Option<&Namespace>) -> Vec<Namespace> {
    let rank = |info: &NamespaceInfo| {
        if Some(&info.namespace) == preferred {
            0
        } else if info.system {
            2
        } else {
            1
        }
    };
    let mut order: Vec<&NamespaceInfo> = namespaces.iter().collect();
    // Stable sort: the alphabetical order is kept at equal rank.
    order.sort_by_key(|info| rank(info));
    order
        .into_iter()
        .map(|info| info.namespace.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use prisme_connectors::api::{Engine, TlsMode};
    use prisme_dialects::classify::WriteKind;
    use secrecy::SecretString;
    use serde_json::json;
    use tower::ServiceExt;

    use crate::api::{AppState, Folders, router};
    use crate::connections::{self, NewConnection, NewServerSettings, NewSettings};
    use crate::editors::{self, NewEditor};
    use crate::master_key::MasterKey;
    use crate::store;
    use crate::test_support::{
        allow_writes, attachable_database, duckdb_connection, files_connection, run_on_session,
        serve,
    };

    /// Sends `GET uri` to an application whose connection 1 targets a closed port.
    async fn status_of(uri: &str) -> StatusCode {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let new = NewConnection {
            name: "closed".to_string(),
            engine: Engine::Mysql,
            settings: NewSettings::Server(NewServerSettings {
                host: "127.0.0.1".to_string(),
                // Port 1: no server listens there.
                port: 1,
                username: "root".to_string(),
                password: SecretString::from(""),
                database_name: String::new(),
                tls_mode: TlsMode::default(),
                tls_authority: String::new(),
            }),
            init_sql: String::new(),
            session_timeout_minutes: 5,
            show_system_schemas: true,
        };
        connections::insert(&db, &key, user_id, &new).unwrap();
        let app = router(AppState::new(db, key, user_id, Folders::unused()));

        let request = Request::get(uri)
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        app.oneshot(request).await.unwrap().status()
    }

    #[test]
    fn reads_the_preferred_schema_first_and_system_schemas_last() {
        use prisme_connectors::api::Namespace;
        use prisme_connectors::catalog::NamespaceInfo;

        let namespaces: Vec<NamespaceInfo> = [
            ("information_schema", true),
            ("mysql", true),
            ("shop", false),
            ("sys", true),
            ("xlist", false),
        ]
        .map(|(name, system)| NamespaceInfo {
            namespace: Namespace::single(name),
            system,
            comment: String::new(),
        })
        .to_vec();
        let order = super::reading_order(&namespaces, Some(&Namespace::single("xlist")));
        let names: Vec<&str> = order.iter().map(Namespace::name).collect();
        assert_eq!(
            names,
            ["xlist", "shop", "information_schema", "mysql", "sys"]
        );
    }

    #[test]
    fn reads_the_objects_of_the_server_and_of_its_database_first() {
        use prisme_connectors::api::Namespace;
        use prisme_connectors::catalog::NamespaceInfo;
        use prisme_connectors::drivers;

        let namespaces: Vec<NamespaceInfo> = ["inventory", "public", "sales"]
            .map(|schema| NamespaceInfo {
                namespace: Namespace(vec!["warehouse".to_string(), schema.to_string()]),
                system: false,
                comment: String::new(),
            })
            .to_vec();
        let outer =
            |engine| super::outer_namespaces(&namespaces, &drivers::of(engine).capabilities());
        assert_eq!(
            outer(Engine::Postgresql),
            [Namespace(Vec::new()), Namespace::single("warehouse")]
        );
        // MySQL defines its objects in its databases alone.
        assert_eq!(outer(Engine::Mysql), []);
    }

    /// Events of the catalog of the connection `id`, read through `uri`.
    async fn catalog_events(app: axum::Router, uri: &str) -> Vec<serde_json::Value> {
        let request = Request::get(uri)
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        String::from_utf8(bytes.to_vec())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[tokio::test]
    #[ignore = "requires the development servers (docker compose up --detach --wait)"]
    async fn reads_the_catalog_of_another_database_of_a_postgresql_server() {
        use prisme_connectors::flavor::Flavor;
        use prisme_connectors::test_servers;

        for server in test_servers::of(Flavor::Postgresql) {
            let target = server.target("warehouse");
            let db = store::open_in_memory();
            let key = MasterKey::generate();
            let user_id = store::ensure_user(&db, "test@example.com").unwrap();
            let new = NewConnection {
                name: "warehouse".to_string(),
                engine: Engine::Postgresql,
                settings: NewSettings::Server(NewServerSettings {
                    host: target.settings.host.clone(),
                    port: target.settings.port,
                    username: target.settings.username.clone(),
                    password: target.settings.password.clone(),
                    database_name: "warehouse".to_string(),
                    tls_mode: TlsMode::Disable,
                    tls_authority: String::new(),
                }),
                init_sql: String::new(),
                session_timeout_minutes: 5,
                show_system_schemas: true,
            };
            let id = connections::insert(&db, &key, user_id, &new).unwrap();
            let app = router(AppState::new(db, key, user_id, Folders::unused()));
            let objects = |events: &[serde_json::Value], namespace: serde_json::Value| {
                events
                    .iter()
                    .filter(|event| event["type"] == "objects" && event["namespace"] == namespace)
                    .flat_map(|event| event["objects"].as_array().unwrap().clone())
                    .map(|object| (object["kind"].clone(), object["name"].clone()))
                    .collect::<Vec<_>>()
            };

            // The database of the settings, with the objects of the server and of the database.
            let events =
                catalog_events(app.clone(), &format!("/api/connections/{id}/catalog")).await;
            assert_eq!(events[0]["namespaces"][0]["namespace"][0], "warehouse");
            assert!(
                objects(&events, json!([])).contains(&(json!("database"), json!("postgres"))),
                "{events:?}"
            );
            assert!(
                objects(&events, json!(["warehouse"]))
                    .contains(&(json!("extension"), json!("plpgsql"))),
                "{events:?}"
            );
            assert!(
                objects(&events, json!(["warehouse", "sales"]))
                    .contains(&(json!("partitioned_table"), json!("order"))),
                "{events:?}"
            );

            // Another database, asked by the navigator.
            let uri = format!("/api/connections/{id}/catalog?database=postgres");
            let events = catalog_events(app.clone(), &uri).await;
            let namespaces = events[0]["namespaces"].as_array().unwrap();
            assert!(
                namespaces
                    .iter()
                    .all(|info| info["namespace"][0] == "postgres"),
                "{events:?}"
            );
            assert_eq!(events.last().unwrap()["type"], "done", "{events:?}");
        }
    }

    #[tokio::test]
    #[ignore = "requires the development servers (docker compose up --detach --wait)"]
    async fn reads_the_catalog_of_a_clickhouse_server() {
        use prisme_connectors::flavor::Flavor;
        use prisme_connectors::test_servers;

        for server in test_servers::of(Flavor::Clickhouse) {
            let target = server.target("analytics");
            let db = store::open_in_memory();
            let key = MasterKey::generate();
            let user_id = store::ensure_user(&db, "test@example.com").unwrap();
            let new = NewConnection {
                name: "analytics".to_string(),
                engine: Engine::Clickhouse,
                settings: NewSettings::Server(NewServerSettings {
                    host: target.settings.host.clone(),
                    port: target.settings.port,
                    username: target.settings.username.clone(),
                    password: target.settings.password.clone(),
                    database_name: "analytics".to_string(),
                    tls_mode: TlsMode::Disable,
                    tls_authority: String::new(),
                }),
                init_sql: String::new(),
                session_timeout_minutes: 5,
                show_system_schemas: true,
            };
            let id = connections::insert(&db, &key, user_id, &new).unwrap();
            let app = router(AppState::new(db, key, user_id, Folders::unused()));
            let events = catalog_events(app, &format!("/api/connections/{id}/catalog")).await;
            let tables: Vec<_> = events
                .iter()
                .filter(|event| event["type"] == "objects" && event["namespace"][0] == "analytics")
                .flat_map(|event| event["objects"].as_array().unwrap())
                .map(|object| (object["kind"].clone(), object["name"].clone()))
                .collect();
            assert!(
                tables.contains(&(json!("table"), json!("visits"))),
                "{events:?}"
            );
            assert_eq!(events.last().unwrap()["type"], "done", "{events:?}");
        }
    }

    #[tokio::test]
    async fn unknown_connection_gives_not_found() {
        assert_eq!(
            status_of("/api/connections/42/catalog").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reads_the_databases_of_the_session_of_its_editor() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let folder = tempfile::tempdir().unwrap();
        let connection = files_connection(folder.path());
        let id = connections::insert(&db, &key, user_id, &connection).unwrap();
        allow_writes(&db, user_id, &[WriteKind::Attach, WriteKind::CreateTable]);
        let editor = NewEditor {
            connection_id: Some(id),
            ..NewEditor::default()
        };
        let editor_id = editors::create(&db, user_id, &editor).unwrap().id;
        let app = router(AppState::new(db, key, user_id, Folders::unused()));
        let address = serve(app.clone()).await;
        let url = format!("ws://{address}/api/editors/{editor_id}/session");
        let (mut socket, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        run_on_session(&mut socket, "CREATE TABLE scratch.t (x INTEGER)").await;
        let other = attachable_database(folder.path(), "other");
        run_on_session(&mut socket, &format!("ATTACH '{other}' AS other")).await;

        let request = Request::get(format!("/api/connections/{id}/catalog?editor={editor_id}"))
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let events: Vec<serde_json::Value> = String::from_utf8(bytes.to_vec())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let objects = |schema: &str| -> Vec<String> {
            events
                .iter()
                .filter(|event| event["type"] == "objects" && event["namespace"] == json!([schema]))
                .flat_map(|event| {
                    let objects = event["objects"].as_array().unwrap().clone();
                    objects.into_iter().map(|object| object["name"].to_string())
                })
                .collect()
        };
        // The table of the session in memory, beside `sqlite_schema`, and
        // that of the database it attached.
        assert!(
            objects("scratch").contains(&"\"t\"".to_string()),
            "{events:?}"
        );
        assert!(
            objects("other").contains(&"\"u\"".to_string()),
            "{events:?}"
        );
    }

    /// The navigator opens beside a session of DuckDB, whose instance it
    /// shares, whatever the mode of the session: read-only by default.
    #[tokio::test(flavor = "multi_thread")]
    async fn reads_a_duckdb_source_beside_its_session() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("shop.duckdb");
        for (location, writes) in [
            (":memory:", false),
            (":memory:", true),
            (&*file.to_string_lossy(), false),
        ] {
            let db = store::open_in_memory();
            let key = MasterKey::generate();
            let user_id = store::ensure_user(&db, "test@example.com").unwrap();
            let connection = duckdb_connection(location);
            // Kept: the connection is saved below.
            let _created = crate::new_files::create(&connection).await.unwrap();
            let id = connections::insert(&db, &key, user_id, &connection).unwrap();
            if writes {
                allow_writes(&db, user_id, &[WriteKind::CreateTable]);
            }
            let editor = NewEditor {
                connection_id: Some(id),
                ..NewEditor::default()
            };
            let editor_id = editors::create(&db, user_id, &editor).unwrap().id;
            let app = router(AppState::new(db, key, user_id, Folders::unused()));
            let address = serve(app.clone()).await;
            let url = format!("ws://{address}/api/editors/{editor_id}/session");
            let (mut socket, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
            let sql = if writes {
                "CREATE TABLE navigated (x INTEGER)"
            } else {
                "SELECT 1"
            };
            run_on_session(&mut socket, sql).await;

            let uri = format!("/api/connections/{id}/catalog?editor={editor_id}");
            let events = catalog_events(app.clone(), &uri).await;
            let told = serde_json::to_string(&events).unwrap();
            assert!(!told.contains("\"error\""), "{uri}, {location}: {told}");
            assert_eq!(
                told.contains("\"name\":\"navigated\""),
                writes,
                "{location}: {told}"
            );

            // The test of the connection opens beside it too, saved or typed.
            let typed = json!({ "saved_id": id, "connection": {
                "name": "typed",
                "engine": "duckdb",
                "settings": {
                    "family": "files",
                    "databases": [{ "alias": "", "location": location }],
                },
            } });
            for (uri, body) in [
                (format!("/api/connections/{id}/probe"), String::new()),
                ("/api/connections/probe".to_string(), typed.to_string()),
            ] {
                let request = Request::post(&uri)
                    .header("host", "localhost:8484")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap();
                let response = app.clone().oneshot(request).await.unwrap();
                let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                let told = String::from_utf8_lossy(&bytes);
                assert!(
                    told.contains(r#""status":"open""#),
                    "{uri}, {location}: {told}"
                );
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lists_the_namespaces_of_a_source_without_their_objects() {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let folder = tempfile::tempdir().unwrap();
        let id = connections::insert(&db, &key, user_id, &files_connection(folder.path())).unwrap();
        let app = router(AppState::new(db, key, user_id, Folders::unused()));

        let request = Request::get(format!("/api/connections/{id}/namespaces"))
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let names: Vec<&serde_json::Value> = list["namespaces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|info| &info["namespace"])
            .collect();
        assert!(names.contains(&&json!(["main"])), "{list}");
        assert!(names.contains(&&json!(["scratch"])), "{list}");
        assert_eq!(list["source"]["flavor"], "sqlite", "{list}");
    }

    #[tokio::test]
    async fn unreachable_server_gives_bad_gateway() {
        assert_eq!(
            status_of("/api/connections/1/namespaces").await,
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(
            status_of("/api/connections/1/catalog").await,
            StatusCode::BAD_GATEWAY
        );
    }
}
