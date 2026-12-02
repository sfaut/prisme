# DuckDB: progress

Steps of the work on DuckDB 2.0 as a source, the third engine after MySQL / MariaDB and SQLite, and the second of the family of the sources held in files. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. The code of the connectors is factored first (steps 1 and 2), so that SQLite and DuckDB share everything that does not depend on their library.

DuckDB 2.0.0 was released on 2026-10-21 (long-term support), 2.0.1 on 2026-11-20 (https://duckdb.org/2026/10/21/announcing-duckdb-200, https://github.com/duckdb/duckdb/releases). The crate `duckdb` 1.20001.0 bundles 2.0.1 (https://crates.io/crates/duckdb).

## Decisions

Settled:

1. **Extensions**: `json`, `parquet` and `icu` are compiled into the executable. The others are installed and loaded (`INSTALL`, `LOAD`) from the official repository `core` only, under a switch **Extensions**: no automatic installation, no unsigned extension, no repository `community`; the extensions go into the data folder. The functions of extensions that write outside DuckDB (`postgres_execute`, `mysql_execute`...) are listed, and the list is reviewed with each version of DuckDB.
2. **Files read or written in SQL** (`read_csv`, `read_parquet`, globs, `COPY ... TO`, `EXPORT DATABASE`): only the folders allowed by the connection are reachable, which DuckDB enforces itself (`enable_external_access = false`, `allowed_directories`, `lock_configuration = true`, set once the session opened). Writing a file needs a switch **Écriture de fichiers**.
3. **Cargo feature `duckdb`, on by default**: build, tests, release and CI include DuckDB; `--no-default-features` builds without it. `Engine::Duckdb` and `Flavor::Duckdb` exist in both cases (reference tables, generated TypeScript types); without the feature, the registry answers `Unsupported`.
4. **Parsing**: the `DuckDbDialect` of `sqlparser`, completed by Prisme for the statements it does not read, as `mysql_parser.rs` and `sqlite_statements.rs` do. A statement that stays unparsed is refused (`UnparsedQueryRefused`), as for the other engines.

Proposed, each settled at its step:

5. **Version**: DuckDB 2.0.1, embedded (`duckdb = "=1.20001.0"`, features `bundled`, `json`, `parquet`, `bundled-icu`), read by `SELECT version()`; no oldest supported version, as for SQLite.
6. **Family `files`**, shared with SQLite: a main database and the databases attached to it, each at a location (`file`, `http`, `https`, `memory`). The databases of the connection go through the providers of Prisme: a remote database is a read-only copy in the cache. An `ATTACH 'https://...'` written in SQL needs `httpfs`, hence the switch **Extensions**.
7. **One DuckDB instance per session** (`OpenOptions::session_key`): its parallel connections, the navigator and the exports are clones of its connection (`try_clone`). The databases in memory are shared by the session without a file system of their own, and a file is never opened twice by one session.
8. **Namespaces of two levels**: catalog, then schema (`NamespaceLevel::Catalog`, `Schema`). The current namespace changes (`USE catalog.schema`, `switch_namespace`).
9. **Read-only**: a read-only session opens its instance with `access_mode = READ_ONLY` and attaches its databases `READ_ONLY`; a remote copy is always read-only.
10. **Switches**: **ATTACH / DETACH** for `ATTACH`, `DETACH`, `USE` and `CONNECT` written in SQL, `TYPE sqlite | postgres | mysql` included, `READ_ONLY` in a read-only session; **Maintenance** for `CHECKPOINT`, `FORCE CHECKPOINT`, `VACUUM`, `ANALYZE`; two new kinds of write, `FileWrite` and `Extensions`.
11. **Settings**: `SET` and `RESET` of the session, as `SET SESSION` for MySQL; `SET GLOBAL` refused. A closed list of the pragmas gives each its role, as `sqlite_pragmas.rs`. A temporary `CREATE SECRET` is accepted; the trace of the statements masks its secrets (`secret_mask.rs`, rule 7 of `CLAUDE.md`).
12. **Values**: read as Arrow batches (`stream_arrow`): the `Value` of `duckdb` panics on several Arrow types (`row.rs`). The text of each type is measured against DuckDB's own `CAST (... AS VARCHAR)`: numbers in plain decimal, `HUGEINT` and `DECIMAL` exact, nested types in DuckDB's writing (`[1, 2]`, `{'a': 1}`). `TypeFamily` gains `Boolean`, `Uuid`, `Interval`, `List`, `Struct`, `Map`, `Union`, `Variant`, each with its icon in the grid. DuckDB gives no origin of a result column.
13. **Outcome of a write**: the row `Count` that DuckDB returns for a write of data; no identifier of the row inserted (`RETURNING` exists), no notices.
14. **Catalog**: `duckdb_databases()`, `duckdb_schemas()`, `duckdb_tables()`, `duckdb_views()`, `duckdb_columns()`, `duckdb_constraints()`, `duckdb_indexes()`, `duckdb_sequences()`, `duckdb_functions()` (macros), `duckdb_types()`, `duckdb_triggers()` (2.0); comments by `COMMENT ON`; rows estimated by `estimated_size`. `ObjectKind` gains `Sequence`, `Macro`, `TableMacro`, `Type`. Of the system: the catalogs `system` and `temp`, the schemas `information_schema` and `pg_catalog`.
15. **Cancellation**: the `InterruptHandle` of `duckdb`; ending the session as for SQLite.
16. **Errors**: an error of the library is an answer of the engine (`FailureCause::Engine`), named by the type DuckDB gives it (`Catalog Error`, `Binder Error`...). The interface writes "DuckDB a répondu (Catalog Error)".
17. **Copy of a database in memory into a file**: `ATTACH` of the new file, `COPY FROM DATABASE`, `DETACH`.

## Contracts

What the factoring of steps 1 and 2 adds to the contracts of `docs/TODO-SQLITE.md`:

- **Synchronous engines** (`crates/connectors/src/blocking.rs`): besides the `Worker`, the reading of a result in a stream (`Message`, `Head`, the loop that sends the rows, `BlockingRows`, which implements `Rows`), the `Interrupt` trait and its `BlockingCanceller`, and the worker guarded by the end of its session (`Guarded`).
- **Sources held in files** (new module `crates/connectors/src/files/`): the local form of each database (`plan`, the protocols an engine reads natively left as they are), the databases a session attached itself (`known_of`, `attached_of`), the test of a source without its main database, the reservation of the file of a copy, and the opening and attaching of the databases, behind a trait `FileEngine` that each engine of the family implements.
- **Neutral values**: alignment of a family of types (`TypeFamily::is_right_aligned`), bytes in hexadecimal, a text that is not UTF-8 in hexadecimal, real numbers through `number_text`, for every engine.
- **Catalog**: a builder of the details of the tables (`TableDetailsBuilder`), shared by the readers of every engine.
- **Trace of the statements**: `sql_log::traced` for any error of a driver; the numbered parameters (`?1`, `$1`) written in the trace.
- **Identity of a source**: the state of an open database without the journal of SQLite; the namespace a target opens on given by its driver; the name of a database in its session neutral (a schema of SQLite, a catalog of DuckDB).
- **Dialect**: `DialectSpec` tells what a dialect attaches and maintains, and whether its lexical options are fixed, instead of tests of the SQLite dialect.
- **Family `files`**: its rules per engine in the capabilities (databases attached at most, reserved names, case of the names, options of the files), read by the server and the interface.
- **Namespaces of several levels** in the server and the internal database (current namespace of an editor, history of the queries).

## 0. Measures

Through `bench/duckdb/` (the crate `duckdb` at the version and with the features of Prisme, as `bench/sqlite`), recorded in `docs/SQL-COMPARISON.md`, new section "DuckDB embedded in Prisme", with their date.

- ✅ Build on Windows: duration, length of the `--target-dir`
- ✅ Instance per session: clones of a connection (`try_clone`), databases in memory seen by the clones
- ✅ One file opened by two instances of one process, read-write and read-only
- ✅ Empty file (0 bytes) opened as a database; file created by an `ATTACH`
- ✅ Name of the catalog of the main database: its alias, `main` allowed or not
- ✅ Read-only (`access_mode = READ_ONLY`) inherited by an `ATTACH`
- ✅ Interruption of a running query, connection kept
- ✅ Transaction state after an error (invalidation of 2.0, `default_transaction_invalidation_policy`)
- ✅ Outcome of a write: the row `Count` of `INSERT`, `UPDATE`, `DELETE`
- ✅ Text of every type, Arrow against `CAST (... AS VARCHAR)` (`HUGEINT`, `DECIMAL`, `DOUBLE`, `UUID`, `INTERVAL`, `TIMESTAMP WITH TIME ZONE`, `TIME WITH TIME ZONE`, `BIT`, `BIGNUM`, `VARIANT`, `GEOMETRY`, `ENUM`, `LIST`, `ARRAY`, `STRUCT`, `MAP`, `UNION`)
- ✅ Lexical rules: nested block comments, `$$` strings, `E''` strings, backslash
- ✅ Keywords: `duckdb_keywords()`
- ✅ `allowed_directories` with `lock_configuration`: reads, writes, `ATTACH`, globs
- ✅ Extensions: folder, installation from `core`, loading, without automatic installation
- ✅ `DuckDbDialect` of `sqlparser` 0.64 on a corpus of DuckDB 2.0 statements
- ⬜ `@duckdb/node-api` of `bench/sql` at 2.0.1

## 1. Factoring of the connectors

Nothing visible changes: SQLite and MySQL move onto the shared modules, the contract suite stays green.

- ⬜ `blocking`: reading in a stream, `BlockingRows`, `Interrupt`, `BlockingCanceller`, `Guarded`
- ⬜ Module `files` and trait `FileEngine`, implemented by SQLite
- ⬜ Neutral values: alignment, hexadecimal, real numbers through `number_text`
- ⬜ `TableDetailsBuilder`, used by MySQL and SQLite
- ⬜ `sql_log::traced` for any driver; numbered parameters in the trace
- ⬜ `api`: state of an open database, namespace of a target given by its driver, name of a database in its session
- ⬜ Checks and MySQL / SQLite walk-through on screen

## 2. Factoring of the dialects, the server and the interface

Nothing visible changes.

- ⬜ `DialectSpec`: attachments, maintenance, functions that write, fixed lexical options
- ⬜ Rules of the family `files` per engine in the capabilities; server (`connections.rs`) and interface (navigator, window **Attacher une base**, form of the files, groups of the switches) on them
- ⬜ Namespaces of several levels in the server; migration of the current namespace of the editors and of the history
- ⬜ Checks and MySQL / SQLite walk-through on screen

## 3. DuckDB dialect

- ⬜ `Dialect::Duckdb`, `DialectSpec`, `LexicalRules` (new flags if the measures ask for them: nested comments, `$$`)
- ⬜ `duckdb_statements.rs`: the statements `sqlparser` does not read, from the corpus of step 0 (`PRAGMA`, `INSTALL`, `LOAD`, `CHECKPOINT`, `USE`, `CONNECT`, `EXPORT DATABASE`, `IMPORT DATABASE`, `SUMMARIZE`, `DESCRIBE`, `SHOW`...)
- ⬜ `duckdb_pragmas.rs`; list of the functions of extensions that write outside DuckDB
- ⬜ Default limit (`FROM` first, `DESCRIBE`, `SUMMARIZE`...)
- ⬜ Classification: `FileWrite`, `Extensions`, `Attach`, `Maintenance`, settings of the session, `ends_transaction`; verbs
- ⬜ `keywords/duckdb.yaml`, checked against `duckdb_keywords()`

## 4. DuckDB connector

- ⬜ Cargo feature `duckdb`, on by default; `Engine::Duckdb`, `Flavor::Duckdb`
- ⬜ Registry of the instances of the sessions
- ⬜ `FileEngine`: opening, attaching, detaching, state, list of the databases
- ⬜ Arrow batches to cells; new `TypeFamily` variants
- ⬜ Outcome, errors, canceller
- ⬜ Configuration locked: allowed folders, extensions
- ⬜ Catalog in two levels: catalogs, schemas, objects, details, comments, rows
- ⬜ `attach`, `detach`, `databases`, `backup`
- ⬜ `Fixture` DuckDB in the contract suite

## 5. Server, DuckDB part

- ⬜ Migration: `engines`, `flavors`, `write_kinds` (`file_write`, `extensions`), allowed folders of a connection (comments, lengths, `CHECK`s)
- ⬜ `dialect_of`; validation of the connections by engine
- ⬜ Folder of the extensions in the data folder
- ⬜ Sessions: `USE`, catalogs read again after `ATTACH`, `DETACH`, `USE` written in SQL

## 6. DuckDB interface

Coded with the `frontend-design` skill, in Prisme's theme and rules, checked in both modes at a real 150 % scale.

- ⬜ Kind of source `duckdb` ready; form of the files with the allowed folders; step **Vérification**
- ⬜ Badge, light and dark
- ⬜ `FLAVORS`, `FALLBACK_DIALECTS`, `CTE_HINTS` (typed literals, bytes, structures), operations on the indexes
- ⬜ Navigator: catalogs, then schemas; new kinds of objects and their icons
- ⬜ Icons of the new families of types in the grid
- ⬜ Groups of the switches, messages of the errors

## 7. Possibilities of DuckDB

Each one proposed and validated on its own before it starts.

- ⬜ Progress of a running query (`query_progress`, a new capability)
- ⬜ `EXPLAIN ANALYZE` readable
- ⬜ Files of the allowed folders in the navigator (Parquet, CSV, JSON read by a `SELECT`)
- ⬜ Export of a result as Parquet
- ⬜ Extensions installed (`duckdb_extensions()`)
- ⬜ Settings (`duckdb_settings()`)
- ⬜ Secrets saved, encrypted (rule 7 of `CLAUDE.md`)
- ⬜ `SUMMARIZE` from the navigator

## 8. Documentation

- ⬜ `docs/DEVELOPER.md`: "DuckDB engine", "Adding an engine" after the factoring, tables of the internal database
- ⬜ `docs/V1.md` (sections 2.4, 2.5, 2.10, 3.2), `README.md`, `docs/QUESTIONS.md`, `CLAUDE.md` (feature on by default)
- ⬜ CI (`.github/workflows/ci.yaml`): cache, short `--target-dir` on Windows

## What DuckDB offers, by step

| Possibility | Steps |
|---|---|
| `.duckdb` files, databases in memory, `ATTACH` of DuckDB, SQLite, PostgreSQL, MySQL; `DETACH`, `USE`, `CONNECT` | 0, 3, 4, 5, 6 |
| Files read in SQL (`read_*`, globs), `COPY`, `EXPORT DATABASE`, `IMPORT DATABASE` | 3, 4, 7 |
| Extensions (`INSTALL`, `LOAD`), `httpfs`, secrets | 3, 4, 5, 7 |
| Nested types, `HUGEINT`, `UUID`, `INTERVAL`, `VARIANT`, `GEOMETRY`, `ENUM` | 0, 4, 6 |
| Macros, sequences, types, indexes, constraints, triggers (2.0), comments | 4, 6 |
| `SET`, `RESET`, `PRAGMA`, `SUMMARIZE`, `DESCRIBE`, `SHOW`, `EXPLAIN ANALYZE` | 3, 7 |
| Transactions (invalidation of 2.0), cancellation, progress | 0, 4, 7 |
| `CHECKPOINT`, `VACUUM`, `ANALYZE` | 3 |

## Open points, settled at their step

Raised or sharpened by the measures of step 0 (`docs/SQL-COMPARISON.md`, section 7):

- **Text of the values**: the formatter of Arrow differs from DuckDB's own text on many types (lists, structures, maps, unions, blobs, `BIT`, intervals, `DOUBLE` exponents, dates before year 1), misreads `UHUGEINT` (`-1`), loses the offset of `TIMETZ`, fails on `TIMESTAMPTZ` with a named zone and on infinite dates, and the crate cannot read `VARIANT` at all. Decision 12 needs a writer of its own for each Arrow type (with `arrow_lossless_conversion`), or the data chunks of the C interface read by Prisme.
- **Configuration locked against settings of the session**: once locked, DuckDB refuses every `SET` but `search_path`, `schema` and the variables (`TimeZone` included). Decisions 2 and 11 conflict: settings only in the SQL run at connection (before the lock), or no lock and the security settings refused by the classification.
- **Transaction state**: `is_autocommit()` of the crate always answers true; an error invalidates the transaction (2.0). The state is to read by `txid_current()` (two calls), or to follow from the statements run and their errors; the interface shows an aborted transaction.
- **Two sessions on one file**: a file held read-write by an instance cannot be opened by another one of the process, not even read-only. An instance shared by file between sessions, or a clear error.
- **Name of the catalog of the main database**: the name of its file without extension, `memory` in memory; `main`, `system`, `temp` reserved; names compared without their case. Settings that name the main database, or the name DuckDB gives.
- **New DuckDB database**: an empty file is not a DuckDB database; the file is created by DuckDB itself (opening read-write, or `ATTACH`), not by the provider `file`.
- **A SQLite file opened by DuckDB** goes through the extension `sqlite`, installed from the network by default: the folder of the extensions and the automatic installation are set when the instance opens, before any file.
- Nested schemas of 2.0: namespaces of variable depth.
- Automatic loading of the extensions already installed.
- Persistent secrets.
