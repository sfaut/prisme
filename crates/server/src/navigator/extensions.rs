//! Extensions of the engine of a connection, for the object navigator
//! (`docs/TODO-DUCKDB.md`, decision 53).
//!
//! Route, with `?editor=` as the catalog:
//!
//! - `GET /api/connections/{id}/extensions`: every extension the engine
//!   knows, those installed first, read by a session of the connection
//!   (`ExtensionReader`); an engine without extensions answers 404.

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use prisme_connectors::api::ExtensionInfo;
use prisme_connectors::drivers;
use serde::Deserialize;
use tracing::Instrument;

use super::{Opened, prepare};
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;

/// Editor whose navigator reads the extensions (`editor=3`).
#[derive(Debug, Default, Deserialize)]
struct EditorQuery {
    /// Id of the editor; absent, the queries go outside the editors.
    editor: Option<i64>,
}

/// Route of the extensions of the navigator, to merge into its router.
pub fn routes() -> Router<AppState> {
    Router::new().route("/api/connections/{id}/extensions", get(list))
}

/// `GET /api/connections/{id}/extensions`: the extensions of the engine of
/// the connection.
async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<EditorQuery>,
) -> Result<Json<Vec<ExtensionInfo>>, ApiError> {
    let prepared = prepare(&state, user.id, id, query.editor).await?;
    if !drivers::of(prepared.target.engine)
        .capabilities()
        .extensions
    {
        return Err(ApiError::NotFound);
    }
    let Opened {
        mut connection,
        span,
        ..
    } = prepared.open().await?;
    let listed = connection.extensions().list().instrument(span).await;
    connection.close().await;
    Ok(Json(listed?))
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use prisme_connectors::api::Engine;
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::api::{AppState, Folders, router};
    use crate::connections::{self, NewConnection};
    use crate::master_key::MasterKey;
    use crate::store;
    use crate::test_support::memory_connection;

    /// Application with the connection `connection`, and its id.
    fn app(connection: &NewConnection) -> (Router, i64) {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let id = connections::insert(&db, &key, user_id, connection).unwrap();
        (
            router(AppState::new(db, key, user_id, Folders::unused())),
            id,
        )
    }

    /// Status and body of `GET` on the extensions of connection `id`.
    async fn extensions(app: &Router, id: i64) -> (StatusCode, Vec<u8>) {
        let request = Request::get(format!("/api/connections/{id}/extensions"))
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, bytes.to_vec())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lists_the_extensions_of_duckdb() {
        let (app, id) = app(&NewConnection {
            engine: Engine::Duckdb,
            ..memory_connection()
        });
        let (status, body) = extensions(&app, id).await;
        assert_eq!(status, StatusCode::OK);
        let listed: Vec<Value> = serde_json::from_slice(&body).unwrap();
        let json = listed
            .iter()
            .find(|extension| extension["name"] == "json")
            .unwrap();
        assert_eq!(json["state"], "loaded");
        assert_eq!(json["built_in"], true);
        assert!(
            listed
                .iter()
                .any(|extension| extension["state"] == "available")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn has_no_extensions_on_sqlite() {
        let (app, id) = app(&memory_connection());
        assert_eq!(extensions(&app, id).await.0, StatusCode::NOT_FOUND);
    }
}
