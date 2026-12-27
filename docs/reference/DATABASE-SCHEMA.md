# Schema of the databases of Prisme

What Prisme keeps, table by table and column by column (`docs/roadmaps/NOTEBOOK.md`, decision 7). `cargo test` compares this document with the real databases (`crates/server/src/store/schema_document.rs`): tables, columns, types, keys, default values and diagrams. A migration updates it in the same commit.

- **Dates** are texts in UTC, in ISO 8601, to the millisecond; `now` is the instant of the insertion.
- **Booleans** are integers, 0 or 1.
- **Key** gives the table a column refers to, and what the deletion of the row referred to does: `CASCADE` deletes this row too, `SET NULL` empties the column, `NO ACTION` refuses the deletion.

## Internal database (SQLite)

The file `prisme.db` of the data folder, opened by `crates/server/src/store.rs`. Its migrations are in `crates/server/migrations/internal/`.

```mermaid
erDiagram
    connections |o--o{ editors : connection_id
    connections ||--o{ connection_allowed_folders : connection_id
    connections ||--o{ connection_files : connection_id
    connections ||--o| connection_file_options : connection_id
    connections ||--o| connection_probes : connection_id
    connections ||--o| connection_servers : connection_id
    connections |o--o{ notebook_runs : connection_id
    connections |o--o{ notebook_sql_cells : connection_id
    document_badges ||--o{ document_badge_links : badge_id
    document_folders |o--o{ document_folders : parent_id
    document_folders |o--o{ documents : folder_id
    documents ||--o{ document_badge_links : document_id
    documents ||--o| editors : id
    documents ||--o| notebooks : id
    editors ||--o{ result_tabs : editor_id
    engines ||--o{ connections : engine
    engines ||--o{ flavors : engine
    engines ||--o{ notebook_runs : engine
    flavors ||--o{ connection_probes : flavor
    notebook_cells ||--o{ notebook_runs : cell_id
    notebook_cells ||--o| notebook_sql_cells : id
    notebook_runs ||--o{ notebook_run_columns : run_id
    notebook_runs ||--o{ notebook_run_reads : run_id
    notebook_cells ||--o{ notebook_run_reads : cell_id
    notebooks ||--o{ notebook_cells : notebook_id
    result_tabs ||--o{ result_chunks : tab_id
    schemes ||--o{ connection_files : scheme
    setting_families ||--o{ engines : family
    users ||--o{ connections : user_id
    users ||--o{ document_badges : user_id
    users ||--o{ document_folders : user_id
    users ||--o{ documents : user_id
    users ||--o{ exports : user_id
    users ||--o{ query_history : user_id
    users ||--o{ user_allowed_writes : user_id
    users ||--o{ user_unqualified_names : user_id
    write_kinds ||--o{ user_allowed_writes : kind
```

### Documents

The editors and the notebooks. A row of `documents` and the row of its kind have the same `id`.

#### `documents`

What the editors and the notebooks have in common.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the document, never given again after a deletion. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | Owner. |
| `folder_id` | `INTEGER` or `NULL` | `document_folders`, `NO ACTION` |  | Folder of a saved document; `NULL` at the root of the library, and for a draft. |
| `position` | `INTEGER` |  | `0` | Rank of the tab among the open documents of the user. |
| `name` | `TEXT` |  |  | Name, never blank, 100 characters at most. |
| `description` | `TEXT` |  | empty | What the document does, written in its card, 300 characters at most. |
| `saved_at` | `TEXT` |  | empty | Date of the first save in the library; empty for a draft, purged after its closing. |
| `closed_at` | `TEXT` |  | empty | Date of the closing; empty for an open document. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |
| `updated_at` | `TEXT` |  | `now` | Date of the last change. |

#### `document_folders`

Folders of the library, in a tree without depth limit. Two folders of the same place have different names, case ignored.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the folder. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | Owner. |
| `parent_id` | `INTEGER` or `NULL` | `document_folders`, `NO ACTION` |  | Folder holding this one; `NULL` at the root. A folder that is not empty is not deleted. |
| `name` | `TEXT` |  |  | Name, never blank, 100 characters at most. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |

#### `document_badges`

Badges that sort the saved documents across the folders. A badge no document carries is deleted.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the badge. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | Owner. |
| `name` | `TEXT` |  |  | Name, unique per user, case ignored, 50 characters at most. |
| `hue` | `TEXT` |  |  | Hue of the palette of the theme (`BadgeHue`). |

