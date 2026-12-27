# DuckDB: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-02 | 2026-12-02 | 2026-12-05 | 2026-12-13 | v0.17.0 (2026-12-06) |
>
> **Left**: features common to the engines, moved to `docs/ideas/`.

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on DuckDB 2.0 as a source, the third engine after MySQL / MariaDB and SQLite, and the second of the family of the sources held in files. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. The code of the connectors is factored first (steps 1 and 2), so that SQLite and DuckDB share everything that does not depend on their library.

DuckDB 2.0.0 was released on 2026-10-21 (long-term support), 2.0.1 on 2026-11-20 (https://duckdb.org/2026/10/21/announcing-duckdb-200, https://github.com/duckdb/duckdb/releases). The crate `duckdb` 1.20001.0 bundles 2.0.1 (https://crates.io/crates/duckdb).

## Decisions

Settled on 2026-12-02, the measures of step 0 behind them (`docs/reference/SQL-COMPARISON.md`, section 7):

1. **Extensions**: `json`, `parquet` and `icu` are compiled into the executable. The others are installed (`INSTALL`, `FORCE INSTALL`, `UPDATE EXTENSIONS`) from the official repository `core` only, under a switch **Extensions**; the folder of the extensions (in the data folder), no automatic installation, no repository `community` and no unsigned extension are set when the instance opens, before any file (a SQLite file opened by DuckDB would install its extension from the network). The extensions installed load by themselves on their first use, and `LOAD` needs no switch. The functions of extensions that write outside DuckDB (`postgres_execute`, `mysql_execute`...) are listed, and the list is reviewed with each version of DuckDB.
2. **Files read or written in SQL** (`read_csv`, `read_parquet`, globs, `COPY ... TO`, `EXPORT DATABASE`, `ATTACH`): only the folders allowed by the connection, and its own files, are reachable, which DuckDB enforces itself (`allowed_directories`, `allowed_paths`, `enable_external_access = false`), under a switch **Dossiers autorisés**, on by default: off, DuckDB reaches every file Prisme reaches. Writing a file needs a switch **Écriture de fichiers**. The configuration is not locked (`lock_configuration`): a lock refuses every setting of the session, `TimeZone` included.
3. **Settings of security**: a `SET`, `RESET` or `PRAGMA` of a closed list of settings (external access, allowed folders and paths, `lock_configuration`, the settings of the extensions, `secret_directory`, `temp_directory`) is refused under a switch **Réglages de sécurité**, on by default. Every other setting of the session is free, as `SET SESSION` for MySQL.
4. **Cargo feature `duckdb`, on by default**, the first build taking 27 minutes: build, tests, release and CI include DuckDB; `--no-default-features` builds without it. `Engine::Duckdb` and `Flavor::Duckdb` exist in both cases (reference tables, generated TypeScript types); without the feature, the registry answers `Unsupported`.
5. **Parsing**: the `DuckDbDialect` of `sqlparser`, completed by Prisme for the statements it does not read (23 of the 121 measured), as `mysql/parser.rs` and `sqlite/statements.rs` do. A statement that stays unparsed is refused (`UnparsedQueryRefused`), as for the other engines.
6. **Version**: DuckDB 2.0.1, embedded (`duckdb-neo = "=0.20001.0"`, features `bundled-json`, `bundled-parquet`, `bundled-icu`, decision 38; first `duckdb = "=1.20001.0"`), read by `SELECT version()`; no oldest supported version, as for SQLite.
7. **Family `files`**, shared with SQLite: a main database and the databases attached to it, each at a location (`file`, `http`, `https`, `memory`). The databases of the connection go through the providers of Prisme: a remote database is a read-only copy in the cache. An `ATTACH 'https://...'` written in SQL needs `httpfs`, hence the switch **Extensions**.
8. **One DuckDB instance per connection and mode** (read-only or not), shared by every editor open on it: their sessions, parallel queries, navigators and exports are clones of its connection (`try_clone`). Several editors use one file without conflict, under one limit of memory and one set of threads (an instance takes about 15 to 20 MB and 110 threads on 22 cores). The databases in memory, the attachments, the extensions loaded and the secrets are those of the instance, common to its editors; the temporary tables and the current namespace are those of each connection. A session in the other mode on a file the instance holds gets a clear error: a file held by an instance cannot be opened by another one of the process.
9. **Namespaces of variable depth**: catalog, schema, then the nested schemas of 2.0 (`NamespaceLevel::Catalog`, `Schema`). The current namespace changes (`USE catalog.schema`, `switch_namespace`).
10. **Name of the catalogs**: the main database takes the name DuckDB gives it (its file without extension, `memory` in memory), shown and not editable in the form; the attached databases are named by the user. `main`, `system`, `temp` and `memory` are refused by the form, whatever their case, as DuckDB refuses them.
11. **New DuckDB database**: **Nouveau fichier** asks the engine to create it (the driver creates the database when the connection is saved; an empty file is not a DuckDB database); an `ATTACH` written in SQL of a missing file creates it too, under **ATTACH / DETACH**, in the allowed folders.
12. **Read-only**: a read-only session opens its instance with `access_mode = READ_ONLY`, whose attachments are read-only too; a remote copy is always read-only. Amended on 2026-12-27: the databases in memory are attached with `READ_WRITE` in such an instance, as DuckDB opens none read-only.
13. **Switches**: **ATTACH / DETACH** for `ATTACH`, `DETACH`, `USE` and `CONNECT` written in SQL, `TYPE sqlite | postgres | mysql` included; **Maintenance** for `CHECKPOINT`, `FORCE CHECKPOINT`, `VACUUM`, `ANALYZE`; new kinds of write **Écriture de fichiers**, **Extensions**, **Secrets enregistrés**, and the protections **Dossiers autorisés** and **Réglages de sécurité** (decisions 2 and 3).
14. **Secrets**: a temporary `CREATE SECRET` is free; `CREATE PERSISTENT SECRET` and `DROP PERSISTENT SECRET` need **Secrets enregistrés**, the secrets saved in the data folder by DuckDB (`secret_directory`), in clear as DuckDB writes them. The trace of the statements masks the secrets (`secret_mask.rs`, rule 7 of `CLAUDE.md`).
15. **Pragmas**: a closed list gives each its role, as `sqlite/pragmas.rs`.
16. **Values**: read in their native form, the data chunks of DuckDB through its C interface (`libduckdb-sys`), in a module of their own, its `unsafe` code isolated there: every type as DuckDB holds it, `VARIANT`, `UHUGEINT` and `TIMETZ` included, which the batches of Arrow of the crate lose or cannot read. Prisme writes each value as DuckDB writes it (`CAST (... AS VARCHAR)`), numbers in plain decimal. Whether the module deserves a crate of its own is told once it is written. `TypeFamily` gains `Boolean`, `Uuid`, `Interval`, `List`, `Struct`, `Map`, `Union`, `Variant`, each with its icon in the grid. DuckDB gives no origin of a result column.
17. **Transaction state**: read on the engine after each request (`txid_current()` twice: the same identifier inside a transaction), as `is_autocommit()` of the crate always answers true. A transaction invalidated by an error (2.0) shows as such in the interface, until its `ROLLBACK`.
18. **Outcome of a write**: the row `Count` that DuckDB returns for a write of data; no identifier of the row inserted (`RETURNING` exists), no notices.
19. **Catalog**: `duckdb_databases()`, `duckdb_schemas()`, `duckdb_tables()`, `duckdb_views()`, `duckdb_columns()`, `duckdb_constraints()`, `duckdb_indexes()`, `duckdb_sequences()`, `duckdb_functions()` (macros), `duckdb_types()`, `duckdb_triggers()` (2.0); comments by `COMMENT ON`; rows estimated by `estimated_size`. `ObjectKind` gains `Sequence`, `Macro`, `TableMacro`, `Type`. Of the system: the catalogs `system` and `temp`, the schemas `information_schema` and `pg_catalog`.
20. **Cancellation**: the `InterruptHandle` of `duckdb`; ending the session as for SQLite.
21. **Errors**: an error of the library is an answer of the engine (`FailureCause::Engine`), named by the type that starts its message (`Catalog Error`, `Binder Error`...). The interface writes "DuckDB a répondu (Catalog Error)".
22. **Copy of a database in memory into a file**: `ATTACH` of the new file, `COPY FROM DATABASE`, `DETACH`.

Settled on 2026-12-02 for the classification (step 3):

23. **Sequences and types**: `CREATE SEQUENCE`, `CREATE TYPE` need **CREATE TABLE**, their `DROP` **DROP TABLE**, `ALTER SEQUENCE` **ALTER TABLE**.
24. **Schemas**: `CREATE SCHEMA`, `ALTER SCHEMA`, `DROP SCHEMA` need a new switch **Schémas**. The databases of MySQL and MariaDB (`CREATE DATABASE`, `DROP DATABASE`), refused today, are to review against it. Amended on 2026-12-05: one switch per verb, `CREATE`, `ALTER`, `DROP`, as for the other objects, the databases of MySQL and MariaDB under them (migration `0055_write_kinds_schemas.sql`).
25. **Macros**: `CREATE MACRO` needs **CREATE FUNCTION**, `DROP MACRO` and `DROP MACRO TABLE` **DROP FUNCTION**.
26. **`CREATE OR REPLACE TABLE`** drops the table it replaces, with its data: it needs **DROP TABLE** too (**DROP TEMPORARY TABLE** for a temporary table), for every dialect, MariaDB included.
27. **`COPY FROM DATABASE`** and **`IMPORT DATABASE`** need the switches of all they create (**CREATE TABLE**, for the tables, sequences and types, **CREATE VIEW**, **CREATE FUNCTION** for the macros) and **INSERT**.
28. **`CALL`**: a new switch **CALL**, for every engine: a table function of DuckDB (`CALL duckdb_settings()`), a procedure of MySQL and MariaDB, refused today.
29. **Functions of extensions that write outside DuckDB** (`postgres_execute`, `mysql_execute`...): under the switch **Extensions**, the list and its behaviour documented (`README.md`, `docs/guides/DEVELOPER.md`).
30. **`MERGE INTO`** needs the switches of the actions of its clauses (**INSERT**, **UPDATE**, **DELETE**), for every dialect that reads it.
31. **`COMMENT ON`** needs the switch that changes its object: **ALTER TABLE** for a table or a column, **CREATE VIEW** for a view, **CREATE FUNCTION** for a macro, **ALTER TABLE** for a sequence or an index, **ALTER** of the schemas for a schema.
32. **Sequences advanced**: `nextval` and `setval` need no switch, though they change a sequence and DuckDB refuses them in a read-only transaction. They stay listed in `duckdb/functions.rs` with the role `Free`: putting them under a switch later only takes a change of that role.
33. **External resources** (2.0, <https://duckdb.org/docs/2.0/resources/overview>): their functions (`register_external_resource_type`, `create_external_resource`, `destroy_external_resource`, `register_external_resource`, `deregister_external_resource`, and the lists `duckdb_external_resources()`, `duckdb_external_resource_types()`) need no switch, listed with the role `Free` as the sequences. The statements of the resources (`CREATE`, `REGISTER`, `DESTROY EXTERNAL RESOURCE`, `ATTACH TO` and `CONNECT TO ... EXTERNAL RESOURCE`) are not parsed, hence refused.

Settled on 2026-12-02 for the remote databases (step 4), towards flexibility, harmony and simplicity:

34. **Name of a remote main database**: for DuckDB, the name it gives the file of its copy (decision 10), the copy keeping in the cache the name of the file of its URL, for both engines (`https://.../shop.duckdb` gives `shop`); a URL whose path ends without a file name takes its last segment that is not empty, else the name of its host. SQLite keeps `main`. The form shows the name, not editable, for a local or remote main database alike. Dropped: the user naming it (an instance in memory, `ATTACH ... AS`, `USE`), which leaves an empty catalog `memory` beside it, makes the form differ between a local and a remote main database, and would leave SQLite an empty `main` that takes the tables created without a schema.
35. **Import of a remote database**: a remote database (the main one or an attached one, SQLite or DuckDB) can be imported: Prisme downloads it, within the limits of the preferences, into a local file chosen by the user, which must not exist yet, and its location becomes that file: a local database as any other, written unless the session is read-only. The download is that of the copies of the cache (`location/http.rs`).

Settled on 2026-12-02 from the reading of DuckDB UI (<https://github.com/duckdb/duckdb-ui>, `src/utils/statement_execution.cpp`), the interface of DuckDB written as an extension of it:

36. **A statement that writes is never given up**: in 2.0, a write whose result is dropped before it ran to its end is aborted, and inside a transaction it aborts the transaction, every next statement failing until a `ROLLBACK` (measured, `docs/reference/SQL-COMPARISON.md`, section 7, "Through `duckdb-neo`"); a read dropped aborts nothing. A write whose reader goes away (limit of rows, editor closed) is drained to its end (`drain`), never dropped; its rows (`RETURNING`) are read as a stream as those of a read, the statement having run to its end before its first rows come. DuckDB UI runs a write to its end before reading it (<https://github.com/duckdb/duckdb-ui>, `CanStream`).
37. **Typed errors**: the type of an error comes from its code in the C interface (`DuckDBError` of `duckdb-neo`, decision 38), not from the start of its message.

Settled on 2026-12-02 for the library behind the connector (step 4):

38. **Crate `duckdb-neo`, in place of `duckdb`**: `duckdb-neo` (=0.20001.0, without its default features, with `bundled-json`, `bundled-parquet` and `bundled-icu`; <https://github.com/duckdb/duckdb-rs/tree/main/crates/duckdb-neo>) is the crate of the connector; `duckdb` leaves it (`docs/reference/DROPPED-DEPENDENCIES.md`) and stays in `bench/duckdb`, whose measures were made through it.
    - **Why `duckdb` leaves**, though it is the official crate, mature and widely used:
        - its public interface hides the handles of the C interface (the connection and the prepared statement are private fields), so the data chunks of decision 16 cannot be read through it: the connector would have to open its databases through the C interface itself, beside the crate;
        - its results come as rows (`Row`, whose conversion of several types panics, step 0) or as batches of Arrow, which lose or cannot read `VARIANT`, `UHUGEINT` and `TIMETZ` (`docs/reference/SQL-COMPARISON.md`, section 7);
        - it runs a statement by one blocking call (`duckdb_execute_prepared_streaming`), never step by step, so a statement cannot be run to its end before its rows are read under the control of the connector (decision 36), and its type of result is not told;
        - its errors carry their type only in the start of their message;
        - it brings Arrow 60 (12 crates `arrow*`) into the build, unused.
        - the work on these points stalls in the crate: reading `VARIANT` through Arrow and rows waits in a pull request open since 2026-10-14 and marked stale (<https://github.com/duckdb/duckdb-rs/pull/899>, 2026-12-02), and typing its errors by `duckdb_result_error_type` was closed as stale (<https://github.com/duckdb/duckdb-rs/pull/752>); `duckdb-neo` reads `VARIANT` from its data chunks (`types/variant.rs`) and types its errors by their code.
    - **Why `duckdb-neo`**:
        - same repository and maintainers as `duckdb` (`duckdb/duckdb-rs`, beside `libduckdb-sys`), the same library built the same way (`libduckdb-sys` =1.20001.0, bundled);
        - it wraps the C interface v2 of DuckDB 2.0, safely: data chunks read column by column, with a typed reader for every type, nested types included, and the text DuckDB writes for a value (`duckdb_v2_value_to_string`);
        - a statement runs step by step (`step`, as the interface of DuckDB does, <https://github.com/duckdb/duckdb-ui>), stops at any step through an `InterruptHandle` that does nothing once its connection is closed, runs to its end with `drain`, and tells its type of statement and of result (rows, rows changed, nothing);
        - its errors carry a code (`DatabaseCatalog`, `QueryBinder`, `DatabaseConstraint`, `RuntimeInterrupt`...) besides their message (decision 37);
        - instances built with their options (`access_mode`, folders...), databases attached under an alias, settings per connection, progress of a query (step 7);
        - an exit to the functions of the C interface it does not wrap yet (`raw`);
        - no Arrow in the build (a dependency of its tests only).
    - **Set aside**: `libduckdb-sys` alone, whose safe layer the connector would write and keep itself, though `duckdb-neo` is that layer, by the maintainers of the library; `duckdb` with databases opened through the C interface (`Connection::open_from_raw`), two layers on one instance, Arrow still built.
    - **Risks**: `duckdb-neo` is in beta (0.x), published since 2026-10-22 (DuckDB 2.0.0), written for the most part by one author, little used yet; its interface may change from one version to the next. Its version is pinned (`=`) and reviewed with each version of DuckDB, its behaviours measured by `bench/duckdb` (`neo`) before the connector relies on them; should it fail, `libduckdb-sys` is the fallback.

Settled on 2026-12-03, with the connector (step 4):

39. **Name of the main database given by the engine**: `FilesRules::main_name`, a fixed name (`main` for SQLite), gives way to the name the engine gives the main database of each target, the first level of its namespace (`Driver::namespace`): `main` for SQLite, the name of the file without extension or `memory` for DuckDB (decision 10). The contract suite checks it so; the server and the interface ask the engine for it at steps 5 and 6.
40. **Databases attached without limit**: `FilesRules::attached_max` is optional, `None` for DuckDB, which has no limit; the server and the form check the limit only when there is one.
41. **Text of a `TIMESTAMPTZ`**: a setting of the user chooses it, in the time zone of the session by default, as `CAST (... AS VARCHAR)` writes it, or in UTC, as the value of a data chunk is written; the time zone of the session is a setting too, that of the system by default. Saved in the database, as every setting (`docs/guides/DEVELOPER.md`, section "Saved display").
42. **Key of an instance**: one instance of the process holds a file (`docs/reference/SQL-COMPARISON.md`, section 7), so the instance of a main database held in a file is that of its file and mode, whatever the session; that of a main database in memory is that of the key of the session (`OpenOptions::session_key`), private to one editor until the server gives a key per connection (step 5), which decision 8 asks for.
43. **Allowed folders, a setting of the connection**: DuckDB changes neither `enable_external_access` once it is off ("Cannot enable external access while database is running") nor `allowed_directories` then, and both are global to the instance (measured on 2026-12-03, DuckDB 2.0.1). **Dossiers autorisés** is therefore a setting of the connection, set when its instance opens, after its databases are attached: the allowed folders, and the files of its databases, are all its statements reach. Changing it opens the instance again, for every editor of the file. It amends decision 2, which made it a switch of the session.
44. **What the server gives the connector**: the folder of the extensions, one for the application in the data folder, and the allowed folders of the connection, in the settings of its files (`FilesSettings::access`); the server fills them at step 5, and gives none until then (the folder DuckDB takes by default, every file reachable).
45. **Name of the main catalog of a file**: the name DuckDB gives it, up to the first dot of the name of its file, `_db` added to `main`, `temp` and `system` (`main.duckdb` gives `main_db`; `docs/reference/SQL-COMPARISON.md`, section 7). It amends decision 34, which took the name without its extension (`sales.2026.duckdb` gave `sales.2026`, now `sales`).
46. **Queries run when a DuckDB connection opens** (`init_sql`): checked as for every engine, `SET GLOBAL` refused and the other `SET` accepted, whatever the scope DuckDB gives the setting. Most settings of DuckDB are global (`threads`, `memory_limit`; `docs/reference/SQL-COMPARISON.md`, section 7): a `SET threads = 1` among these queries changes the instance, shared by every editor of the connection (decision 8), each time a session opens. Kept so, documented in `docs/guides/DEVELOPER.md` ("DuckDB engine").
47. **No journal mode for DuckDB**: DuckDB always writes a WAL (measured on 2026-12-03); the state of an open DuckDB database leaves `journal_mode` empty, and the "Vérification" step and the state of the database show nothing in its place, nor the size of the WAL.
48. **Conflicts of writes between editors**: DuckDB refuses the second write of a row at once ("Conflict on update!") and aborts its transaction; the interface shows its answer as it is ("DuckDB a répondu (TransactionContext Error)"), without a sentence of Prisme. The settings of scope `GLOBAL` (`threads`) stay shared by the editors of one instance, `TimeZone` per connection (measured on 2026-12-03).
49. **Files of the allowed folders in the navigator** (validated on 2026-12-04): a folder **Fichiers** under a source of DuckDB or SQLite, after its databases, one row per allowed folder of the connection, its subfolders opened on demand, every entry listed, with the size of each file after its name. The server lists the folders, and refuses a path outside the allowed folders. Only the files the engine reads: on DuckDB, Parquet, CSV and TSV, JSON and NDJSON, Excel, and the databases to attach (`.duckdb`, `.db`, `.sqlite`); on SQLite, CSV and TSV, and the databases to attach (`.db`, `.sqlite`, `.sqlite3`). With the switch **Dossiers autorisés** off, the connection has no list of folders: **Fichiers** shows a forbidden sign, its tooltip telling why.
50. **Reading a file from the navigator**, by the gestures of a table (Ctrl+click, Enter, the eye): on DuckDB, `SELECT ALL * FROM 'D:\data\ventes.parquet'`, as for a table, written after the last query of the editor and run, DuckDB choosing its reader by the extension; on SQLite, `CREATE VIRTUAL TABLE IF NOT EXISTS temp."ventes" USING csv(filename = '...', header = yes);` then `SELECT ALL * FROM temp."ventes";`, the table kept for the next readings of the session, run under the switch of `CREATE TEMPORARY TABLE`. The extension `excel` cannot be compiled into the executable (the library bundles `json`, `parquet` and `icu` only): an Excel file is marked while it is not loaded in the session, its tooltip saying so; an instance restricted to its allowed folders loads it when it opens, installed first under the switch **Extensions** (decision 52, which replaced an `INSTALL excel;` before the reading). A database offers **Attacher une base…**, the dialog of the navigator filled with its path. Several files of a folder read at once (`'D:\data\*.parquet'`) are left to a system of lake, later (`docs/ideas/QUESTIONS.md`).
51. **Columns of a file**: opened in the tree, a file shows its columns and their types, as a table: on DuckDB, read by `DESCRIBE FROM '...'` when the row opens (quick for a Parquet file; DuckDB reads a sample of a CSV file); on SQLite, the names of the header line of the CSV file, read by the server, all `TEXT`, as Prisme reads every CSV value as a text (rule 6 of `CLAUDE.md`).

52. **Extensions of a restricted instance** (validated on 2026-12-05; amends decision 50): once its external access is off, DuckDB neither installs nor loads an extension, even installed (`docs/reference/SQL-COMPARISON.md`, section 7). An instance restricted to its allowed folders therefore loads `excel` when it opens, before its restriction, installing it first if the switch **Extensions** is on (a download from the repository `core`, once). An Excel file is marked while `excel` is not loaded in the session, its reading function absent from the catalog; its reading is the `SELECT` alone, without `INSTALL`.

53. **Extensions** (validated on 2026-12-05; their place moved on 2026-12-05 to `docs/ideas/EXTENSIONS.md`, out of the object navigator): a list **Extensions (n)** shows every extension DuckDB knows (`duckdb_extensions()`, 32 on DuckDB 2.0.1), those installed first, built in or from the repository `core`, then the others greyed; each with its version and whether it is loaded, `n` the count of those installed. **Rafraîchir** reads the list again, and so does the end of an `INSTALL` or a `LOAD` run by the gesture of decision 54 (validated on 2026-12-05). An instance restricted to its allowed folders cannot run `duckdb_extensions()` (`docs/reference/SQL-COMPARISON.md`, section 7): it reads the list when it opens, before its restriction, and keeps it, exact for its life as it installs and loads nothing afterwards (decision 52).
54. **Gesture on an extension** (validated on 2026-12-05): without **Dossiers autorisés**, Ctrl+click, Enter or the button of its line writes after the last query of the editor and runs `INSTALL x` for an extension not installed (switch **Extensions**), `LOAD x` for one installed and not loaded; a loaded extension has no gesture, nor does any extension of a restricted instance, where DuckDB refuses both.

## Contracts

What the factoring of steps 1 and 2 adds to the contracts of `docs/roadmaps/SQLITE.md`:

- **Synchronous engines** (`crates/connectors/src/blocking.rs`): besides the `Worker`, the reading of a result in a stream (`Message`, `Head`, the loop that sends the rows, `BlockingRows`, which implements `Rows`), the `Interrupt` trait and its `BlockingCanceller`, and the worker guarded by the end of its session (`Guarded`).
- **Sources held in files** (new module `crates/connectors/src/files.rs`): the local form of each database (`plan`), the databases a session attached itself (`KnownDatabases`), the test of a source without its main database (`probe`), the reservation of the file of a copy, and attaching, detaching, listing and copying the databases of a connection (`attach`, `detach`, `databases`, `backup`), through the statements of a trait `FileEngine` that each engine of the family implements. Since step 4, the contract of an engine of the family is `FileEngine` and the traits of its connection, one per concern (`BlockingSession`, `FileDatabases`, `BlockingCatalog`), without default behaviour: the driver, the session and the catalog reader are written once over them (`FilesDriver`, `FilesSession`, `crates/connectors/src/files/session.rs`).
- **Neutral values**: alignment of a family of types (`TypeFamily::is_right_aligned`), bytes in hexadecimal (a `BLOB` read as bytes, `BlobValue`, since 2026-12-13: its text, `\xFF`, was shown before), bits in binary digits, a text that is not UTF-8 in hexadecimal, real numbers through `number_text`, for every engine.
- **Catalog**: a builder of the details of the tables (`TableDetailsBuilder`), shared by the readers of every engine.
- **Trace of the statements**: `sql_log::traced` for any error of a driver; the numbered parameters (`?1`, `$1`) written in the trace.
- **Identity of a source**: the namespace a target opens on given by its driver (`Driver::namespace`); the name of a database in its session neutral (a schema of SQLite, a catalog of DuckDB), with the migration of step 2.
- **Dialect**: `DialectSpec` tells what a dialect attaches and maintains, and whether its lexical options are fixed, instead of tests of the SQLite dialect.
- **Family `files`**: its rules per engine in the capabilities (databases attached at most, reserved names, case of the names, options of the files), read by the server and the interface.
- **Namespaces of several levels** in the server and the internal database (current namespace of an editor, history of the queries).

## 0. Measures

Through `bench/duckdb/` (the crate `duckdb` at the version and with the features of Prisme, as `bench/sqlite`), recorded in `docs/reference/SQL-COMPARISON.md`, new section "DuckDB embedded in Prisme", with their date.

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
- ✅ A write with `RETURNING` given up before its end: rolled back or kept (decision 36)
- ✅ `duckdb-neo` (decision 38): text of each value read from the data chunks, types of statement and of result, interruption step by step, codes of the errors, instances of one environment on one file, read-only
- ✅ `DuckDbDialect` of `sqlparser` 0.64 on a corpus of DuckDB 2.0 statements
- ✅ `@duckdb/node-api` of `bench/sql` at 2.0.1

## 1. Factoring of the connectors

Nothing visible changes: SQLite and MySQL move onto the shared modules, the contract suite stays green.

- ✅ `blocking`: reading in a stream, `BlockingRows`, `Interrupt`, `BlockingCanceller`, `Guarded`
- ✅ Module `files` and trait `FileEngine`, implemented by SQLite
- ✅ Neutral values: alignment, hexadecimal, real numbers through `number_text`
- ✅ `TableDetailsBuilder`, used by MySQL and SQLite
- ✅ `sql_log::traced` for any driver; numbered parameters in the trace
- ✅ `api`: namespace of a target given by its driver (`Driver::namespace`)
- ✅ Checks and MySQL / SQLite walk-through on screen

## 2. Factoring of the dialects, the server and the interface

Nothing visible changes.

- ✅ `DialectSpec`: attachments, maintenance, functions that write, fixed lexical options
- ✅ Rules of the family `files` per engine in the capabilities; server (`connections.rs`) and interface (navigator, window **Attacher une base**, form of the files, groups of the switches) on them
- ✅ Namespaces of several levels in the server; migration of the current namespace of the editors (the history saves none); the name of a database in its session neutral (`FileDatabase::schema`, saved and sent to the interface, renamed `alias` by migration 0048)
- ✅ Checks and MySQL / SQLite walk-through on screen

## 3. DuckDB dialect

- ✅ `Dialect::Duckdb`, `DialectSpec`, `LexicalRules` (new flags: nested comments, strings in dollars, `E` strings)
- ✅ `duckdb/statements.rs`: the statements `sqlparser` does not read, from the corpus of step 0 and the forms measured since (`SET VARIABLE`, `RESET GLOBAL`, `PIVOT`, `SUMMARIZE`, `COMMENT ON`, `CREATE TRIGGER`, `DROP MACRO`, `ALTER SEQUENCE`, `ATTACH`, `CONNECT`, `INSTALL`, `COPY FROM DATABASE`, `EXPORT` / `IMPORT DATABASE`, `CHECKPOINT`, `VACUUM`); `duckdb/tokens.rs`: the syntax inside a query (`ASOF`, `POSITIONAL`, `**`, samples, `LIMIT 10%`, `#1`, `GLOB`, list comprehensions, `AT (VERSION => ...)`)
- ✅ `duckdb/pragmas.rs` (pragmas, settings of security); `duckdb/functions.rs` (functions of the library and of the extensions that write outside DuckDB, reviewed with each version: `docs/guides/engines/DUCKDB.md`)
- ✅ Default limit: added to `FROM` first, `VALUES`, `PIVOT`, `UNPIVOT`; capped reading for `DESCRIBE`, `EXPLAIN`, `SHOW`, `SUMMARIZE`, `CALL`, `PRAGMA`, `EXECUTE`, which take no `LIMIT`
- ✅ Classification (`duckdb/classify.rs`): `Call`, `Schemas`, `FileWrite`, `Extensions`, `PersistentSecrets`, `SecuritySettings` (migrations 0050 and 0051), `Attach`, `Maintenance`, settings of the session, functions by their role, `ends_transaction`, `changes_database`, verbs; `CALL` of MySQL and MariaDB under its switch
- ✅ `keywords/duckdb.yaml`, written from `duckdb_keywords()` and `duckdb_types()` (`bench/duckdb`)

## 4. DuckDB connector

- ✅ Cargo feature `duckdb`, on by default; `Engine::Duckdb`, `Flavor::Duckdb`
- ✅ Contracts by concern, without default behaviour (`FileEngine`, `BlockingSession`, `FileDatabases`, `BlockingCatalog`, `Session`, `DriverError`); every connector arranged under the same file names (`docs/guides/DEVELOPER.md`, section "Adding an engine"); each declared capability checked by the contract suite
- ✅ Registry of the instances, one per main file and mode, shared by its sessions (decision 42)
- ✅ `FileEngine`: opening, attaching, detaching, state, list of the databases; a reserved name refused before the library sees it, for both engines
- ✅ Data chunks of the C interface to cells, in a module of their own (`duckdb/values.rs`); new `TypeFamily` variants, with provisional icons
- ✅ Text of a `TIMESTAMPTZ` in the time zone of the session, or in UTC, and the time zone of the session, by the options of the opening (`OpenOptions::zoned_text`, `time_zone`; decision 41)
- ✅ Outcome, errors typed by the C interface (decision 37), canceller, transaction state read on the engine
- ✅ A statement that writes run to its end when its reader goes away (decision 36)
- ✅ Settings at the opening: folder of the extensions, no automatic installation, neither `community` nor unsigned extensions (decision 1); allowed folders and the files of the databases, then the external access off, once the databases are attached (decision 43)
- ✅ Catalog in two levels: catalogs, schemas, tables and views, details (columns, keys, indexes, triggers), comments, rows
- ✅ `attach`, `detach`, `databases`, `backup`
- ✅ Main database of DuckDB named after the file of its URL, its last segment or its host (decision 34): the name is given as the alias of its attachment, whatever the name of its copy in the cache, which stays the digest of its URL; SQLite keeps `main`
- ✅ `Fixture` DuckDB in the contract suite: the 16 tests pass
- ✅ Test of `keywords/duckdb.yaml` against `duckdb_keywords()` and `duckdb_types()`, in the connector (`duckdb/library.rs`), where DuckDB is built once in the workspace
- ✅ Test of the lists of `duckdb/pragmas.rs` and `duckdb/functions.rs` against the library: the pragma functions are those of `duckdb_functions()`, each setting of security is a setting, each function of the library given a role exists

## 5. Server, DuckDB part

- ✅ Migration of `engines` and `flavors` (0052)
- ✅ Migration of the allowed folders of a connection (0053): `allowed_folders_only` in `connection_file_options`, on by default, and the table `connection_allowed_folders`; no kind of write, the switch **Dossiers autorisés** being a setting of the connection (decision 43); the kinds of the statements came with the classification (0050, 0051)
- ✅ `dialect_of`
- ✅ Validation of the connections by engine: the allowed folders are accepted for both engines, as SQLite reads them too (its CSV files and its `ATTACH`, `docs/roadmaps/SQLITE.md`, decisions 22 and 23)
- ✅ Name of the main database asked to the engine (`Driver::namespace`), in place of `FilesRules::main_name`, when the server checks and saves the databases of a connection (decision 39); an attached database cannot take it
- ✅ A key per connection for the instances of DuckDB, shared by its editors (decisions 8 and 42): `OpenOptions::source_key` (`connection-<id>`), given by the server to the sessions, the navigator and the exports, read by DuckDB for a main database in memory; SQLite keeps its databases in memory per session
- ✅ Folder of the extensions and allowed folders of a connection given to the connector (`FilesAccess`, decision 44), saved, read and checked by the server (absolute paths, each one once), kept by the form of the interface when a connection changes
- ✅ A change of the allowed folders opens the instance again (decision 43): a change of a connection stops its sessions, and the instance closes with its last one; an instance another connection holds on the same file keeps its folders until it closes
- ✅ Settings of the time zone and of the text of a `TIMESTAMPTZ` (decision 41): `time_zone` and `zoned_text` of the user (migration 0054), checked (a name of letters, digits, `/`, `_`, `+`, `-`; DuckDB refuses an unknown zone when a session opens), given to the sessions and the exports (`Settings::open_options`); their fields in the preferences at step 6
- ✅ Folders of the extensions (`duckdb/extensions`, shared by the users) and of the secrets (`duckdb/secrets/<user>`) in the data folder, given to the connector (`FilesAccess`), which sets them when the instance opens
- ✅ Sessions: `USE` written in SQL changes the current database of the session (`changes_database`), `ATTACH` and `DETACH` send the databases again (`WriteKind::Attach`), checked on a DuckDB session (`a_duckdb_session_follows_its_attachments_and_its_current_database`); the navigator reads its catalogs again at step 6
- ✅ Import of a remote database into a local file, for both engines (decision 35): `location::import` (download through the cache, copy into a new file, removed on a failure) and `POST /api/connections/{id}/imports`, which changes the location of the database and closes the sessions of the connection

## 6. DuckDB interface

Coded with the `frontend-design` skill, in Prisme's theme and rules, checked in both modes at a real 150 % scale.

- ✅ Kind of source `duckdb` ready; form of the files with the allowed folders; step **Vérification**, which creates a new database through the driver of its engine
- ✅ Badge as the logo of DuckDB, black on a solid yellow (`yellow-300` in light mode, `yellow-400` in dark mode), told apart from the brown one of MariaDB in both modes
- ✅ `FLAVORS`, `FALLBACK_DIALECTS`, `CTE_HINTS` (typed literals, bytes), operations on the indexes, from the measures of `docs/reference/SQL-COMPARISON.md`, section 7
- ✅ Literals of the structures, lists and maps in the CTE of a result, and in the `IN` clause of a selection: `CAST('[1, 2]' AS INTEGER[])`, with the type of their column; unions and variants stay strings (`docs/reference/SQL-COMPARISON.md`, section 7)
- ✅ Navigator: each catalog (its location, the menu of its database), then its schemas, always both; `USE` of a catalog or a schema; the path of the namespace in the content query of a table and the operations on an index
- ✅ Import of a remote database into a local file from the form of a connection (decision 35): **Importer…** beside the location of a remote database saved and unchanged, the new file asked in the window shared with the copy of a database in memory (`ConnectionNewFileDialog`), the location of the input changed once downloaded
- ✅ Preferences: time zone of the sessions and text of a `TIMESTAMPTZ` (decision 41): list "Dates et heures" of the section "Requêtes", the names of zones the browser knows offered while typing (`Intl.supportedValuesOf`), empty for that of the system
- ✅ Allowed folders in the form of a connection (decision 43), for DuckDB and SQLite
- ✅ Sequences, macros and types in the catalog of the connector, with their `ObjectKind`, their folders and their icons in the navigator (decision 19)
- ✅ Icons of the new families of types in the grid: `SquareCheck` boolean, `Fingerprint` UUID, `Timer` interval, `Brackets` list, `Package` structure, `BookKey` map, `Split` union, `Variable` variant, none shared with another meaning
- ✅ Name of the main database given by the engine in the form (decision 39), `FilesRules::main_name` removed: the session names it (contract suite), the "Vérification" step and the navigator read it there; no limit of attachments shown for DuckDB (decision 40)
- ✅ Groups of the switches (the schemas over the columns of their verbs), messages of the errors: "DuckDB a répondu (Catalog Error)", the quoted texts of every engine in monospace with their spaces (`UiMessage`)
- ✅ **Importer** on a remote database of the form and of the navigator (decision 35): **Importer dans un fichier…** in the menu of a remote database of the connection (`HardDriveDownload`), its outcome in a toast; the catalog read again

## 7. Possibilities of DuckDB

Each one proposed and validated on its own before it starts.

- ✅ Progress of a running query, every engine through one model (validated on 2026-12-04):
    - ✅ Measures: DuckDB through `duckdb-neo` (`QueryProgressTracker`), MySQL and MariaDB through a second connection of the account (`bench/sql/progress.mjs`; `docs/reference/SQL-COMPARISON.md`, sections 3.19 and 7)
    - ✅ Contract: `ExecutionProgress` (share from 0 to 1, stage named by the engine, each optional), `ProgressReader` beside `Canceller`, `Session::progress_reader`, capability `execution_progress`; SQLite tells nothing
    - ✅ DuckDB: a tracker per connection, parallel ones included; the share alone
    - ✅ Server: the progress read every `PROGRESS_INTERVAL` (500 ms, shared with the exports) while a query runs, sent when it changes (`ServerMessage::Progress`)
    - ✅ Interface: one computation of the share for every progress bar (tabs of the results, tab of the editor, exports): while receiving, the most advanced of the share of the rows and that of the engine; the stage beside the execution time
    - ✅ Exports: the share of the engine in the bar of a full export
    - ✅ MySQL and MariaDB: `STATE` of `PROCESSLIST`, and on MariaDB the share of the statement, (`STAGE` - 1 + `PROGRESS` / 100) / `MAX_STAGE`, through a second connection opened at the first reading due, its readings kept out of the history of the queries
- ✅ `EXPLAIN ANALYZE`: shown as the engine returns it, as any result; a readable plan, the same for every engine, is left to a later version (`docs/ideas/EXPLAIN.md`)
- ✅ Files of the allowed folders in the navigator, for DuckDB and SQLite (decisions 49 to 52; validated on 2026-12-04):
    - ✅ Contract: the formats of files an engine reads (`FilesRules::file_formats`, `database_extensions`, `FileFormat`), the columns of a file and the extension its engine lacks (`FileReader`, `BlockingFiles`), read by DuckDB (`DESCRIBE`) and SQLite (header of the CSV); contract test `reads_the_columns_of_a_file`
    - ✅ Server: listing of a folder of a connection, neutral, its allowed folders at the root with the extensions its engine lacks, a path outside them refused, the format of each file; the columns of a file (`crates/server/src/navigator/folder_files.rs`, routes `/api/connections/{id}/files`)
    - ✅ Interface: folder **Fichiers** (forbidden sign with the switch off), folders and files with their sizes, columns of a file, reading written by the page as that of a table (Excel marked while `excel` is not loaded, decision 52), **Attacher une base…** filled; checked on screen in light and dark
- ⬜ Export of a result as Parquet: postponed on 2026-12-05, its questions gathered in `docs/ideas/PARQUET.md`; a session writes Parquet by hand meanwhile (`COPY ... TO ... (FORMAT parquet)`)
- ⬜ Extensions (decisions 53 and 54; validated on 2026-12-05): their display left the object navigator on 2026-12-05, which shows the objects of the databases, and waits for a place common to the engines (`docs/ideas/EXTENSIONS.md`)
    - ✅ Contract: the extensions of an engine (`ExtensionReader`, `ExtensionInfo`, `Capabilities::extensions`), read by DuckDB, kept at the restriction of an instance (the version of a built-in extension is empty in the library of Prisme); contract test `lists_the_extensions`
    - ✅ Server: route `/api/connections/{id}/extensions` (`crates/server/src/navigator/extensions.rs`), 404 for an engine without extensions
    - ⬜ Interface: the list, the state and version of each one, the gesture `INSTALL` / `LOAD`, read again once it has run; client, store and statement kept (`web/src/api/extensions.ts`, `extensions` store), a first display in the navigator withdrawn (commits 2daeb29 and 878bbcf)
- ⬜ Settings (`duckdb_settings()`): moved on 2026-12-05 to `docs/ideas/SETTINGS.md`, as every engine has settings: a feature common to the connectors
- ⬜ Secrets saved, encrypted (rule 7 of `CLAUDE.md`): moved on 2026-12-05 to `docs/ideas/SECRETS.md`; DuckDB keeps managing its secrets for now, a management of the secrets common to the engines comes later
- ⬜ `SUMMARIZE` from the navigator: moved on 2026-12-05 to `docs/ideas/SUMMARY.md`, as a summary of a table is to be the same on every engine

## 8. Documentation

- ✅ `docs/guides/engines/DUCKDB.md`; `docs/guides/DEVELOPER.md`: "Adding an engine" after the factoring, tables of the internal database
- ✅ `docs/roadmaps/V1.md` (sections 2.4, 2.5, 2.10, 3.2), `README.md`, `docs/ideas/QUESTIONS.md`, `CLAUDE.md` (feature on by default)
- ✅ CI (`.github/workflows/ci.yaml`): cache, short `--target-dir` on Windows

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


None left: the last two are decisions 47 and 48.

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-02 | Roadmap created; work started the same night, with the measures of step 0; steps 1 to 3, factoring and dialect |
| 2026-12-02 | `duckdb-neo` chosen in place of `duckdb` (decision 38) |
| 2026-12-03 | Sessions, allowed folders, extensions and secrets |
| 2026-12-04 | Interface; progress of a running query added, for every engine; files of the allowed folders planned in the navigator |
| 2026-12-05 | Export as Parquet postponed, extensions withdrawn from the navigator, documentation. Finished, and merged into `master` |
| 2026-12-06 | Released in v0.17.0 |
| 2026-12-13 | Byte strings shown in hexadecimal, bits kept as `BIT` (v0.19.0) |

**Delivered**: steps 0 to 6 and 8, and of step 7 the progress of a query and the files of the allowed folders. The factoring of steps 1 and 2 also served SQLite, then PostgreSQL and ClickHouse.

**Changed on the way**:

- The first crate, `duckdb`, was left for `duckdb-neo` (decision 38).
- The extensions, shown in the navigator for a few hours, left it: it shows the objects of the databases.

**Left**: the open boxes of step 7, each one now a feature common to the engines: `docs/ideas/PARQUET.md`, `docs/ideas/EXTENSIONS.md`, `docs/ideas/SETTINGS.md`, `docs/ideas/SECRETS.md`, `docs/ideas/SUMMARY.md`.
