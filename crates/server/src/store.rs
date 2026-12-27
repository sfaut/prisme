//! Internal database of Prisme: a SQLite file in WAL mode in the data folder.
//!
//! It keeps the users and the connections, then the notebooks. The schema
//! evolves through numbered SQL migrations (`migrations/internal/`), applied on
//! opening. `rusqlite` is synchronous: outside startup, accesses go through
//! dedicated blocking tasks (`spawn_blocking`).

use std::path::Path;
use std::sync::LazyLock;

use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};

/// Name of the internal database file in the data folder.
pub(crate) const FILE_NAME: &str = "prisme.db";

/// Migrations of the schema, in order. A published migration is never
/// modified again: any change goes through a new migration added at the end of
/// the list.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("../migrations/internal/0001_users.sql")),
        M::up(include_str!("../migrations/internal/0002_connections.sql")),
        M::up(include_str!(
            "../migrations/internal/0003_users_row_limit.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0004_connections_init_sql.sql"
        )),
        M::up(include_str!("../migrations/internal/0005_editors.sql")),
        M::up(include_str!(
            "../migrations/internal/0006_connections_session_timeout.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0007_connections_server_flavor.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0008_connections_show_system_schemas.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0009_server_settings.sql"
        )),
        M::up(include_str!("../migrations/internal/0010_users_names.sql")),
        M::up(include_str!(
            "../migrations/internal/0011_users_read_only_session.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0012_query_history.sql"
        )),
        M::up(include_str!("../migrations/internal/0013_debug_log.sql")),
        M::up(include_str!(
            "../migrations/internal/0014_users_console_retention.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0015_connections_server_version.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0016_users_indent_size.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0017_user_allowed_writes.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0018_query_history_run_exact.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0019_user_allowed_writes_temporary.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0020_query_history_navigator.sql"
        )),
        M::up(include_str!("../migrations/internal/0021_exports.sql")),
        M::up(include_str!(
            "../migrations/internal/0022_query_history_export.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0023_result_tabs_pivot.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0024_result_chunks.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0025_users_concat_max_bytes.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0026_users_pivot_refresh_ms.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0027_query_history_interrupted.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0028_console_editor.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0029_result_tabs_outcome.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0030_query_history_diagnostics.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0031_editors_navigator.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0032_editors_display.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0033_users_display.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0034_result_tabs_grid.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0035_editors_database.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0036_connections_connected_at.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0037_connections_by_family.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!("../migrations/internal/0038_write_kinds.sql")).foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0039_users_remote_locations.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0040_write_kinds_sqlite.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0041_engine_sqlite.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0042_query_history_databases.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0043_connection_file_options.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0044_users_closed_editors_retention.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0045_user_unqualified_names.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0046_editors_name_required.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0047_editors_rebuilt.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0048_connection_files_alias.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0049_editors_namespace.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0050_write_kinds_call.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0051_write_kinds_duckdb.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0052_engine_duckdb.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0053_connection_allowed_folders.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0054_users_time_zone.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0055_write_kinds_schemas.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0056_users_editor_save_ms.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0057_editors_library.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0058_result_tabs_ordinal.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0059_users_editor_max_mebibytes.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0060_users_editor_max_megabytes.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0061_connection_servers_tls.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0062_write_kinds_administration.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0063_write_kinds_server.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0064_engine_postgresql.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0065_result_chunks_single_run.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0066_result_chunks_runs.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0067_users_language.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0068_users_updates.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0069_engine_clickhouse.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0070_connection_servers_names.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0071_users_remote_max_megabytes.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0072_users_concat_max_bytes_bound.sql"
        )),
        M::up(include_str!("../migrations/internal/0073_documents.sql")).foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0074_editors_database_schema.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0075_editors_connection_in_use.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!("../migrations/internal/0076_notebooks.sql")),
        M::up(include_str!(
            "../migrations/internal/0077_notebook_cells.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0078_users_notebooks.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0079_notebook_runs.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0080_notebook_run_inputs.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0081_users_notebook_links.sql"
        )),
        M::up(include_str!("../migrations/internal/0082_users_charts.sql")),
        M::up(include_str!(
            "../migrations/internal/0083_result_tabs_chart.sql"
        )),
        M::up(include_str!(
            "../migrations/internal/0084_notebook_chart_cells.sql"
        ))
        .foreign_key_check(),
        M::up(include_str!(
            "../migrations/internal/0085_chart_setting_names.sql"
        )),
    ])
});

/// Errors accessing the internal database.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StoreError {
    /// SQLite error.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Failure of a schema migration.
    #[error("internal database migration: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

/// Opens (or creates) the internal database at `path` and brings its schema up to date.
pub(crate) fn open(path: &Path) -> Result<Connection, StoreError> {
    let mut connection = Connection::open(path)?;
    // WAL: reads do not block writes, and conversely.
    connection.pragma_update(None, "journal_mode", "WAL")?;
    prepare(&mut connection)?;
    Ok(connection)
}

