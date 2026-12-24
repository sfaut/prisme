//! Connection URLs pasted into the connection form
//! (`docs/roadmaps/POSTGRESQL.md`, decision 12): the server reads them with
//! the rules of each engine (`prisme_connectors::connection_url`), and gives
//! back the fields of the form.
//!
//! Route: `POST /api/connections/url`, `{"url": "postgresql://..."}`. The
//! password of the URL goes back to the page that sent it, to fill its
//! field: nothing is saved, and the log of the API writes neither the body
//! of a request nor that of its answer (`api_log.rs`).

use axum::routing::post;
use axum::{Json, Router};
use prisme_connectors::api::{Engine, TlsMode};
use prisme_connectors::connection_url::{self, UrlError};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::error_detail::ErrorDetail;

/// Routes of the connection URLs, to merge into the API router.
pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/connections/url", post(read_url))
}

/// Connection URL to read.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct ConnectionUrlRequest {
    /// URL, as pasted.
    url: String,
}

/// Fields of a connection read from its URL, for the connection form.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct ConnectionUrlFields {
    /// Engine of the scheme.
    engine: Engine,
    /// Host; empty when the URL gives none.
    host: String,
    /// Port of the URL, else the default port of the engine.
    port: u16,
    /// Account; empty when the URL gives none.
    username: String,
    /// Password, decoded, for the field of the form; empty when the URL
    /// gives none.
    password: String,
    /// Database; empty when the URL gives none.
    database_name: String,
    /// TLS mode of the URL, else the default one.
    tls_mode: TlsMode,
    /// Names of the parameters the settings cannot hold, which the form
    /// reports.
    ignored: Vec<String>,
}

/// `POST /api/connections/url`: the fields of a connection URL.
async fn read_url(
    _user: CurrentUser,
    Json(request): Json<ConnectionUrlRequest>,
) -> Result<Json<ConnectionUrlFields>, ApiError> {
    let url = connection_url::read(&request.url).map_err(|error| {
        ApiError::BadRequest(match error {
            UrlError::Unreadable(reason) => ErrorDetail::UnreadableConnectionUrl { reason },
            UrlError::UnknownScheme(scheme) => ErrorDetail::UnknownUrlScheme { scheme },
        })
    })?;
    Ok(Json(ConnectionUrlFields {
        engine: url.engine,
        host: url.host,
        port: url.port,
        username: url.username,
        password: url.password.expose_secret().to_string(),
        database_name: url.database_name,
        tls_mode: url.tls_mode,
        ignored: url.ignored,
    }))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{AppState, Folders, router};
    use crate::master_key::MasterKey;
    use crate::store;

    /// Sends `body` to `POST /api/connections/url`.
    async fn send(body: &Value) -> (StatusCode, Value) {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let app = router(AppState::new(
            db,
            MasterKey::generate(),
            user_id,
            Folders::unused(),
        ));
        let request = Request::post("/api/connections/url")
            .header("host", "localhost:8484")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn gives_the_fields_of_a_url() {
        let url = "postgresql://app:s%3Acret@db.example/shop?sslmode=require&options=-c";
        assert_eq!(
            send(&json!({ "url": url })).await,
            (
                StatusCode::OK,
                json!({
                    "engine": "postgresql",
                    "host": "db.example",
                    "port": 5432,
                    "username": "app",
                    "password": "s:cret",
                    "database_name": "shop",
                    "tls_mode": "require",
                    "ignored": ["options"],
                })
            )
        );
    }

    #[tokio::test]
    async fn refuses_a_text_that_is_no_url_of_a_server() {
        let (status, body) = send(&json!({ "url": "https://example.com" })).await;
        assert_eq!(
            (status, &body["detail"]),
            (
                StatusCode::BAD_REQUEST,
                &json!({ "code": "unknown_url_scheme", "scheme": "https" })
            )
        );
        let (status, body) = send(&json!({ "url": "postgresql://a:1,b:2/db" })).await;
        assert_eq!(
            (status, &body["detail"]["code"]),
            (StatusCode::BAD_REQUEST, &json!("unreadable_connection_url"))
        );
    }
}
