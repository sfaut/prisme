//! Files of the allowed folders of a connection, for the object navigator
//! (`docs/roadmaps/DUCKDB.md`, decisions 49 to 51).
//!
//! Routes, each with `?editor=` as the catalog:
//!
//! - `GET /api/connections/{id}/files`: the root, the allowed folders of the
//!   connection, `null` with the switch **Dossiers autorisés** off, and the
//!   extensions its engine lacks to read some formats (`excel`), read once
//!   by a session: listing a folder opens none;
//! - `GET /api/connections/{id}/files/folder?path=`: the subfolders of a
//!   folder, then the files its engine reads (`FilesRules::format_of`),
//!   each with its size, its format and the statements that read it
//!   (`Driver::file_reading`);
//! - `GET /api/connections/{id}/files/columns?path=`: the columns of a file,
//!   read by its engine (`FileReader`).
//!
//! The listing is neutral: the server reads the folders itself, and the
//! engine only says which formats it reads. A path outside the allowed
//! folders is refused, as one written with `..`, compared as written
//! (`Reach::allows`); a link is listed neither as a folder nor as a file,
//! so that the listing never leaves them.

use std::cmp::Ordering;
use std::path::{Path as FilePath, PathBuf};

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use prisme_connectors::api::Reach;
use prisme_connectors::api::{Driver, FileFormat, FilesRules, Session, Settings, Target};
use prisme_connectors::catalog::ColumnInfo;
use prisme_connectors::drivers;
use serde::{Deserialize, Serialize};
use tracing::Instrument;
use ts_rs::TS;

use super::{Opened, Prepared, prepare};
use crate::api::AppState;
use crate::api_error::ApiError;
use crate::auth::CurrentUser;
use crate::error_detail::ErrorDetail;

/// Root of the files of a connection.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(super) struct FilesRoot {
    /// Allowed folders, in the order of the connection; `None` with the
    /// switch **Dossiers autorisés** off, every folder being reached then.
    pub folders: Option<Vec<String>>,
    /// Extensions the engine lacks to read some formats.
    pub missing_extensions: Vec<MissingExtension>,
}

/// An extension the engine lacks to read the files of a format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub(super) struct MissingExtension {
    /// Format of the files.
    pub format: FileFormat,
    /// Extension to install (`excel`).
    pub extension: String,
}

/// Entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum FolderEntry {
    /// A subfolder.
    Folder {
        /// Its name.
        name: String,
        /// Its absolute path.
        path: String,
    },
    /// A file the engine reads.
    File {
        /// Its name.
        name: String,
        /// Its absolute path.
        path: String,
        /// Its size, in bytes.
        size: u64,
        /// Its format, by the extension of its name.
        format: FileFormat,
        /// Statements that read it, appended by the navigator to its editor
        /// (`Driver::file_reading`); none for a database, attached rather
        /// than read.
        reading: Vec<String>,
    },
}

/// Editor whose navigator reads the files (`editor=3`).
#[derive(Debug, Default, Deserialize)]
struct RootQuery {
    /// Id of the editor; absent, the queries go outside the editors.
    editor: Option<i64>,
}

/// A folder or a file of the allowed folders, and the editor whose
/// navigator reads it.
#[derive(Debug, Deserialize)]
struct PathQuery {
    /// Absolute path of the folder or of the file.
    path: PathBuf,
    /// Id of the editor; absent, the queries go outside the editors.
    editor: Option<i64>,
}

/// Routes of the files of the navigator, to merge into its router.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/connections/{id}/files", get(root))
        .route("/api/connections/{id}/files/folder", get(folder))
        .route("/api/connections/{id}/files/columns", get(columns))
}

/// Allowed folders of `target`, `None` with the switch off or for an engine
/// of another family.
fn allowed_folders(target: &Target) -> Option<&[PathBuf]> {
    match &target.settings {
        Settings::Files(files) => files.access.allowed_folders.as_deref(),
        Settings::Server(_) => None,
    }
}

/// Rules of the files of the engine of `target`, `None` for an engine of
/// another family.
fn rules_of(target: &Target) -> Option<FilesRules> {
    drivers::of(target.engine).capabilities().files
}

/// Checks that `path` is under an allowed folder of `target`.
///
/// # Errors
///
/// `OutsideAllowedFolders` otherwise, and with the switch off.
fn check_reached(target: &Target, path: &FilePath) -> Result<(), ApiError> {
    let reach = Reach {
        folders: allowed_folders(target).unwrap_or_default().to_vec(),
        files: Vec::new(),
    };
    if reach.allows(path) {
        Ok(())
    } else {
        Err(ApiError::BadRequest(ErrorDetail::OutsideAllowedFolders {
            path: path.to_string_lossy().into_owned(),
        }))
    }
}