#### `document_badge_links`

Badges carried by each document.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `document_id` | `INTEGER` | primary; `documents`, `CASCADE` |  | Document carrying the badge. |
| `badge_id` | `INTEGER` | primary; `document_badges`, `CASCADE` |  | Badge carried. |

#### `editors`

What an SQL editor has of its own.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary; `documents`, `CASCADE` |  | Document of the editor. |
| `connection_id` | `INTEGER` or `NULL` | `connections`, `NO ACTION` |  | Connection of the editor; `NULL` as long as none is chosen. A connection in use is not deleted. |
| `database_name` | `TEXT` |  | empty | Last current database of the session (a catalog in DuckDB); empty when there is none, or when the engine lacks the level. |
| `schema_name` | `TEXT` |  | empty | Last current schema of the session; empty when there is none, or when the engine lacks the level. |
| `sql` | `TEXT` |  | empty | Text of the editor. |
| `display` | `TEXT` |  | empty | Display, in JSON (`EditorDisplay`); empty as long as none is saved. |

#### `notebooks`

What a notebook has of its own.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary; `documents`, `CASCADE` |  | Document of the notebook. |
| `display` | `TEXT` |  | empty | Display, in JSON (`NotebookDisplay`): width of the column, panels, active cell; empty as long as none is saved. |

#### `notebook_cells`

Cells of the notebooks. Two cells of the same notebook have different names, case ignored.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the cell, never given again after a deletion. |
| `notebook_id` | `INTEGER` | `notebooks`, `CASCADE` |  | Notebook of the cell. |
| `position` | `INTEGER` |  | `0` | Rank in the notebook, from 0. |
| `kind` | `TEXT` |  |  | What the text is: `sql`, `markdown`, `html`, or `chart` for the name of a cell. |
| `name` | `TEXT` |  |  | Name by which the other cells read the result, never blank, 100 characters at most. |
| `text` | `TEXT` |  | empty | Text; for a chart, the name of the cell whose result it draws, empty as long as none is chosen. |
| `display` | `TEXT` |  | empty | Display, in JSON (`CellDisplay`): what the cell shows, heights, grid, chart; empty as long as none is saved. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |
| `text_changed_at` | `TEXT` |  | `now` | Date of the last change of the text. |

#### `notebook_sql_cells`

Where the text of a SQL cell runs.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary; `notebook_cells`, `CASCADE` |  | Cell. |
| `source` | `TEXT` |  |  | `connection`, or `notebook` for the results of the other cells. |
| `connection_id` | `INTEGER` or `NULL` | `connections`, `NO ACTION` |  | Connection; `NULL` as long as none is chosen, and for a cell of the notebook. A connection in use is not deleted. |
| `database_name` | `TEXT` |  | empty | Database of the run (a catalog in DuckDB); empty for that of the connection, or when the engine lacks the level. |
| `schema_name` | `TEXT` |  | empty | Schema of the run; empty for that of the connection, or when the engine lacks the level. |

#### `notebook_runs`

Runs of the cells. Of each cell, the last successful run and the last one attempted are kept; their rows are in the file of the notebook.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the run, never given again after a deletion. |
| `cell_id` | `INTEGER` | `notebook_cells`, `CASCADE` |  | Cell that ran. |
| `text` | `TEXT` |  |  | Text that ran; the one of the cell may have changed since. |
| `source` | `TEXT` |  |  | `connection`, or `notebook` for the results of the other cells. |
| `connection_id` | `INTEGER` or `NULL` | `connections`, `SET NULL` |  | Connection; `NULL` for a run on the notebook, and once the connection is deleted. |
| `engine` | `TEXT` | `engines`, `NO ACTION` |  | Engine that wrote the values, whose form their texts follow. |
| `database_name` | `TEXT` |  | empty | Current database of the session; empty when the engine lacks this level. |
| `schema_name` | `TEXT` |  | empty | Current schema of the session; empty when the engine lacks this level. |
| `started_at` | `TEXT` |  | `now` | Date of the start. |
| `ended_at` | `TEXT` |  | empty | Date of the end; empty while it runs. |
| `outcome` | `TEXT` |  | `'running'` | `running`, `success`, `error`, or `stopped` by the user. |
| `error` | `TEXT` |  | empty | What went wrong, as JSON (`ErrorDetail`); empty without an error. |
| `report` | `TEXT` |  | empty | What the last statement did, as JSON (`RunReport`), to show it; empty before its end. |
| `row_count` | `INTEGER` |  | `0` | Rows received. |
| `received_bytes` | `INTEGER` |  | `0` | Volume received, in bytes. |
| `execution_us` | `INTEGER` |  | `0` | Time of the server until the columns of the result, in microseconds. |
| `transfer_us` | `INTEGER` |  | `0` | Time of the transfer of the rows, in microseconds. |
| `chosen_database` | `TEXT` |  | empty | Database that the cell chose; empty for that of the connection, or when the engine lacks the level. |
| `chosen_schema` | `TEXT` |  | empty | Schema that the cell chose; empty for that of the connection, or when the engine lacks the level. |

