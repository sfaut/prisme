# SQLite engine

SQLite is the library that Prisme embeds (`rusqlite` 0.43.0, `bundled`: SQLite 3.54.1), the first engine of the family of the sources held in files. Its connector is `crates/connectors/src/sqlite/`, its dialect the `Dialect::Sqlite` of `crates/dialects`. Each behaviour of the library that a rule below relies on is measured by `bench/sqlite` and recorded in `docs/reference/SQL-COMPARISON.md`, section 6; the decisions are in `docs/roadmaps/SQLITE.md`.

## Version

The version is that of the library shipped, read by `sqlite_version()` when a session opens: no oldest supported version (`docs/roadmaps/V1.md`, section 2.10), no keyword limited to a version. `rusqlite` serves both the internal database and the sources: every crate takes the same version, as they share a single `libsqlite3-sys`. It is compiled without its memory statistics (`SQLITE_DEFAULT_MEMSTATUS=0`, set by `LIBSQLITE3_FLAGS` in `.cargo/config.toml`), as SQLite recommends: they take a global mutex on every allocation (`docs/reference/PERFORMANCES.md`, section 19). The heap limits of SQLite, which need them, are only read by the pragmas `soft_heap_limit` and `hard_heap_limit`, never set.

## Source and locations

A connection is a main database (schema `main`) and 0 to 10 databases attached to it, each one a schema and a location (`connection_files`, `Settings::Files`). Ten is the limit of SQLite (`SQLITE_MAX_ATTACHED`), given by its rules (`FilesRules::attached_max`); an engine without limit gives none, and the form then attaches as many databases as asked. The schema `temp` is reserved, and two databases cannot share a schema, whatever its case. A location (`crates/connectors/src/location.rs`) is:

| Protocol | Typed | Opened |
|---|---|---|
| `file` | an absolute path, with `\` or `/` (`D:\data\v.db`, `D:/data/v.db`, `/srv/v.db`), or a `file:///` URL | as it is, read-write unless the session is read-only |
| `http`, `https` | a public URL, without an account | a copy downloaded into the cache of the data folder (`cache/locations/<user>/`), always read-only (`mode=ro`); downloaded again only when the server says the file changed (`ETag`, `Last-Modified`), within the limits of the preferences (**Bases distantes**) |
| `memory` | `:memory:` | a database in memory of the session (`memdb`, see "Databases in memory") |

A protocol Prisme knows without serving it yet (`s3`, `ftp`...) is refused by a message that names it; a relative path, too. **Nouveau fichier** (new file) is only for `file`: the server asks the driver of the engine to create the database when the connection is saved (`Driver::create`): it reserves the file, refuses one that exists, and lets the engine write it (`FileEngine::initialize`: the empty file stays for SQLite, DuckDB writes its database there); the file is deleted again if the engine cannot write it or the connection is not saved (`crates/server/src/new_files.rs`).

## Opening a session

`crates/connectors/src/sqlite/databases.rs`. The connection:

1. computes the local form of each database on the async side (`files::plan`, shared with DuckDB): the path of a file, the copy of a remote file, found in the cache or downloaded, or the name of a database in memory;
2. opens the main database without `SQLITE_OPEN_CREATE`: a session never creates a file, and its attachments inherit the flag. A missing file, a file that is not a database or a file that cannot be read fails the opening, with its own failure (`ConnectFailure::FileNotFound`, `NotADatabase`, `FileUnreadable`, `Location` for a protocol or a download);
3. attaches the other databases, each by a URI that names its file system (`file:///D:/data/v.db?vfs=win32`, `vfs=unix` elsewhere; `file_uri`, `crates/dialects/src/sqlite/files.rs`), so that a file is read from the disk even on a main database in memory. A database that cannot be attached is left out: the session opens without it, and the identity of the source tells why (`SourceInfo::databases`, a state per database, the main one included). The interface shows it in a banner of the editor and in the **Vérification** (Check) step of the connections manager;
4. runs the SQL of the connection (**À la connexion**), whose statements may only change a setting of the connection: the pragmas of `SESSION_PRAGMAS` (`busy_timeout`, `cache_size`, `case_sensitive_like`, `defer_foreign_keys`, `foreign_keys`, `recursive_triggers`, `temp_store`), which the capabilities of the engine carry (`session_settings`) and the field states.