/// Applies the pending migrations, then enables foreign keys.
fn prepare(connection: &mut Connection) -> Result<(), StoreError> {
    // A migration that rebuilds a table needs the foreign keys off
    // (https://sqlite.org/lang_altertable.html#otheralter), and the setting
    // does nothing inside the transaction of the migrations: it is set
    // before. Such a migration checks the foreign keys before its commit
    // (`M::foreign_key_check`).
    connection.pragma_update(None, "foreign_keys", "OFF")?;
    MIGRATIONS.to_latest(connection)?;
    // SQLite ignores foreign keys until this setting is enabled, connection by connection.
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

/// Was the database `connection` written by a version of Prisme newer than
/// this one: its schema is beyond the last migration this executable knows?
/// Such a database is not opened (`open` fails): the update restores its copy
/// (`updater/recovery.rs`).
pub(crate) fn is_newer_than_known(connection: &Connection) -> Result<bool, StoreError> {
    Ok(matches!(
        MIGRATIONS.current_version(connection)?,
        rusqlite_migration::SchemaVersion::Outside(_)
    ))
}

/// Creates the user `email` if it does not exist yet, and returns its id.
pub(crate) fn ensure_user(connection: &Connection, email: &str) -> Result<i64, StoreError> {
    connection.execute(
        "INSERT INTO users (email) VALUES (?1) ON CONFLICT (email) DO NOTHING",
        params![email],
    )?;
    let id = connection.query_row(
        "SELECT id FROM users WHERE email = ?1",
        params![email],
        |row| row.get(0),
    )?;
    Ok(id)
}

/// Opens an in-memory internal database, schema up to date, for the tests.
#[cfg(test)]
pub(crate) fn open_in_memory() -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    prepare(&mut connection).unwrap();
    connection
}

#[cfg(test)]
mod schema_document;

#[cfg(test)]
mod tests {
    use prisme_connectors::api::{Engine, Family};
    use prisme_connectors::flavor::Flavor;
    use prisme_connectors::location::Scheme;
    use prisme_dialects::classify::WriteKind;
    use serde_json::json;

    use super::*;