#### `notebook_run_columns`

Columns of the result of a run; none for a run that returned no rows.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `run_id` | `INTEGER` | primary; `notebook_runs`, `CASCADE` |  | Run. |
| `position` | `INTEGER` | primary |  | Rank in the result, from 0. |
| `name` | `TEXT` |  |  | Name given by the server: possibly empty, or that of another column. |
| `type_family` | `TEXT` |  |  | Family of its type (`TypeFamily`). |
| `type_name` | `TEXT` |  |  | Type, as the server names it. |
| `origin_schema` | `TEXT` |  | empty | Database of the table the column reads; empty for an expression. |
| `origin_table` | `TEXT` |  | empty | Table the column reads; empty for an expression. |
| `origin_column` | `TEXT` |  | empty | Column of this table; empty for an expression. |
| `origin_primary_key` | `INTEGER` |  | `0` | 1 if the column belongs to the primary key of its table. |

#### `notebook_run_reads`

Results that a run on the notebook read: a cell read that ran again since leaves the run out of date.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `run_id` | `INTEGER` | primary; `notebook_runs`, `CASCADE` |  | Run that read. |
| `cell_id` | `INTEGER` | primary; `notebook_cells`, `CASCADE` |  | Cell read. |
| `read_run_id` | `INTEGER` |  |  | Run of this cell whose result was read, without a foreign key: the next success of the cell deletes it. |

#### `result_tabs`

Result tabs of the editors, saved as the run goes.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the tab. |
| `editor_id` | `INTEGER` | `editors`, `CASCADE` |  | Editor of the tab. |
| `position` | `INTEGER` |  | `0` | Rank among the tabs of the editor. |
| `query` | `INTEGER` |  |  | Rank of the query in its batch, from 0. |
| `sql` | `TEXT` |  |  | Text of the query. |
| `name` | `TEXT` |  | empty | Name given by the user; empty for the default one. |
| `pinned` | `INTEGER` |  | `0` | 1 when the next batch keeps the tab. |
| `result` | `TEXT` |  | `'{}'` | State of the result, in JSON (`SavedResult`): columns, durations, error. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |
| `pivot` | `TEXT` |  | `'{}'` | Configuration of the Pivoteur, in JSON (`TabPivot`). |
| `grid` | `TEXT` |  | empty | Display of the grid, in JSON (`GridDisplay`); empty as long as none is saved. |
| `ordinal` | `INTEGER` |  | `0` | Number shown in the label of the tab. |
| `run` | `INTEGER` |  | `0` | Run whose chunks make the saved result; a refresh writes those of the next run. |
| `chart` | `TEXT` |  | `'{}'` | Chart of the result, in JSON (`ResultChart`): shown or not, settings changed. |

#### `result_chunks`

Rows of the results, in chunks.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `tab_id` | `INTEGER` | primary; `result_tabs`, `CASCADE` |  | Tab of the rows. |
| `run` | `INTEGER` | primary |  | Run of the tab that wrote the chunk. |
| `position` | `INTEGER` | primary |  | Rank of the chunk in its run, from 0. |
| `rows` | `TEXT` |  |  | Rows of the chunk, in JSON: an array of rows, each one an array of texts or nulls. |

### Connections

The settings of a connection are split by family of engine: `docs/guides/DEVELOPER.md`, section "Connections in the internal database".

#### `connections`