/// `GET /api/connections/{id}/files`: the allowed folders of the
/// connection, and the extensions its engine lacks.
async fn root(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<RootQuery>,
) -> Result<Json<FilesRoot>, ApiError> {
    let prepared = prepare(&state, user.id, id, query.editor).await?;
    let (Some(folders), Some(rules)) = (
        allowed_folders(&prepared.target).map(<[PathBuf]>::to_vec),
        rules_of(&prepared.target),
    ) else {
        return Ok(Json(FilesRoot {
            folders: None,
            missing_extensions: Vec::new(),
        }));
    };
    let Opened {
        mut connection,
        span,
        ..
    } = prepared.open().await?;
    let missing = missing_extensions(connection.as_mut(), &rules.file_formats)
        .instrument(span)
        .await;
    connection.close().await;
    Ok(Json(FilesRoot {
        folders: Some(
            folders
                .iter()
                .map(|folder| folder.to_string_lossy().into_owned())
                .collect(),
        ),
        missing_extensions: missing?,
    }))
}

/// Extensions the engine of `connection` lacks to read the files of
/// `formats`.
///
/// # Errors
///
/// The failure of the engine.
async fn missing_extensions(
    connection: &mut dyn Session,
    formats: &[FileFormat],
) -> Result<Vec<MissingExtension>, ApiError> {
    let mut files = connection.files();
    let mut missing = Vec::new();
    for &format in formats {
        if let Some(extension) = files.missing_extension(format).await? {
            missing.push(MissingExtension { format, extension });
        }
    }
    Ok(missing)
}

/// `GET /api/connections/{id}/files/folder?path=`: the subfolders of a
/// folder, then the files its engine reads, each group by name.
async fn folder(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<PathQuery>,
) -> Result<Json<Vec<FolderEntry>>, ApiError> {
    let Prepared { target, .. } = prepare(&state, user.id, id, query.editor).await?;
    check_reached(&target, &query.path)?;
    let rules = rules_of(&target).ok_or(ApiError::NotFound)?;
    let driver = drivers::of(target.engine);
    let path = query.path;
    let listed = tokio::task::spawn_blocking(move || list(&path, &rules, driver))
        .await
        .map_err(|_| ApiError::Internal)?;
    Ok(Json(listed?))
}

/// `GET /api/connections/{id}/files/columns?path=`: the columns of a file,
/// read by its engine.
async fn columns(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Query(query): Query<PathQuery>,
) -> Result<Json<Vec<ColumnInfo>>, ApiError> {
    let prepared = prepare(&state, user.id, id, query.editor).await?;
    check_reached(&prepared.target, &query.path)?;
    let format = rules_of(&prepared.target)
        .and_then(|rules| rules.format_of(&query.path))
        .filter(|format| *format != FileFormat::Database)
        .ok_or_else(|| {
            ApiError::BadRequest(ErrorDetail::FileNotRead {
                path: query.path.to_string_lossy().into_owned(),
            })
        })?;
    let Opened {
        mut connection,
        span,
        ..
    } = prepared.open().await?;
    let read = connection
        .files()
        .columns(&query.path, format)
        .instrument(span)
        .await;
    connection.close().await;
    Ok(Json(read?))
}

/// Entries of the folder at `path`: its subfolders, then the files of a
/// format `rules` read, each with its reading by `driver`, each group by
/// name, its case ignored. A link is left out, as an entry whose kind or
/// size cannot be read.
///
/// # Errors
///
/// `FolderUnreadable` if the folder cannot be read, and the refusal of the
/// driver to read a file of a format its rules list.
fn list(
    path: &FilePath,
    rules: &FilesRules,
    driver: &dyn Driver,
) -> Result<Vec<FolderEntry>, ApiError> {
    let unreadable = |error: std::io::Error| {
        ApiError::BadRequest(ErrorDetail::FolderUnreadable {
            path: path.to_string_lossy().into_owned(),
            cause: error.to_string(),
        })
    };
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(path).map_err(unreadable)? {
        let Ok(entry) = entry else { continue };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if kind.is_dir() {
            entries.push(FolderEntry::Folder {
                name,
                path: path.to_string_lossy().into_owned(),
            });
        } else if kind.is_file() {
            let Some(format) = rules.format_of(&path) else {
                continue;
            };
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let reading = if format == FileFormat::Database {
                Vec::new()
            } else {
                driver.file_reading(&path, format)?
            };
            entries.push(FolderEntry::File {
                name,
                path: path.to_string_lossy().into_owned(),
                size: metadata.len(),
                format,
                reading,
            });
        }
    }
    entries.sort_by(order);
    Ok(entries)
}