A read-only session (**Sessions en lecture seule**) opens its connection with `SQLITE_OPEN_READ_ONLY`, which its attachments inherit: the library refuses every write ("attempt to write a readonly database"), whatever the switches.

**Statistics of the query planner.** When the connection asks for it (**Mettre à jour les statistiques**, `FilesSettings::optimize`, off by default), the opening of a query session (`OpenOptions::refresh_statistics`, set by the server for the session's own connection only, not for its parallel connections, the navigator, the exports or a test) also runs `PRAGMA optimize=0x10002` on each file of the source, the form SQLite recommends when a connection that lasts opens: it analyzes the tables that need it, within a limit of rows it sets itself, and writes `sqlite_stat1`, where the catalog reads the row counts. `PRAGMA optimize` fails on a read-only connection, as the sessions are by default (`docs/reference/SQL-COMPARISON.md`, section 6): each file is refreshed on a read-write connection of its own, opened for that alone, on a thread of its own, without delaying the session (`crates/connectors/src/sqlite/statistics.rs`). Only the statistics are written there. The databases in memory and the copies of the remote databases are left out; a failure (file read-only on the disk, locked beyond 5 seconds) only shows in the history of the queries, where the statement is traced.

Testing a connection (`probe`) opens it the same way, then reads the identity. A main database that cannot be opened gets its state, the other databases theirs, attached to a database in memory in its place; a session, though, does not open without its main database.

## Sessions and connections

- **A thread per connection** (`crates/connectors/src/blocking.rs`): the library blocks, so each connection lives on a thread of its own, which runs the orders of the async side one after the other. A result sends its rows through a bounded channel, which holds the thread while the reader is behind.
- **Several connections per session**: the editor's, one per query run in parallel, the navigator's, the exports'. Each one opens the databases of the session, with the same key (`OpenOptions::session_key`): the databases in memory (`memdb`) are shared, and the databases attached to the session's connection, from the navigator or by an `ATTACH` written in SQL, are attached by the other connections too (`crates/server/src/query_session/shared.rs`). A database private to its connection (`ATTACH ':memory:'`) cannot be: the session then runs its batches in sequence, on its own connection.
- **Current schema**: SQLite has no statement that changes it. A session stays on `main` (`switch_namespace` refused, **Utiliser cette base** absent); a name without a schema is searched in `temp`, then `main`, then the attached databases in the order of their attachment, and an object created without a schema goes into `main` (`temp` for a temporary one).
- **Attaching and detaching** from the navigator (`Attachments::attach`, `detach`; WebSocket messages `attach`, `detach`), without a switch: **Attacher une base…** in the **⋮** menu of the source (an existing file or a database in memory, for the session or in the connection), **Détacher pour la session** and **Retirer de la connexion…** in the menu of an attached database. A `DETACH` fails while a transaction or a read uses the database ("database other is locked").
- **Copy of a database into a file** (`Attachments::backup`, WebSocket message `backup`): **Enregistrer dans un fichier…** in the menu of a database in memory, through the backup API of SQLite; a file that exists is refused. No switch: the copy writes no database of the session, so a read-only session copies too.
- **Import of a remote database** (`POST /api/connections/{id}/imports`): **Importer dans un fichier…** in the menu of a remote database, and **Importer…** beside its location in the form of the connection, saved and unchanged. Both ask for the new file in the window shared with the copy (`ConnectionNewFileDialog`); once downloaded, the file is the location of the database in the connection and in the input of the form, and the sessions of the connection close.

## Values and types

`crates/connectors/src/sqlite/statement.rs`. The first row of a result is read before its columns are sent: a statement fails at its first step as at its preparation (a broken constraint, a read-only database), and a column without a declared type takes the type of its first value.

- **Type of a column**: its declared type (`column_decltype`). A name of a type of another engine gives its family, as the user declared it: `BOOLEAN` / `BOOL`, `UUID` / `GUID`, `JSON` / `JSONB`, `ENUM`, `INTERVAL`, `DATE`, `DATETIME` / `TIMESTAMP`, `TIME`, `BIT`, the geometries (`GEOMETRY`, `POINT`, `LINESTRING`, `POLYGON`, their `MULTI` forms, `GEOMETRYCOLLECTION`). Any other name follows the rules of the affinity of SQLite: a name holding `INT` is an integer; `CHAR`, `CLOB` or `TEXT` a text; `BLOB` binary data; `REAL`, `FLOA` or `DOUB` a floating-point number; else a decimal. The CTE of a result writes a value of a column of bits or of a geometry by its class (`FlavorSpec.valuesTyped`): an integer as a number, a text as a string, bytes in hexadecimal. Without a declared type (an expression), the storage class of the first value: `INTEGER`, `REAL`, `TEXT`, `BLOB`, or `Other` when it is `NULL`. The value of a cell keeps its own class: SQLite types values, not columns.
- **Origin of a column**: its database, its table and its column (`column_metadata`), for the navigator and the grid.
- **Text of a value**: an integer in decimal; a real number in plain decimal, with the fewest digits that read back the same value (`100`, `100000000000000000000`, `0.0000001`; SQLite itself writes `100.0` and `1.0e+20`; `crates/connectors/src/number_text.rs`, `docs/roadmaps/SQLITE.md`, decision 14); a text as it is; a blob in hexadecimal (`0x...`), as MySQL shows its binary data.

## Outcome of a write

From `changes()` and `last_insert_rowid()`, once the statement ran. `changes()` keeps the count of the last write after a statement that writes nothing: it counts only when `total_changes()` grew. SQLite counts the rows a statement wrote itself, triggers left out: an `UPDATE` counts its rows found, changed or not; an upsert its rows inserted and updated together; a replacement its rows written, without those it deleted. The tab therefore tells the rows inserted, found or deleted (`sqlite::statement::outcome`), an upsert and a replacement their rows written together (**lignes concernées**, rows affected), and the row id of the row inserted when a statement inserted a single one. SQLite sends no warning: the engine has no notices (`notices` false), and the tab never shows any.

## Transactions

- Statements: `BEGIN [DEFERRED | IMMEDIATE | EXCLUSIVE] [TRANSACTION]`, `COMMIT` / `END`, `ROLLBACK`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`. `START TRANSACTION` is not SQLite: the library refuses it as a syntax error.
- State: read after each request by `is_autocommit()`, without a statement. A failed statement (a broken constraint, a syntax error) leaves the transaction open; `INSERT OR ROLLBACK` that fails rolls it back.
- An interruption inside a transaction rolls the whole transaction back: the rows written before the interrupted statement are gone.

## Cancellation

The canceller calls `sqlite3_interrupt` (`InterruptHandle` of `rusqlite`), from any thread: the running statement stops at once with "interrupted", and the connection stays usable. An interruption sent while no statement runs stops nothing; ending the session marks it ended too, so that the orders still waiting fail instead of running.

## Errors

An error of the library is an answer of the engine (`FailureCause::Engine`, `crates/connectors/src/sqlite/failure.rs`): its extended code, the name of that code and its message. The interface writes "SQLite a répondu (SQLITE_CONSTRAINT_UNIQUE, code 2067)". The other errors of `rusqlite` (a value it cannot convert, a statement it refuses) are the driver's, which the interface names "Le pilote de connexion (rusqlite) a signalé".

## Catalog

`crates/connectors/src/sqlite/catalog.rs`, read on the thread of the connection by the pragmas of the library:

- one level of namespaces, the schemas (`NamespaceLevel::Schema`): `main`, the attached databases, and `temp` once the connection created a temporary object. `temp` is a schema of the system, hidden when the connection hides its system schemas. Each schema of the navigator carries the protocol of its location (`file`, `https`), `memdb` or `memory` (see "Databases in memory");
- tables, views, and tables of the system (`sqlite_schema`, `sqlite_sequence`, `sqlite_stat1`..., and the shadow tables of the virtual tables) in their own folder; no procedure, function nor event, which SQLite does not have;
- the row count of each table that `ANALYZE` measured, read in `sqlite_stat1` (`rows_estimate`): that of its last `ANALYZE`; a table never analyzed shows none;
- the comments of the tables, views, columns, indexes and triggers, read in the text of their `CREATE` (see `docs/guides/DEVELOPER.md`, section "Comments of the objects");
- columns, indexes, foreign keys, references and triggers, in the neutral forms of MySQL: the primary key is an index named `PRIMARY`, even that of a rowid table; the column `INTEGER PRIMARY KEY` is `auto_increment`, as SQLite fills it; a foreign key, which SQLite does not name, is named by its number in its table (`fk_0`); the index of a constraint keeps the name SQLite gives it (`sqlite_autoindex_t_1`).

## Dialect

- **Lexical rules** (`crates/dialects/src/lib.rs`, read by the splitter and the editor): `--` opens a comment without a space after it, `#` opens none; a block comment does not nest; the backslash escapes nothing; a quote is doubled (`'it''s'`); names in double quotes, backticks or square brackets (`[a b]`); the body of a trigger (`BEGIN ... END;`) holds its `;` without a `DELIMITER` command.
- **Keywords**: `crates/dialects/keywords/sqlite.yaml`, the 147 keywords of the library, checked against `sqlite3_keyword_name` by the test `sqlite_keywords_are_those_of_the_library`.
- **Parser**: the `SQLiteDialect` of `sqlparser`, with the statements Prisme parses itself: `PRAGMA`, `DETACH`, `VACUUM`, `REINDEX`, and `CREATE VIRTUAL TABLE` with any module arguments (`crates/dialects/src/sqlite/statements.rs`).
- **Default limit** (`crates/dialects/src/limit.rs`): `LIMIT -1` and `LIMIT a, b` are limits written. A `LIMIT` belongs to a `SELECT`: a query whose last term is a `VALUES` takes none (`capped`), and Prisme stops reading it after the extra row.
- **Session settings**: the pragmas of the connection (`SESSION_PRAGMAS`), with a value, change like a `SET SESSION` of MySQL, in the editor and in the SQL of the connection.

## Writes and pragmas

The classification (`crates/dialects/src/classify.rs`) gives each statement its switches, as for MySQL (`docs/roadmaps/V1.md`, section 2.4). What SQLite adds:

- two switches of its own: **ATTACH / DETACH** (an `ATTACH` or `DETACH` written in SQL, for the session, read-only sessions included; the file within the restrictions of "Databases in memory") and **Maintenance** (`VACUUM`, `REINDEX`, `ANALYZE`, and the pragmas that write in the file: `optimize`, `wal_checkpoint`, `incremental_vacuum`, and the function `pragma_optimize()`);
- the switches SQLite does not need: `TRUNCATE`, `RENAME` of the tables, the functions, procedures and events. The settings show every switch for every engine, and the tooltip of each one names the engines it concerns (`GET /api/write-kinds`);
- `INSERT OR REPLACE` and `REPLACE` need `INSERT` and `DELETE`, `UPDATE OR REPLACE` needs `UPDATE` and `DELETE`, `ON CONFLICT DO UPDATE` needs `INSERT` and `UPDATE`; `CREATE VIRTUAL TABLE` needs `CREATE TABLE`; `CREATE INDEX` and `DROP INDEX` need `ALTER TABLE`, `REINDEX` needs **Maintenance**;
- a table of the schema `temp`, written `temp.t` or created by `CREATE TEMP TABLE`, is a temporary table, and an index named in `temp` an operation on a temporary table;
- pragmas: SQLite runs an unknown pragma without an error, and reads `name = value` and `name(value)` alike, so the text alone cannot tell a read from a setting. A closed list of the pragmas of the library gives each its role (`crates/dialects/src/sqlite/pragmas.rs`): a read without a value; a read with an argument (`table_info(t)`); a setting of the connection; a write in the file, under **Maintenance**. Any other assignment, and a pragma out of the list, are refused. The `pragma_*()` functions read in a `SELECT`;
- always refused: `VACUUM INTO` (a file written outside the switches), triggers (`CREATE TRIGGER`, whose body would write later under no switch), and an `ATTACH` of a computed name or a relative path.

CSV files are read by the module `csv` of the connector (`crates/connectors/src/sqlite/csv_table.rs`, `docs/roadmaps/SQLITE.md`, decision 22), registered on every connection once its databases are attached: `CREATE VIRTUAL TABLE temp.t USING csv(filename = 'D:\data\t.csv', header = yes)`, with the parameters `filename`, `header`, `columns`, `schema`, `delimiter`, `quote` and `flexible` listed at the top of the module. Every value is a text, read-only; a value that is not UTF-8 fails the read. A row of another width than the table is read as the extension `csv` of SQLite reads it (`docs/reference/SQL-COMPARISON.md`, section 6): a missing value is an empty text, the values beyond the width are ignored; `flexible = no` makes it fail the read instead (`ReaderBuilder::flexible` of the crate `csv`, kept with the table). With **Dossiers autorisés** (`FilesAccess::allowed_folders`), the module reads only the files of `files::Reach`: those of the allowed folders, by an absolute path without `..`, and those of the databases of the connection. It checks the path each time a table opens, so a table kept in a database file is checked too, whoever wrote it; one out of the allowed folders cannot be read, described nor dropped in such a session.

With **Dossiers autorisés**, an `ATTACH` reaches the same files (`docs/roadmaps/SQLITE.md`, decision 23), written in SQL or asked from the navigator: an authorizer of SQLite (`restrict`, `crates/connectors/src/sqlite/databases.rs`) refuses the name of any other file, read as a path or as a URI of the default file system, and an `ATTACH` by an expression, whose name it cannot read; SQLite answers "not authorized". Prisme attaches the databases of the connection by a literal for the authorizer to read their names, and a database in memory (`':memory:'`, `memdb`) is always attached. The tests of the server give `files_connection` its folder as allowed folder, and turn the switch off for `memory_connection`, whose tests attach files of temporary folders.

## Interface

What the interface knows of SQLite (`web/src/api/flavors.ts`, `FLAVORS.sqlite`), besides its capabilities:

- **Editor**: operators `*+-%<>!=&|/~`, parameters `@`, `:`, `?`, `$`; no `_charset` cast nor unquoted bit literal; names in square brackets highlighted as names (`editorDialect`, `web/src/components/editor/sqlDialect.ts`).
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`, `inClause.ts`): rows written `(…)` without `ROW`, dates and times as texts (SQLite has no typed literal of a date), bytes in hexadecimal (`X'FF001A'`), names in double quotes, the backslash doubled nowhere. A CTE for another dialect follows that dialect's default lexical rules.
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX "s".new_index_name ON "t" (...)`, the schema on the index name; `REINDEX "s"."i"`; `DROP INDEX "s"."i"`, never for `PRIMARY` nor an index whose name starts with `sqlite_`. SQLite has no `ALTER INDEX`: no renaming.
- **Badge**: teal (`--badge-sqlite`, `web/src/assets/main.css`).
- **Connections manager**: the form of the sources held in files (`ConnectionFormFiles.vue`: main database, attached databases, SQL run at connection with the pragmas it accepts, schema `temp` in the navigator), and the **Vérification** step database by database (`ConnectionCheckFiles.vue`).

## Databases in memory

Decided on 2026-11-23. The measures behind each point are in `docs/reference/SQL-COMPARISON.md`, section 6.

### Why the main database in memory is a `memdb` database

A SQLite connection whose main database is **En mémoire** (or a `:memory:` database of its settings, or one attached from the navigator) holds a scratch database that lives with its session. A session opens several connections on the same source: the editor's, one per query run in parallel (Ctrl+Shift+Enter), the navigator's, the exports'. A database opened as `:memory:` belongs to its connection alone: a table created in the editor would be missing from the navigator, the parallel queries and the exports. The connector therefore opens these databases in the file system (VFS) `memdb` of SQLite, under a name of the session (`file:/prisme/<session key>/<schema>?vfs=memdb`, `crates/connectors/src/sqlite/databases.rs`): every connection of the session sees the same database, freed once the last one closes.

Two kinds of databases in memory follow, which the navigator tells apart by their badge (`docs/roadmaps/SQLITE.md`, step 6):

| Badge | Database | Seen by |
|---|---|---|
| `memdb` | Main database **En mémoire**, `:memory:` database of the settings or attached from the navigator | Every connection of the session |
| `memory` | `ATTACH ':memory:'` written in SQL | Its connection alone: the batches of the session then run in sequence on it |

### Why `ATTACH` written in SQL has restrictions

SQLite opens an attached database in the file system of the main database, unless the `ATTACH` names another one. On a main database in `memdb`, `ATTACH 'D:\data\sales.db' AS sales` thus attaches an empty database in memory named after the path, and never reads the file: `SELECT * FROM sales.orders` answers "no such table", and a `CREATE TABLE sales.t` writes into memory, lost with the session. On a main database held in a file, the same `ATTACH` reads the file. The behaviour comes from the choice of `memdb`, which the user does not see; the same text works in SQLite alone (`sqlite3 :memory:`). Prisme answers for it.

The file of an `ATTACH` written in SQL is therefore (`crates/dialects/src/sqlite/files.rs`):

- a literal absolute path (`D:\data\sales.db`, `D:/data/sales.db`, `/srv/sales.db`), refused on a main database in memory;
- `':memory:'`;
- the URI of a file in the file system of the disk, its only parameter `vfs`, which names it: `vfs=win32` on Windows, `vfs=unix` on Linux and macOS (`file:///D:/data/sales.db?vfs=win32`, `file:/D:/data/sales.db?vfs=win32`, `file:D:/data/sales.db?vfs=win32`, `file://localhost/D:/data/sales.db?vfs=win32`). Naming the file system opens the file on the disk whatever the main database.

Refused, before anything runs:

- a computed name (`'/srv/' || 'sales.db'`) and a relative path, read from the folder where Prisme runs: the classification of the statement (`crates/dialects/src/classify.rs`), a write that no switch allows (`write_forbidden`);
- any other URI: `vfs=memdb` would name a database in memory of another session, of the same user or of another, and the parameters `mode` and `cache` would change the opening that the connector chose (read-only, no creation of a file). Same refusal;
- a path alone on a connection whose main database is in memory: the connector (`check_attached_paths`, `crates/connectors/src/sqlite/driver.rs`) gives `attach_path_in_memory`, whose message gives the URI to write for the system Prisme runs on (`file:///D:/data/sales.db?vfs=win32` on Windows, `file:///srv/sales.db?vfs=unix` elsewhere).

The attachments of the navigator and of the settings go through that URI already (`file_uri`, `crates/dialects/src/sqlite/files.rs`): only the `ATTACH` written in SQL meets these restrictions.

### Solutions considered

| Solution | Decision | Reason |
|---|---|---|
| One connection shared by the editor, the parallel queries, the navigator and the exports | Dropped | A SQLite connection runs one statement at a time: the parallel queries would run in sequence, the navigator and the exports would wait for a long query, and an interruption stops every statement of its connection. |
| `:memory:` on each connection | Dropped | Each connection would get a database of its own: a table created in the editor would be missing elsewhere. |
| Shared cache (`file::memory:?cache=shared`) instead of `memdb` | Dropped | SQLite discourages the shared cache, and its locks between the connections of a session were never measured; `memdb` gives the same sharing. |
| Prisme rewrites the path of the `ATTACH` into its URI, the editor unchanged | Dropped | The user types one text and Prisme runs another. |
| Prisme rewrites the text of the editor before running it | Dropped | The editor would hold a form tied to one system (`vfs=win32` fails on Linux), and its text would change under the user's eyes. |
| Let the path alone through, the limit documented | Dropped | It attaches an empty database without a word, against rule 2 of `CLAUDE.md` (never a silent approximation). |
| A badge on the main database alone, without a refusal | Dropped | It warns the user beforehand, but does not prevent the empty database. Kept alongside the refusal. |
| Refuse the path alone, the message giving the URI for the system, and a badge `memdb` / `memory` in the navigator | **Kept** | The user writes what runs, the refusal explains the cause and the fix, the badge shows the file system beforehand. |