Connections to the sources, with the settings every engine shares.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the connection. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | Owner. |
| `name` | `TEXT` |  |  | Name, unique per user, 100 characters at most. |
| `engine` | `TEXT` | `engines`, `NO ACTION` |  | Engine of the source. |
| `init_sql` | `TEXT` |  | empty | Statements run each time a connection to the source opens. |
| `session_timeout_minutes` | `INTEGER` |  | `5` | Minutes a session stays open after its page is closed; 0 closes it at once. |
| `show_system_schemas` | `INTEGER` |  | `1` | 1 when the navigator shows the system namespaces. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |

#### `connection_servers`

Settings of a server reached over the network. Only the password is encrypted.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `connection_id` | `INTEGER` | primary; `connections`, `CASCADE` |  | Connection of the settings. |
| `host` | `TEXT` |  |  | Name or IP address of the server. |
| `port` | `INTEGER` |  |  | TCP port. |
| `username` | `TEXT` |  |  | Account. |
| `password_secret` | `BLOB` |  |  | Password, encrypted with the master key (AES-256-GCM). |
| `database_name` | `TEXT` |  | empty | Database selected on connection; empty for none. |
| `tls_mode` | `TEXT` |  | `'prefer'` | Use of TLS (`TlsMode`): `disable`, `prefer`, `require`, `verify_ca`, `verify_full`. |
| `tls_authority` | `TEXT` |  | empty | Certificates of the authorities that check the server, in PEM; empty for those known to Prisme. |

#### `connection_files`

Databases of a connection held in files.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `connection_id` | `INTEGER` | primary; `connections`, `CASCADE` |  | Connection of the database. |
| `position` | `INTEGER` | primary |  | Rank: 0 for the main database, then the order of attachment. |
| `alias` | `TEXT` |  |  | Name of the database in the sessions, unique in the connection. |
| `scheme` | `TEXT` | `schemes`, `NO ACTION` |  | Protocol of the location. |
| `location` | `TEXT` |  | empty | Absolute path or URL; empty for `memory`. |

#### `connection_file_options`

Options of a connection held in files. A connection without a row has the defaults.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `connection_id` | `INTEGER` | primary; `connections`, `CASCADE` |  | Connection of the options. |
| `optimize` | `INTEGER` |  | `0` | 1 when each session refreshes the statistics of its files at its opening (`PRAGMA optimize`). |
| `allowed_folders_only` | `INTEGER` |  | `1` | 1 when the statements reach only the allowed folders and the files of the databases. |

#### `connection_allowed_folders`

Folders the statements of a connection held in files reach.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `connection_id` | `INTEGER` | primary; `connections`, `CASCADE` |  | Connection of the folder. |
| `position` | `INTEGER` | primary |  | Rank of the folder, from 0. |
| `path` | `TEXT` |  |  | Absolute path, unique in the connection. |

#### `connection_probes`

Last successful connection of each connection. One never connected has no row.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `connection_id` | `INTEGER` | primary; `connections`, `CASCADE` |  | Connection probed. |
| `flavor` | `TEXT` | `flavors`, `NO ACTION` |  | Flavor detected. |
| `version` | `TEXT` |  |  | Version, as the source gives it. |
| `connected_at` | `TEXT` |  | `now` | Date of the connection. |

### Reference tables

Keys the code knows, filled by the migrations and checked by the tests.

#### `setting_families`

Families of settings; each one names the table of the settings of its connections.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `key` | `TEXT` | primary |  | `server` or `files`. |

#### `engines`

Engines, one per connector (`Engine`).

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `key` | `TEXT` | primary |  | Key of the engine. |
| `family` | `TEXT` | `setting_families`, `NO ACTION` |  | Family of the settings of its connections. |

#### `flavors`

Flavors an engine detects on connection (`Flavor`).

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `key` | `TEXT` | primary |  | Key of the flavor. |
| `engine` | `TEXT` | `engines`, `NO ACTION` |  | Engine that detects it. |

#### `schemes`

Protocols of the locations of the files (`Scheme`).

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `key` | `TEXT` | primary |  | `file`, `http`, `https` or `memory`. |

#### `write_kinds`

Kinds of write that a switch allows (`WriteKind`).

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `key` | `TEXT` | primary |  | Key of the kind. |

### Users and preferences

One user on a workstation. The bounds of the preferences are in `crates/server/src/settings.rs`.

#### `users`