/// Order of the entries of a folder: the folders first, then by name, its
/// case ignored.
fn order(a: &FolderEntry, b: &FolderEntry) -> Ordering {
    let key = |entry: &FolderEntry| match entry {
        FolderEntry::Folder { name, .. } => (0, name.to_lowercase()),
        FolderEntry::File { name, .. } => (1, name.to_lowercase()),
    };
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{AppState, Folders, router};
    use crate::connections::{self, NewSettings};
    use crate::master_key::MasterKey;
    use crate::store;
    use crate::test_support::files_connection;

    /// Application whose connection, of SQLite, has `folder` for its main
    /// database and, unless `restricted` is false, its allowed folder; and
    /// the id of that connection.
    fn app(folder: &Path, restricted: bool) -> (Router, i64) {
        let db = store::open_in_memory();
        let key = MasterKey::generate();
        let user_id = store::ensure_user(&db, "test@example.com").unwrap();
        let mut connection = files_connection(folder);
        if let NewSettings::Files(files) = &mut connection.settings {
            files.allowed_folders_only = restricted;
            if !restricted {
                files.allowed_folders.clear();
            }
        }
        let id = connections::insert(&db, &key, user_id, &connection).unwrap();
        (
            router(AppState::new(db, key, user_id, Folders::unused())),
            id,
        )
    }

    /// `path` encoded for a query string, every byte but the letters and
    /// digits escaped.
    fn encoded(path: &Path) -> String {
        path.to_string_lossy()
            .bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    }

    /// Status and JSON body of `GET uri`.
    async fn get(app: &Router, uri: &str) -> (StatusCode, Value) {
        let request = Request::get(uri)
            .header("host", "localhost:8484")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lists_the_files_its_engine_reads_in_the_allowed_folders() {
        let folder = tempfile::tempdir().unwrap();
        let (app, id) = app(folder.path(), true);
        std::fs::create_dir(folder.path().join("Archives")).unwrap();
        std::fs::write(folder.path().join("ventes.csv"), "id,produit\n1,pomme\n").unwrap();
        // Read by DuckDB alone, by no engine.
        std::fs::write(folder.path().join("ventes.parquet"), "PAR1").unwrap();
        std::fs::write(folder.path().join("notes.txt"), "").unwrap();

        let (status, root) = get(&app, &format!("/api/connections/{id}/files")).await;
        assert_eq!(status, StatusCode::OK, "{root}");
        let allowed = folder.path().to_string_lossy();
        assert_eq!(
            root,
            json!({ "folders": [allowed], "missing_extensions": [] })
        );

        let uri = format!(
            "/api/connections/{id}/files/folder?path={}",
            encoded(folder.path())
        );
        let (status, entries) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::OK, "{entries}");
        let path = |name: &str| folder.path().join(name).to_string_lossy().into_owned();
        assert_eq!(
            entries,
            json!([
                { "kind": "folder", "name": "Archives", "path": path("Archives") },
                {
                    "kind": "file",
                    "name": "main.db",
                    "path": path("main.db"),
                    "size": std::fs::metadata(path("main.db")).unwrap().len(),
                    "format": "database",
                    "reading": [],
                },
                {
                    "kind": "file",
                    "name": "ventes.csv",
                    "path": path("ventes.csv"),
                    "size": 19,
                    "format": "csv",
                    "reading": [
                        format!(
                            "CREATE VIRTUAL TABLE IF NOT EXISTS temp.\"ventes\" USING csv(filename = '{}', header = yes)",
                            path("ventes.csv")
                        ),
                        "SELECT ALL * FROM temp.\"ventes\"",
                    ],
                },
            ])
        );

        let uri = format!(
            "/api/connections/{id}/files/columns?path={}",
            encoded(&folder.path().join("ventes.csv"))
        );
        let (status, columns) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::OK, "{columns}");
        let names: Vec<(&str, &str)> = columns
            .as_array()
            .unwrap()
            .iter()
            .map(|column| {
                (
                    column["name"].as_str().unwrap(),
                    column["column_type"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(names, [("id", "TEXT"), ("produit", "TEXT")]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn refuses_a_path_outside_the_allowed_folders() {
        let folder = tempfile::tempdir().unwrap();
        let (app, id) = app(folder.path(), true);
        let parent = folder.path().parent().unwrap();
        let climbing = folder.path().join("..");
        for path in [parent, &climbing] {
            for route in ["folder", "columns"] {
                let uri = format!("/api/connections/{id}/files/{route}?path={}", encoded(path));
                let (status, body) = get(&app, &uri).await;
                assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
                assert_eq!(body["detail"]["code"], "outside_allowed_folders", "{body}");
            }
        }
        // A database is attached, not read.
        let uri = format!(
            "/api/connections/{id}/files/columns?path={}",
            encoded(&folder.path().join("main.db"))
        );
        let (status, body) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(body["detail"]["code"], "file_not_read", "{body}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn lists_no_folder_with_the_switch_off() {
        let folder = tempfile::tempdir().unwrap();
        let (app, id) = app(folder.path(), false);
        let (status, root) = get(&app, &format!("/api/connections/{id}/files")).await;
        assert_eq!(status, StatusCode::OK, "{root}");
        assert_eq!(root, json!({ "folders": null, "missing_extensions": [] }));
        let uri = format!(
            "/api/connections/{id}/files/folder?path={}",
            encoded(folder.path())
        );
        let (status, body) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
}