    /// In-memory internal database with the schema of migration `version`,
    /// opened as `prepare` opens it (foreign keys off during the migrations).
    fn at_version(version: usize) -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .unwrap();
        MIGRATIONS.to_version(&mut connection, version).unwrap();
        connection
    }

    /// Number of migrations of the oldest published version, v0.1.0: an
    /// update may start from a database that old (`docs/roadmaps/UPDATE.md`).
    const OLDEST_PUBLISHED_MIGRATIONS: usize = 8;

    #[test]
    fn the_cells_of_the_notebooks_keep_what_they_hold_and_their_numbers() {
        let mut connection = at_version(83);
        connection
            .execute_batch(
                "INSERT INTO users (id, email) VALUES (1, 'test@example.com');
                 INSERT INTO documents (id, user_id, name) VALUES (1, 1, 'Ventes');
                 INSERT INTO notebooks (id) VALUES (1);
                 INSERT INTO notebook_cells (id, notebook_id, kind, name, text)
                 VALUES (4, 1, 'sql', 'ventes', 'SELECT 1'), (9, 1, 'html', 'fin', '');
                 INSERT INTO notebook_sql_cells (id, source) VALUES (4, 'notebook');
                 DELETE FROM notebook_cells WHERE id = 9;",
            )
            .unwrap();
        MIGRATIONS.to_latest(&mut connection).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO notebook_cells (notebook_id, kind, name) VALUES (1, 'chart', 'courbe')",
            )
            .unwrap();
        // The number of a deleted cell is never given again.
        assert_eq!(connection.last_insert_rowid(), 10);
        let count = |table: &str| -> i64 {
            connection
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap()
        };
        assert_eq!(
            (count("notebook_cells"), count("notebook_sql_cells")),
            (2, 1)
        );
        connection
            .execute_batch("DELETE FROM notebook_cells WHERE id = 4")
            .unwrap();
        assert_eq!(count("notebook_sql_cells"), 0);
    }

    #[test]
    fn raises_a_database_of_the_oldest_published_version_to_the_current_schema() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        {
            let mut old = Connection::open(&path).unwrap();
            old.pragma_update(None, "journal_mode", "WAL").unwrap();
            old.pragma_update(None, "foreign_keys", "OFF").unwrap();
            MIGRATIONS
                .to_version(&mut old, OLDEST_PUBLISHED_MIGRATIONS)
                .unwrap();
            ensure_user(&old, "owner@example.com").unwrap();
            assert!(!is_newer_than_known(&old).unwrap());
        }
        let raised = open(&path).unwrap();
        let email: String = raised
            .query_row("SELECT email FROM users", [], |row| row.get(0))
            .unwrap();
        assert_eq!(email, "owner@example.com");
        let latest = open_in_memory();
        assert_eq!(
            usize::from(MIGRATIONS.current_version(&raised).unwrap()),
            usize::from(MIGRATIONS.current_version(&latest).unwrap())
        );
        assert!(!is_newer_than_known(&raised).unwrap());
    }

    #[test]
    fn migration_71_counts_the_largest_remote_file_in_megabytes() {
        let mut connection = at_version(70);
        // The former default, a value converted, the smallest and the largest.
        for (email, mebibytes) in [
            ("a@example.com", 1024),
            ("b@example.com", 2048),
            ("c@example.com", 1),
            ("d@example.com", 102_400),
        ] {
            let user = ensure_user(&connection, email).unwrap();
            connection
                .execute(
                    "UPDATE users SET remote_max_mebibytes = ?1 WHERE id = ?2",
                    params![mebibytes, user],
                )
                .unwrap();
        }

        MIGRATIONS.to_version(&mut connection, 71).unwrap();

        let megabytes: Vec<u32> = connection
            .prepare("SELECT remote_max_megabytes FROM users ORDER BY email")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(megabytes, [1000, 2148, 2, 100_000]);
    }

    #[test]
    fn migration_85_gives_the_saved_charts_the_names_of_abscisse() {
        let mut connection = at_version(84);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        // Every form of a value: number, switch, list, choice, text with a quote.
        let former = r#"{"areaOpacity":40.0,"axes.x.title":"a \"b\"","axes.y.grid":false,"bar.radius":3,"compute":"sum","every":2,"grouping":"part:weekday","heat.scale":"two","kind":"ranks","line.width":3,"order":["b","a"],"pie.content":["name"],"stack":"shares","units.mark":"path","units.mark.path":"M0 0H24V24Z","x":"kind"}"#;
        let renamed = json!({
            "line.areaOpacity": 40.0,
            "radar.areaOpacity": 40.0,
            "axes.x.title": "a \"b\"",
            "axes.y.grid": false,
            "bar.cornerRadius": 3,
            "funnel.cornerRadius": 3,
            "compute": "sum",
            "every": 2,
            "grouping": "part:day-of-week",
            "heatmap.diverging": "always",
            "kind": "ranking",
            "line.width": 3,
            "radar.width": 3,
            "seriesOrder": ["b", "a"],
            "pie.labelContent": ["name"],
            "stack": "share",
            "unit.shape": "path",
            "unit.shape.path": "M0 0H24V24Z",
            "x": "kind",
        });
        connection
            .execute(
                "UPDATE users SET charts = json_object('values', json(?1), 'palettes', json('[]'))",
                [former],
            )
            .unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO documents (id, user_id, name) VALUES (4, {user}, 'Sales'), (5, {user}, 'Notes');
                 INSERT INTO editors (id) VALUES (4);
                 INSERT INTO notebooks (id) VALUES (5);"
            ))
            .unwrap();
        connection
            .execute(
                "INSERT INTO result_tabs (editor_id, position, query, sql, chart)
                 VALUES (4, 0, 1, '', json_object('shown', json('true'), 'values', json(?1))), (4, 1, 1, '', '{}')",
                [former],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO notebook_cells (notebook_id, position, kind, name, display)
                 VALUES (5, 0, 'chart', 'a', json_object('chart', json_object('values', json(?1)))),
                        (5, 1, 'sql', 'b', '')",
                [former],
            )
            .unwrap();

        MIGRATIONS.to_version(&mut connection, 85).unwrap();

        let documents = |sql: &str| -> Vec<serde_json::Value> {
            connection
                .prepare(sql)
                .unwrap()
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .map(|text| serde_json::from_str(&text.unwrap()).unwrap_or_default())
                .collect()
        };
        assert_eq!(
            documents("SELECT charts FROM users"),
            [json!({ "values": renamed, "palettes": [] })]
        );
        assert_eq!(
            documents("SELECT chart FROM result_tabs ORDER BY position"),
            [json!({ "shown": true, "values": renamed }), json!({})]
        );
        assert_eq!(
            documents("SELECT display FROM notebook_cells ORDER BY position"),
            [
                json!({ "chart": { "values": renamed } }),
                serde_json::Value::Null
            ]
        );
    }

    #[test]
    fn a_connection_in_use_is_kept_and_goes_with_its_user() {
        let connection = open_in_memory();
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO connections (id, user_id, name, engine)
                     VALUES (7, {user}, 'local', 'mysql');
                 INSERT INTO documents (id, user_id, name) VALUES (4, {user}, 'Sales');
                 INSERT INTO editors (id, connection_id) VALUES (4, 7);"
            ))
            .unwrap();
        assert!(
            connection
                .execute("DELETE FROM connections WHERE id = 7", [])
                .is_err()
        );
        connection.execute("DELETE FROM users", []).unwrap();
        for table in ["connections", "documents", "editors"] {
            let left: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(left, 0, "{table}");
        }
    }

    #[test]
    fn migration_74_gives_the_database_and_the_schema_their_columns() {
        let mut connection = at_version(73);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        let long = format!(r#"["{}"]"#, "a".repeat(256));
        let cases = [
            ("mysql", r#"["shop"]"#, "shop", ""),
            ("clickhouse", r#"["shop"]"#, "shop", ""),
            ("postgresql", r#"["ventes","public"]"#, "ventes", "public"),
            ("duckdb", r#"["memory","main"]"#, "memory", "main"),
            ("sqlite", r#"["main"]"#, "", "main"),
            ("mysql", "[]", "", ""),
            ("mysql", long.as_str(), "", ""),
            // Without a connection, the namespace means nothing.
            ("", r#"["shop"]"#, "", ""),
        ];
        for (id, (engine, namespace, _, _)) in (1..).zip(cases) {
            if !engine.is_empty() {
                connection
                    .execute(
                        "INSERT INTO connections (id, user_id, name, engine) VALUES (?1, ?2, ?3, ?4)",
                        params![id, user, format!("c{id}"), engine],
                    )
                    .unwrap();
            }
            connection
                .execute(
                    "INSERT INTO documents (id, user_id, name) VALUES (?1, ?2, 'e')",
                    params![id, user],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO editors (id, connection_id, namespace) VALUES (?1, ?2, ?3)",
                    params![id, (!engine.is_empty()).then_some(id), namespace],
                )
                .unwrap();
        }

        prepare(&mut connection).unwrap();

        for (id, (engine, namespace, database, schema)) in (1..).zip(cases) {
            let names: (String, String) = connection
                .query_row(
                    "SELECT database_name, schema_name FROM editors WHERE id = ?1",
                    params![id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .unwrap();
            assert_eq!(
                names,
                (database.to_string(), schema.to_string()),
                "{engine} {namespace}"
            );
        }
    }

    #[test]
    fn migration_73_moves_the_library_to_the_documents() {
        let mut connection = at_version(72);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO connections (id, user_id, name, engine)
                     VALUES (7, {user}, 'local', 'mysql');
                 INSERT INTO editor_folders (id, user_id, parent_id, name)
                     VALUES (3, {user}, NULL, 'Sales'), (5, {user}, 3, 'Reports');
                 INSERT INTO editors (id, user_id, position, connection_id, namespace, name, sql,
                                      display, closed_at, created_at, updated_at, description,
                                      folder_id, saved_at)
                     VALUES (4, {user}, 2, 7, '[\"shop\"]', 'Top', 'SELECT 1', '{{}}', 'closed',
                             'created', 'updated', 'Best clients', 5, 'saved'),
                            (9, {user}, 0, NULL, '[]', 'Draft', '', '', '', 'c', 'u', '', NULL, '');
                 INSERT INTO editor_badges (id, user_id, name, hue)
                     VALUES (6, {user}, 'monthly', 'teal');
                 INSERT INTO editor_badge_links (editor_id, badge_id) VALUES (4, 6);
                 INSERT INTO result_tabs (id, editor_id, query, sql) VALUES (8, 4, 0, 'SELECT 1');
                 INSERT INTO result_chunks (tab_id, run, position, rows) VALUES (8, 0, 0, '[]');"
            ))
            .unwrap();

        prepare(&mut connection).unwrap();

        // Every value of the saved editor, at its new place.
        let saved: String = connection
            .query_row(
                "SELECT concat_ws('|', documents.user_id = ?1, position, connection_id, database_name,
                                  documents.name, sql, display, closed_at, documents.created_at,
                                  updated_at, description, document_folders.name, saved_at,
                                  document_badges.name, hue)
                 FROM documents
                 JOIN editors USING (id)
                 JOIN document_folders ON document_folders.id = folder_id
                 JOIN document_badge_links ON document_id = documents.id
                 JOIN document_badges ON document_badges.id = badge_id
                 WHERE documents.id = 4",
                params![user],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            saved,
            r#"1|2|7|shop|Top|SELECT 1|{}|closed|created|updated|Best clients|Reports|saved|monthly|teal"#
        );
        let count = |table: &str| -> i64 {
            connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap()
        };
        assert_eq!((count("documents"), count("editors")), (2, 2));

        // A folder that holds something is refused by the database itself.
        for folder in [3, 5] {
            let deleted = connection.execute(
                "DELETE FROM document_folders WHERE id = ?1",
                params![folder],
            );
            assert!(deleted.is_err(), "folder {folder}");
        }
        // A deleted document takes its editor, its results and its links along.
        connection
            .execute("DELETE FROM documents WHERE id IN (4, 9)", [])
            .unwrap();
        for table in [
            "editors",
            "result_tabs",
            "result_chunks",
            "document_badge_links",
        ] {
            assert_eq!(count(table), 0, "{table}");
        }
        // Its id is never given again.
        connection
            .execute(
                "INSERT INTO documents (user_id, folder_id, name) VALUES (?1, 5, 'Next')",
                params![user],
            )
            .unwrap();
        assert_eq!(connection.last_insert_rowid(), 10);
        // A user goes away with everything, folders not empty included.
        connection.execute("DELETE FROM users", []).unwrap();
        assert_eq!((count("documents"), count("document_folders")), (0, 0));
    }

    #[test]
    fn migration_72_bounds_the_longest_group_concat_to_a_megabyte() {
        let mut connection = at_version(71);
        for (email, bytes) in [
            ("a@example.com", 1000),
            ("b@example.com", 1_000_000),
            ("c@example.com", 1_048_576),
        ] {
            let user = ensure_user(&connection, email).unwrap();
            connection
                .execute(
                    "UPDATE users SET concat_max_bytes = ?1 WHERE id = ?2",
                    params![bytes, user],
                )
                .unwrap();
        }

        MIGRATIONS.to_version(&mut connection, 72).unwrap();

        let bytes: Vec<u32> = connection
            .prepare("SELECT concat_max_bytes FROM users ORDER BY email")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(bytes, [1000, 1_000_000, 1_000_000]);

        // The new column keeps a check on its bounds.
        let refused = connection.execute("UPDATE users SET concat_max_bytes = 1000001", []);
        assert!(refused.is_err());
    }

    #[test]
    fn migrations_46_and_47_name_the_editors_and_rebuild_their_table() {
        let mut connection = at_version(45);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO connections (id, user_id, name, engine, init_sql, session_timeout_minutes, show_system_schemas)
                 VALUES (7, ?1, 'local', 'mysql', '', 5, 0)",
                params![user],
            )
            .unwrap();
        for (id, name, connection_id) in [
            (1, "", Some(7)),
            (2, " \t ", Some(7)),
            (3, "", None),
            (4, "Sales", Some(7)),
        ] {
            connection
                .execute(
                    "INSERT INTO editors (id, user_id, name, connection_id) VALUES (?1, ?2, ?3, ?4)",
                    params![id, user, name, connection_id],
                )
                .unwrap();
        }

        connection
            .execute(
                "UPDATE editors SET sql = 'SELECT 1', display = '{}', database_name = 'shop', closed_at = '2026-11-01T00:00:00.000Z' WHERE id = 4",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO result_tabs (editor_id, query, sql) VALUES (4, 0, 'SELECT 1')",
                [],
            )
            .unwrap();

        MIGRATIONS.to_version(&mut connection, 47).unwrap();

        // Columns by role, the content of the editors and their result tabs kept.
        let columns: Vec<String> = connection
            .prepare("SELECT name FROM pragma_table_info('editors')")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            columns,
            [
                "id",
                "user_id",
                "position",
                "connection_id",
                "database_name",
                "name",
                "sql",
                "display",
                "closed_at",
                "created_at",
                "updated_at"
            ]
        );
        let kept: (String, String, String, String) = connection
            .query_row(
                "SELECT sql, display, database_name, closed_at FROM editors WHERE id = 4",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            kept,
            (
                "SELECT 1".to_string(),
                "{}".to_string(),
                "shop".to_string(),
                "2026-11-01T00:00:00.000Z".to_string()
            )
        );
        let tabs: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM result_tabs WHERE editor_id = 4",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tabs, 1);
        let index: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_index_list('editors') WHERE name = 'editors_user'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(index, 1);

        let names: Vec<String> = connection
            .prepare("SELECT name FROM editors ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(names, ["local", "local", "Nouvel éditeur", "Sales"]);
        assert!(
            connection
                .execute("UPDATE editors SET name = ' ' WHERE id = 4", [])
                .is_err()
        );
    }

    #[test]
    fn migrations_48_and_49_name_the_aliases_and_the_namespaces() {
        let mut connection = at_version(47);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO connections (id, user_id, name, engine, init_sql, session_timeout_minutes, show_system_schemas)
                 VALUES (7, ?1, 'files', 'sqlite', '', 5, 0)",
                params![user],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO connection_files (connection_id, position, schema_name, scheme, location)
                 VALUES (7, 0, 'main', 'memory', ''), (7, 1, 'Ref', 'file', 'D:/ref.db')",
                [],
            )
            .unwrap();
        for (id, database) in [(1, ""), (2, "shop")] {
            connection
                .execute(
                    "INSERT INTO editors (id, user_id, name, database_name) VALUES (?1, ?2, 'e', ?3)",
                    params![id, user, database],
                )
                .unwrap();
        }

        MIGRATIONS.to_version(&mut connection, 49).unwrap();

        let aliases: Vec<String> = connection
            .prepare("SELECT alias FROM connection_files ORDER BY position")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(aliases, ["main", "Ref"]);
        // The names reserved by the engine are the server's to check.
        connection
            .execute(
                "INSERT INTO connection_files (connection_id, position, alias, scheme, location)
                 VALUES (7, 2, 'temp', 'memory', '')",
                [],
            )
            .unwrap();

        let namespaces: Vec<String> = connection
            .prepare("SELECT namespace FROM editors ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(namespaces, ["[]", r#"["shop"]"#]);
        for refused in ["shop", "{}", ""] {
            assert!(
                connection
                    .execute(
                        "UPDATE editors SET namespace = ?1 WHERE id = 1",
                        params![refused]
                    )
                    .is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn migrations_are_valid() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn ensure_user_is_idempotent() {
        let connection = open_in_memory();
        let first = ensure_user(&connection, "owner@example.com").unwrap();
        let second = ensure_user(&connection, "owner@example.com").unwrap();

        assert_eq!(first, second);
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn rejects_too_long_email() {
        let connection = open_in_memory();
        let email = format!("{}@example.com", "a".repeat(250));
        assert!(ensure_user(&connection, &email).is_err());
    }

    #[test]
    fn gives_the_rights_on_the_tables_to_the_temporary_tables() {
        // Schema before the switches of the temporary tables (migration 0019).
        let mut connection = at_version(18);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO user_allowed_writes (user_id, kind) \
                 VALUES (?1, 'delete'), (?1, 'drop_table'), (?1, 'create_view')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare("SELECT kind FROM user_allowed_writes WHERE user_id = ?1 ORDER BY kind")
            .unwrap();
        let kinds: Vec<String> = statement
            .query_map(params![user], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            kinds,
            [
                "create_view",
                "delete",
                "drop_table",
                "drop_temporary_table"
            ]
        );
    }

    #[test]
    fn renames_the_explorer_action_to_navigator() {
        // Schema before the object navigator (migration 0020).
        let mut connection = at_version(19);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO query_history (user_id, started_at, action, sql) \
                 VALUES (?1, '2026-10-23T10:00:00Z', 'explorer', 'SHOW DATABASES'), \
                        (?1, '2026-10-23T10:00:01Z', 'run', 'SELECT 1')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare("SELECT action, sql FROM query_history ORDER BY id")
            .unwrap();
        let rows: Vec<(String, String)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                ("navigator".to_owned(), "SHOW DATABASES".to_owned()),
                ("run".to_owned(), "SELECT 1".to_owned())
            ]
        );
    }

    #[test]
    fn cuts_the_saved_rows_into_chunks() {
        // Schema before the chunks of the rows (migration 0024).
        let mut connection = at_version(23);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute("INSERT INTO editors (user_id) VALUES (?1)", params![user])
            .unwrap();
        let editor = connection.last_insert_rowid();
        let rows: Vec<Vec<Option<String>>> = (0..25_001)
            .map(|row| vec![Some(row.to_string()), None])
            .collect();
        connection
            .execute(
                "INSERT INTO result_tabs (editor_id, query, sql, rows) VALUES (?1, 0, 'SELECT 1', ?2)",
                params![editor, serde_json::to_string(&rows).unwrap()],
            )
            .unwrap();
        let tab = connection.last_insert_rowid();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare(
                "SELECT run, position, rows FROM result_chunks WHERE tab_id = ?1 ORDER BY position",
            )
            .unwrap();
        let chunks: Vec<(i64, i64, String)> = statement
            .query_map(params![tab], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            chunks
                .iter()
                .map(|(run, position, _)| (*run, *position))
                .collect::<Vec<_>>(),
            [(0, 0), (0, 1), (0, 2)]
        );
        let read: Vec<Vec<Option<String>>> = chunks
            .iter()
            .flat_map(|(_, _, text)| {
                serde_json::from_str::<Vec<Vec<Option<String>>>>(text).unwrap()
            })
            .collect();
        assert_eq!(read, rows);
    }

    #[test]
    fn keeps_the_saved_run_through_its_single_run_and_back() {
        // Schema before the runs of the chunks went (migration 0065) and came
        // back (0066): tab 1 saved its run 1, a refresh of run 2 never ended.
        let mut connection = at_version(64);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO editors (user_id, name) VALUES (?1, 'e')",
                params![user],
            )
            .unwrap();
        let editor = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO result_tabs (editor_id, query, sql, run) VALUES (?1, 0, 'SELECT 1', 1)",
                params![editor],
            )
            .unwrap();
        let tab = connection.last_insert_rowid();
        for (run, position, rows) in [(1, 0, "saved 0"), (1, 1, "saved 1"), (2, 0, "lost")] {
            connection
                .execute(
                    "INSERT INTO result_chunks (tab_id, run, position, rows) VALUES (?1, ?2, ?3, ?4)",
                    params![tab, run, position, rows],
                )
                .unwrap();
        }

        prepare(&mut connection).unwrap();
        let run: i64 = connection
            .query_row(
                "SELECT run FROM result_tabs WHERE id = ?1",
                params![tab],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(run, 0);
        let mut statement = connection
            .prepare(
                "SELECT run, position, rows FROM result_chunks WHERE tab_id = ?1 ORDER BY position",
            )
            .unwrap();
        let chunks: Vec<(i64, i64, String)> = statement
            .query_map(params![tab], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            chunks,
            [(0, 0, "saved 0".to_string()), (0, 1, "saved 1".to_string())]
        );
    }

    #[test]
    fn marks_the_queries_stopped_before_as_interrupted() {
        // Schema before the stops of the history (migration 0027).
        let mut connection = at_version(26);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO query_history (user_id, started_at, action, sql, error) VALUES \
                 (?1, '2026-11-16T22:44:54Z', 'run_all', 'SELECT SLEEP(20)', 'query interrupted by the user'), \
                 (?1, '2026-11-16T22:44:55Z', 'run', 'SELECT * FROM missing', 'Unknown table'), \
                 (?1, '2026-11-16T22:44:56Z', 'run', 'SELECT 1', '')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare("SELECT interrupted FROM query_history ORDER BY id")
            .unwrap();
        let interrupted: Vec<bool> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(interrupted, [true, false, false]);
    }

    #[test]
    fn moves_the_affected_rows_into_the_outcome() {
        // Schema before the outcome of the saved results (migration 0029).
        let mut connection = at_version(28);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute("INSERT INTO editors (user_id) VALUES (?1)", params![user])
            .unwrap();
        let editor = connection.last_insert_rowid();
        connection
            .execute(
                "INSERT INTO result_tabs (editor_id, query, sql, result) VALUES \
                 (?1, 0, 'DELETE FROM t', '{\"done\":true,\"affected_rows\":3}'), \
                 (?1, 1, 'SELECT 1', '{}')",
                params![editor],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare("SELECT result FROM result_tabs ORDER BY query")
            .unwrap();
        let results: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(results, [r#"{"done":true,"outcome":{"affected":3}}"#, "{}"]);
    }

    #[test]
    fn keeps_the_history_when_adding_the_diagnostics() {
        // Schema before the diagnostics action (migration 0030).
        let mut connection = at_version(29);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO query_history (user_id, started_at, action, sql, affected_rows, \
                 interrupted, editor_id) \
                 VALUES (?1, '2026-11-21T10:00:00Z', 'run', 'DELETE FROM t', 3, 1, 7)",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let row: (String, i64, bool, i64) = connection
            .query_row(
                "SELECT action, affected_rows, interrupted, editor_id FROM query_history",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(row, ("run".to_owned(), 3, true, 7));
        connection
            .execute(
                "INSERT INTO query_history (user_id, started_at, action, sql) \
                 VALUES (?1, '2026-11-21T10:00:01Z', 'diagnostics', 'SHOW WARNINGS')",
                params![user],
            )
            .unwrap();
    }

    #[test]
    fn moves_the_navigator_of_the_editors_into_their_display() {
        // Schema with the navigator of the editors (migration 0031).
        let mut connection = at_version(31);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO editors (user_id, navigator) VALUES \
                 (?1, '{\"open\":false,\"width\":320.5,\"expanded\":[\"sources\",\"source:1\"], \
                 \"scroll_top\":48,\"tables_by_rows\":[\"folder:tables:1/shop\"]}'), \
                 (?1, '{\"open\":true,\"width\":null,\"expanded\":[],\"scroll_top\":0}'), \
                 (?1, '')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let mut statement = connection
            .prepare("SELECT display FROM editors ORDER BY id")
            .unwrap();
        let displays: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let read = |json: &str| -> crate::editor_display::EditorDisplay {
            serde_json::from_str(json).unwrap()
        };
        let first = read(&displays[0]);
        assert!(!first.panels.navigator.open);
        assert_eq!(first.panels.navigator.size, Some(320.5));
        assert!(first.panels.editor.open && first.panels.console.open);
        assert!(!first.panels.explorer.open && !first.panels.results.open);
        assert_eq!(first.navigator.expanded, ["sources", "source:1"]);
        assert_eq!(first.navigator.scroll_top, 48.0);
        assert_eq!(first.navigator.tables_by_rows, ["folder:tables:1/shop"]);
        let second = read(&displays[1]);
        assert!(second.panels.navigator.open);
        assert_eq!(second.panels.navigator.size, None);
        assert!(second.navigator.tables_by_rows.is_empty());
        assert_eq!(displays[2], "");
    }

    #[test]
    fn keeps_the_settings_of_the_servers_when_their_names_grow() {
        // Schema before the longer names (migration 0070).
        let mut connection = at_version(69);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO connections (id, user_id, name, engine) VALUES (4, ?1, 'prod', 'mysql')",
                params![user],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO connection_servers (connection_id, host, port, username, \
                 password_secret, database_name, tls_mode, tls_authority) \
                 VALUES (4, 'db.local', 3307, 'app', x'0102', 'shop', 'verify_ca', 'pem')",
                [],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let kept: String = connection
            .query_row(
                "SELECT concat_ws('|', host, port, username, hex(password_secret), \
                 database_name, tls_mode, tls_authority) \
                 FROM connection_servers WHERE connection_id = 4",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, "db.local|3307|app|0102|shop|verify_ca|pem");
        connection
            .execute(
                "UPDATE connection_servers SET username = ?1, database_name = ?1",
                params!["d".repeat(255)],
            )
            .unwrap();
        // The settings still go with their connection.
        connection.execute("DELETE FROM connections", []).unwrap();
        let left: i64 = connection
            .query_row("SELECT count(*) FROM connection_servers", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn splits_the_connections_by_family() {
        // Schema before the connections by family (migration 0037).
        let mut connection = at_version(36);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO connections (id, user_id, name, engine, host, port, username, \
                 password_secret, database_name, init_sql, server_flavor, server_version, \
                 connected_at) VALUES \
                 (4, ?1, 'prod', 'mysql', 'db.local', 3307, 'app', x'0102', 'shop', \
                  'SET NAMES utf8mb4', 'mariadb', '10.11.11-MariaDB', '2026-11-20T10:00:00.000Z'), \
                 (9, ?1, 'old', 'mysql', 'localhost', 3306, 'root', x'03', '', '', \
                  'mysql', '8.0.40', '')",
                params![user],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO editors (user_id, connection_id) VALUES (?1, 4), (?1, 9)",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let servers: Vec<(i64, String, i64, String, Vec<u8>, String)> = connection
            .prepare(
                "SELECT connection_id, host, port, username, password_secret, database_name \
                 FROM connection_servers ORDER BY connection_id",
            )
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            servers,
            [
                (
                    4,
                    "db.local".to_owned(),
                    3307,
                    "app".to_owned(),
                    vec![1, 2],
                    "shop".to_owned()
                ),
                (
                    9,
                    "localhost".to_owned(),
                    3306,
                    "root".to_owned(),
                    vec![3],
                    String::new()
                )
            ]
        );
        let init_sql: String = connection
            .query_row("SELECT init_sql FROM connections WHERE id = 4", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(init_sql, "SET NAMES utf8mb4");
        // Only the connection whose probe was complete keeps it.
        let probes: Vec<(i64, String, String, String)> = connection
            .prepare("SELECT connection_id, flavor, version, connected_at FROM connection_probes")
            .unwrap()
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            probes,
            [(
                4,
                "mariadb".to_owned(),
                "10.11.11-MariaDB".to_owned(),
                "2026-11-20T10:00:00.000Z".to_owned()
            )]
        );
        let editors: Vec<i64> = connection
            .prepare("SELECT connection_id FROM editors ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(editors, [4, 9]);
        // The foreign keys hold the editors after the rebuild.
        assert!(
            connection
                .execute("DELETE FROM connections WHERE id = 9", [])
                .is_err()
        );
    }

    #[test]
    fn reference_tables_list_the_keys_of_the_connectors() {
        let connection = open_in_memory();
        let keys = |sql: &str| -> Vec<String> {
            connection
                .prepare(sql)
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let mut families: Vec<String> = Family::ALL.map(|f| f.key().to_owned()).to_vec();
        families.sort();
        assert_eq!(
            keys("SELECT key FROM setting_families ORDER BY key"),
            families
        );
        let mut engines: Vec<String> = Engine::ALL
            .map(|engine| format!("{}:{}", engine.key(), engine.family().key()))
            .to_vec();
        engines.sort();
        assert_eq!(
            keys("SELECT key || ':' || family FROM engines ORDER BY key"),
            engines
        );
        let mut flavors: Vec<String> = Flavor::ALL
            .map(|flavor| format!("{}:{}", flavor.key(), flavor.engine().key()))
            .to_vec();
        flavors.sort();
        assert_eq!(
            keys("SELECT key || ':' || engine FROM flavors ORDER BY key"),
            flavors
        );
        let mut schemes: Vec<String> = Scheme::ALL.map(|scheme| scheme.key().to_owned()).to_vec();
        schemes.sort();
        assert_eq!(keys("SELECT key FROM schemes ORDER BY key"), schemes);
    }

    #[test]
    fn write_kinds_list_the_kinds_of_the_dialects() {
        let connection = open_in_memory();
        let mut kinds: Vec<String> = connection
            .prepare("SELECT key FROM write_kinds ORDER BY key")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut expected: Vec<&str> = WriteKind::ALL.map(WriteKind::as_str).to_vec();
        expected.sort_unstable();
        kinds.sort();
        assert_eq!(kinds, expected);
    }

    #[test]
    fn keeps_the_switches_when_the_kinds_become_a_table() {
        // Schema before the reference table of the kinds (migration 0038).
        let mut connection = at_version(37);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO user_allowed_writes (user_id, kind) VALUES (?1, 'delete'), (?1, 'drop_event')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let kinds: Vec<String> = connection
            .prepare("SELECT kind FROM user_allowed_writes ORDER BY kind")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(kinds, ["delete", "drop_event"]);
        assert!(
            connection
                .execute(
                    "INSERT INTO user_allowed_writes (user_id, kind) VALUES (?1, 'unknown')",
                    params![user],
                )
                .is_err()
        );
    }

    #[test]
    fn splits_the_switch_of_the_schemas_by_verb() {
        // Schema before the switches of the schemas by verb (migration 0055).
        let mut connection = at_version(54);
        let user = ensure_user(&connection, "owner@example.com").unwrap();
        connection
            .execute(
                "INSERT INTO user_allowed_writes (user_id, kind) VALUES (?1, 'schemas'), (?1, 'call')",
                params![user],
            )
            .unwrap();

        prepare(&mut connection).unwrap();
        let kinds: Vec<String> = connection
            .prepare("SELECT kind FROM user_allowed_writes ORDER BY kind")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            kinds,
            ["alter_schema", "call", "create_schema", "drop_schema"]
        );
    }

    #[test]
    fn file_store_uses_wal() {
        let dir = tempfile::tempdir().unwrap();
        let connection = open(&dir.path().join(FILE_NAME)).unwrap();
        let mode: String = connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
}