Users, with their profile and their preferences.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the user. |
| `email` | `TEXT` |  |  | Address, unique. |
| `password_hash` | `TEXT` |  | empty | Hash of the password (argon2); empty on a workstation. |
| `created_at` | `TEXT` |  | `now` | Date of creation. |
| `row_limit` | `INTEGER` |  | `1000` | Rows of a result, when the query sets no limit. |
| `last_name` | `TEXT` |  | empty | Last name. |
| `first_name` | `TEXT` |  | empty | First name. |
| `read_only_session` | `INTEGER` |  | `1` | 1 when the database itself refuses the writes of the sessions. |
| `history_retention_days` | `INTEGER` |  | `30` | Days the history of the queries is kept. |
| `debug_retention_days` | `INTEGER` |  | `30` | Days the debug log is kept. |
| `indent_size` | `INTEGER` |  | `4` | Indentation of the SQL editor, in spaces. |
| `pivot_refresh_ms` | `INTEGER` |  | `1000` | Shortest delay between two computations of the Pivoteur during the reception, in milliseconds. |
| `theme` | `TEXT` |  | `'system'` | `system`, `light` or `dark`. |
| `display` | `TEXT` |  | empty | Display of the interface, in JSON (`UserDisplay`); empty as long as none is saved. |
| `remote_connect_timeout_seconds` | `INTEGER` |  | `10` | Longest wait for the connection to a web server, in seconds. |
| `remote_download_timeout_minutes` | `INTEGER` |  | `5` | Longest download of a remote file, in minutes. |
| `remote_cache_days` | `INTEGER` |  | `30` | Days an unused copy of a remote file is kept. |
| `closed_editors_retention_days` | `INTEGER` |  | `1` | Days a closed draft can be reopened. |
| `time_zone` | `TEXT` |  | empty | Time zone of the sessions, an IANA name; empty for that of the system. |
| `zoned_text` | `TEXT` |  | `'session'` | Text of a timestamp with time zone: in the zone of the `session`, or in `utc`. |
| `editor_save_ms` | `INTEGER` |  | `1000` | Delay between the last change of a text and its save, in milliseconds. |
| `editor_max_megabytes` | `INTEGER` |  | `10` | Largest text of an editor, in megabytes. |
| `language` | `TEXT` |  | empty | Code of the language of the interface; empty for that of the browser. |
| `update_check` | `INTEGER` |  | `1` | 1 when Prisme checks for its newer versions. |
| `update_mode` | `TEXT` |  | `'offer'` | What Prisme does with a newer version: `warn`, `offer` or `auto`. |
| `update_ignored_version` | `TEXT` |  | empty | Version the user ignores; empty for none. |
| `update_seen_version` | `TEXT` |  | empty | Last version whose notes were shown; empty for none. |
| `remote_max_megabytes` | `INTEGER` |  | `1000` | Largest remote file downloaded, in megabytes. |
| `concat_max_bytes` | `INTEGER` |  | `1000` | Longest text of a `GROUP_CONCAT` of the Pivoteur, in bytes. |
| `notebook_sql_lines` | `INTEGER` |  | `10` | Largest automatic height of the SQL of a cell, in lines. |
| `notebook_result_rows` | `INTEGER` |  | `8` | Height of a result in a notebook, in rows. |
| `notebook_width_percent` | `INTEGER` |  | `100` | Width of the column of a new notebook, in percent of the room. |
| `notebook_link_levels` | `INTEGER` |  | `10` | Links between cells drawn side by side in the list of a notebook. |
| `notebook_link_gap` | `INTEGER` |  | `3` | Gap between two of these links, in pixels. |
| `charts` | `TEXT` |  | `'{}'` | Settings of the charts and palettes of the user, in JSON (`ChartPreferences`). |

#### `user_allowed_writes`

Writes a user allows, one row per switch turned on.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `user_id` | `INTEGER` | primary; `users`, `CASCADE` |  | User of the switch. |
| `kind` | `TEXT` | primary; `write_kinds`, `NO ACTION` |  | Kind of write allowed. |

#### `user_unqualified_names`

Statements a user lets name an object without its database, one row per guard turned off.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `user_id` | `INTEGER` | primary; `users`, `CASCADE` |  | User of the guard. |
| `kind` | `TEXT` | primary |  | Kind of statement (`QualifiedKind`). |

#### `server_settings`

Settings of the instance, in a single row.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Always 1. |
| `listen_port` | `INTEGER` |  | `8484` | Port Prisme listens on. |

### Activity

These rows outlive the connections and the documents they name: they hold the name of the connection or the number of the editor, without a foreign key.

