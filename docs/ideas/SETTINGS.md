# Settings of the engines

This document gathers the ideas for showing and changing the settings of the engines (memory, threads, time zone, default order...), and the questions still open. Nothing is implemented. The subject was raised on 2026-12-05 for DuckDB (`duckdb_settings()`, `docs/roadmaps/DUCKDB.md`, step 7), then moved here: every engine has settings, so their display is a feature common to the connectors, designed once for all of them.

## 1. What each engine offers

| Engine | Reading | Change | Scopes |
|---|---|---|---|
| MySQL, MariaDB | `SHOW VARIABLES`, `performance_schema.session_variables` / `global_variables` (MySQL), `information_schema.SESSION_VARIABLES` / `GLOBAL_VARIABLES` (MariaDB) | `SET SESSION x = v`, `SET GLOBAL x = v` | session, global |
| SQLite | one `PRAGMA x` per setting; `PRAGMA pragma_list` names them, without their values | `PRAGMA x = v` | connection, database file (some pragmas are written in the file) |
| PostgreSQL (later) | `pg_settings`, `SHOW ALL` | `SET x = v`, `ALTER SYSTEM` | session, server |
| DuckDB | `duckdb_settings()`: name, value, description, type, scope | `SET x = v`, `RESET x` | `LOCAL` (the connection), `GLOBAL` (the instance) |

DuckDB 1.4.4 lists 133 settings, 111 `GLOBAL` and 22 `LOCAL` (measured on 2026-12-05 with its command-line shell; to measure again on DuckDB 2.0.1, embedded in Prisme). Examples: `memory_limit`, `threads`, `TimeZone`, `default_order`, `default_null_order`, `preserve_insertion_order`, `temp_directory`, `enable_external_access`, `allowed_directories`.

## 2. What Prisme already does

- The settings of a session are free, as `SET SESSION` for MySQL; `SET GLOBAL` is refused.
- The settings that would lift a protection (external access, allowed folders, extensions, secrets, temporary files of DuckDB) are refused under **Réglages de sécurité** (`docs/roadmaps/DUCKDB.md`, decision 3).
- The pragmas of SQLite and DuckDB are classified by a closed list (`crates/dialects/src/sqlite/pragmas.rs`, `duckdb/pragmas.rs`).
- In DuckDB, a `GLOBAL` setting changed in one editor changes it for every editor of the connection, which share one instance (README, DuckDB section).

## 3. Open questions

1. Place in the interface: not in the object navigator, which shows the objects of the databases. A panel of the activity bar, a window of the source, the connections manager?
2. Contract: a reader of the settings per connector, behind its own trait as the other concerns of an engine (`ExtensionReader` for the extensions), with a neutral type (name, value, description, type, scope).
3. Scope shown: the settings of the session only, or the global ones too, read-only?
4. SQLite: its values need one `PRAGMA` each; which ones are read, and which are refused because they write in the file?
5. Change: a gesture that writes `SET x = value` in the editor, without running it, or a form? The settings refused by **Réglages de sécurité** shown as such?
6. The settings of the connection itself (`init_sql`, the options of the file) and those of the session: one view or two?