#### `query_history`

Queries sent to the sources, shown in the console.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the query. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | User of the query. |
| `started_at` | `TEXT` |  |  | Date it was sent. |
| `action` | `TEXT` |  |  | What sent it: `run`, `navigator`, `export`... |
| `connection_name` | `TEXT` |  | empty | Name of the connection at that time. |
| `sql` | `TEXT` |  |  | Text sent. |
| `duration_us` | `INTEGER` |  | `0` | Time until the result or its columns, in microseconds. |
| `transfer_us` | `INTEGER` |  | `0` | Time of the transfer of the rows, in microseconds; 0 when not measured. |
| `returns_rows` | `INTEGER` |  | `0` | 1 when the query returns rows. |
| `row_count` | `INTEGER` |  | `0` | Rows received. |
| `affected_rows` | `INTEGER` |  | `0` | Rows changed. |
| `truncated` | `INTEGER` |  | `0` | 1 when the row limit cut the result. |
| `error` | `TEXT` |  | empty | Message of the failure; empty on success. |
| `interrupted` | `INTEGER` |  | `0` | 1 when the user stopped the query. |
| `editor_id` | `INTEGER` |  | `0` | Editor of the session; 0 outside an editor. |

#### `debug_log`

Lines of the log of the server and notifications of the interface.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the line. |
| `logged_at` | `TEXT` |  |  | Date of the line. |
| `level` | `TEXT` |  |  | `error`, `warn`, `info`, `debug` or `trace`. |
| `source` | `TEXT` |  |  | `server` or `interface`. |
| `target` | `TEXT` |  | empty | Module that wrote the line; empty for the interface. |
| `message` | `TEXT` |  |  | Text, 2,000 characters at most. |
| `editor_id` | `INTEGER` |  | `0` | Editor concerned; 0 outside an editor. |

#### `exports`

Full exports, whose files are in the folder `exports`.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `id` | `INTEGER` | primary |  | Number of the export. |
| `user_id` | `INTEGER` | `users`, `CASCADE` |  | User of the export. |
| `connection_name` | `TEXT` |  | empty | Name of the connection at that time. |
| `name` | `TEXT` |  |  | Name of the file offered on download. |
| `sql` | `TEXT` |  |  | Query exported. |
| `file` | `TEXT` |  | empty | Name of the file in the folder. |
| `state` | `TEXT` |  | `'running'` | `running`, `ready`, `failed`, `cancelled` or `interrupted`. |
| `row_count` | `INTEGER` |  | `0` | Rows written, known at the end. |
| `byte_count` | `INTEGER` |  | `0` | Size of the file, known at the end. |
| `expected_rows` | `INTEGER` |  | `0` | Rows announced before the export; 0 when unknown. |
| `error` | `TEXT` |  | empty | Failure, in JSON (`ErrorDetail`); empty otherwise. |
| `created_at` | `TEXT` |  | `now` | Date of the start. |
| `ended_at` | `TEXT` |  | empty | Date of the end; empty while it runs. |

## Files of the notebooks (DuckDB)

One file per notebook, `<name of the notebook> (§<id>).duckdb`, in the folder `notebooks` of the data folder, opened by `crates/server/src/notebooks/files.rs`. Its migrations are in `crates/server/migrations/notebooks/` (`docs/roadmaps/NOTEBOOK.md`, decisions 8, 10, 11 and 40).

- Schema `prisme`: the tables below, in which no cell writes.
- Schema `results`: one table per cell, under its name, that holds the rows of its last successful run in the order received; followed by ` (partial)`, the table a run fills, or left by a stopped one. Their columns have the types of DuckDB that keep the values of the server whole (`crates/connectors/src/duckdb/results/conversion.rs`).
- Schema `main`: the tables of the user, which Prisme never cleans.

`run_id` is a number of `notebook_runs`, in the internal database: no foreign key goes from one file to the other, and Prisme puts them back in agreement when the file opens.

#### `prisme.schema_version`

Version of the file, in one row.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `version` | `INTEGER` |  |  | Number of the last migration applied. |

#### `prisme.result_tables`

Run each table of the schema `results` comes from.

| Column | Type | Key | Default | Content |
| --- | --- | --- | --- | --- |
| `run_id` | `BIGINT` |  |  | Run, a row of `notebook_runs`. |
| `table_name` | `VARCHAR` |  |  | Table of the schema `results`. |
