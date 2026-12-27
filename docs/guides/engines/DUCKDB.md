# DuckDB engine

DuckDB is the second library that Prisme embeds (DuckDB 2.0.1, through its C interface v2: the crate `duckdb-neo` =0.20001.0, features `bundled-json`, `bundled-parquet`, `bundled-icu`), the second engine of the family of the sources held in files, behind the Cargo feature `duckdb`, on by default (`cargo build --no-default-features` builds without it: the engine exists, its sessions answer `Unsupported`). Its connector is `crates/connectors/src/duckdb/` (`duckdb.rs` for what holds without the library), its dialect the `Dialect::Duckdb` of `crates/dialects`. Each behaviour of the library that a rule below relies on is measured by `bench/duckdb` and recorded in `docs/reference/SQL-COMPARISON.md`, section 7; the decisions are in `docs/roadmaps/DUCKDB.md`, decision 38 for the choice of `duckdb-neo` over the crate `duckdb`.

## Version

The version is that of the library shipped, read by `SELECT version()` when a session opens: no oldest supported version, as for SQLite. `duckdb-neo` is in beta: its version is pinned (`=`) and reviewed with each version of DuckDB, its behaviours measured again by `bench/duckdb` (`neo`) before the connector relies on them. `crates/connectors/src/duckdb/library.rs` tests the lists of the dialect against the library (keywords, pragmas, settings of security, functions): a new version that changes one of them fails there.

## Source and locations

The same as SQLite (see `docs/guides/engines/SQLITE.md`): a main database and the databases attached to it, each at a location `file`, `http`, `https` or `memory`, a remote one a read-only copy in the cache. What differs:

- **Names of the catalogs**: each database is a catalog. The main one takes the name DuckDB gives its file, up to the first dot of its name (`D:\data\shop.duckdb` gives `shop`, `sales.2026.duckdb` gives `sales`), `_db` added to `main`, `temp` and `system`, `memory` in memory; the copy of a remote file keeps the name of the file of its URL. The form shows it, not editable (`Driver::namespace`). `main`, `system`, `temp` and `memory` are refused as names of attached databases, whatever their case. No limit of databases attached (`FilesRules::attached_max` is `None`).
- **Nouveau fichier**: the driver lets DuckDB write the database in the file it reserved (`FileEngine::initialize`): an empty file is not a DuckDB database.
- **Allowed folders** (**Dossiers autorisés**, `connection_file_options.allowed_folders_only`, `connection_allowed_folders`): a setting of the connection, on by default. The statements reach the files of the databases of the connection and of its allowed folders only, which DuckDB enforces itself (see "Opening a session").

## Opening a session

`crates/connectors/src/duckdb/databases.rs` and `instances.rs`. A session does not open its own instance of DuckDB: the instance belongs to a key, shared by every connection opened under it (see "Sessions and connections").

1. The local form of each database is computed as for SQLite (`files::plan`).
2. The instance of the key is taken from the registry (`instances.rs`), or opened: its settings first, before any file (a SQLite file opened by DuckDB would install its extension from the network), then its main database attached as its default catalog. Settings: `autoinstall_known_extensions = false`, `autoload_known_extensions = true`, `allow_community_extensions = false`, `allow_unsigned_extensions = false`; `extension_directory` (`duckdb/extensions` in the data folder, shared by the users) and `secret_directory` (`duckdb/secrets/<user>`), given by the server (`FilesAccess`); `access_mode = READ_ONLY` for a read-only session, whose attachments are read-only too, but for the databases in memory, attached with `READ_WRITE`: DuckDB opens none read-only, and the classification of the statements refuses the writes there.
3. The other databases are attached to the instance, each under its alias; a database another session of the key attached already, to the same file, is the same.
4. With **Dossiers autorisés**, the instance is restricted once, by the first session that finds its external access on (`Shared::restriction`, a lock: two sessions opened together would both find it on, and DuckDB refuses the second setting): the extension `excel` loaded, installed first under the switch **Extensions** (`folder_files.rs`, decision 52); the list of the extensions kept (`duckdb_extensions()` is refused afterwards); then `allowed_directories` (the allowed folders), `allowed_paths` (the files of the databases) and `enable_external_access = false`, for the life of the instance: DuckDB changes none of them once the access is off, and neither installs nor loads an extension then. Changing the allowed folders of a connection therefore opens its instance again.
5. The SQL of the connection (**À la connexion**) runs as for every engine: `SET GLOBAL` and `RESET GLOBAL` refused, any other `SET` accepted, though most settings of DuckDB are global to the instance (decision 46, see "Writes, pragmas and functions").

## Sessions and connections

- **One instance per key and mode** (`instances.rs`, decisions 8 and 42): the key of a main database held in a file is that file, as one instance of the process holds a file; that of a main database in memory is the key of its source (`OpenOptions::source_key`), shared by the editors of the connection. The mode (read-only or not) is part of the key. Every connection of a session (the editor's, the parallel ones, the navigator's, the exports') is a connection of that instance: the databases attached, in memory included, the extensions loaded, the secrets and the global settings (`threads`, `memory_limit`) are common to the editors of a connection; the temporary tables, the current namespace and `TimeZone` are those of each connection. The registry keeps a weak reference: an instance lives while a session holds it. A session in the other mode on a file an instance holds gets a clear error. The navigator, the exports and the test of a connection, which only read, therefore open in the mode of the sessions of the connection, or in that of the setting of the user without one (`Capabilities::shared_mode`, `Sessions::for_editor`; `Sessions::for_typed` for the test of typed settings). An `ATTACH` whose options ask to write a file (`READ_WRITE`, `READ_ONLY false`) prevails over the read-only mode of the instance: a read-only session refuses it, a database in memory aside (`attaches_for_writing`).
- **A thread per connection**, as for SQLite (`crates/connectors/src/blocking.rs`).
- **Current namespace**: a catalog and a schema (`NamespaceLevel::Catalog`, `Schema`), read by `current_database()` and `current_schema()`, changed by `USE catalog.schema` (`switch_namespace`, **Utiliser ce schéma**).
- **Attaching, detaching, copying**: as for SQLite, through the navigator (`Attachments::attach`, `detach`, `backup`). A copy into a file attaches the new file, runs `COPY FROM DATABASE`, then detaches it (decision 22).

## Values and types

`crates/connectors/src/duckdb/values.rs` and `statement.rs`. A result comes as the data chunks of DuckDB, read column by column through the C interface v2: every type in its native form, `VARIANT`, `UHUGEINT` and `TIMETZ` included, which the batches of Arrow of the crate `duckdb` lose or cannot read.

- **Text of a value**: the one DuckDB writes (`duckdb_v2_value_to_string`), the same as `CAST (... AS VARCHAR)` for every type measured but `TIMESTAMPTZ`, cast to `VARCHAR` by the connection in the time zone of the session, unless the user asks for UTC (a setting of the user, `ZonedText`, decision 41); the time zone of the session is a setting of the user too (migration `0054_users_time_zone.sql`). A floating-point number in plain decimal (`number_text`); a `BLOB` in hexadecimal (`columns::hex`), from its bytes (`BlobValue`), where DuckDB writes `\xFF`; nested values (`LIST`, `STRUCT`, `MAP`, `UNION`) as DuckDB writes them.
- **Type of a column**: its logical type, named as DuckDB names it (`DECIMAL(38,9)`, `STRUCT(a INTEGER, b VARCHAR)`), in the families `Boolean`, `Uuid`, `Interval`, `List`, `Struct`, `Map`, `Union`, `Variant` besides those of MySQL, each with its icon in the grid. DuckDB gives no origin of a result column.
- **Reading**: the head of a result (its columns and first row) comes back at once, then the rows one data chunk after the other through a bounded channel. A statement whose result is a count of rows or nothing runs to its end (`drain`) before its head is sent. When the reader goes away (limit of rows, editor closed), a read is dropped; any other statement is drained to its end, never dropped: DuckDB 2.0 aborts a write given up before its end, and the transaction around it (decision 36).

## Outcome of a write

`crates/connectors/src/duckdb/outcome.rs`: the count of rows changed that DuckDB returns as the result of `INSERT`, `UPDATE`, `DELETE`, `COPY ... TO` (`ResultType::ChangedRows`). A write with `RETURNING` gives its rows instead, and no count. No identifier of the row inserted, no notices (`notices` false).

## Transactions

- Statements: `BEGIN [TRANSACTION]`, `COMMIT` / `END`, `ROLLBACK` / `ABORT`.
- State: `is_autocommit()` of the library always answers true. The state is read after each request by `txid_current()` twice: the same identifier inside an explicit transaction, two outside (decision 17).
- An error inside a transaction aborts it (DuckDB 2.0): every next statement fails until its `ROLLBACK`, and the state stays open. A conflict of writes between two editors aborts the second transaction at once ("Conflict on update!"), shown as DuckDB answers it (decision 48).

## Cancellation

The canceller calls the `InterruptHandle` of `duckdb-neo`, from any thread: the statement stops at its next step, and the connection stays usable; an interruption once the connection is closed does nothing. Ending the session marks it ended too, as for SQLite.

## Progress

`crates/connectors/src/duckdb/progress.rs`: the share of the rows DuckDB processed out of those it announced (`QueryProgressTracker`), one tracker per connection, the parallel ones included, read by the server while a query runs (`docs/reference/SQL-COMPARISON.md`, section 7). DuckDB names no stages, and does not estimate every plan: a recursive CTE stays at 0 %.

## Errors

An error of the library is an answer of the engine (`FailureCause::Engine`, `crates/connectors/src/duckdb/failure.rs`): its code from the C interface (`DuckDBError`, `DatabaseCatalog`), its name from the start of its message (`Catalog Error`). The interface writes "DuckDB a répondu (Catalog Error)". An error of the C interface itself (a handle misused) is the driver's.

## Catalog

`crates/connectors/src/duckdb/catalog.rs`, read on the thread of the connection by the functions of the library:

- two levels of namespaces, the catalogs then their schemas (`duckdb_schemas()`): the main database first, then the databases attached, in their order; the catalogs `system` and `temp`, the schemas `information_schema` and `pg_catalog`, are of the system;
- tables, views (`duckdb_tables()`, `duckdb_views()`), sequences (`duckdb_sequences()`), macros and table macros (`duckdb_functions()`), types (`duckdb_types()`): `ObjectKind::Sequence`, `Macro`, `TableMacro`, `Type`;
- the rows of a table, the estimate DuckDB keeps (`estimated_size`); the comments of `COMMENT ON`;
- columns (`duckdb_columns()`), keys (`duckdb_constraints()`), indexes (`duckdb_indexes()`) and triggers (`duckdb_triggers()`, 2.0), in the neutral forms of MySQL: the primary key is an index named `PRIMARY`, a unique constraint an index of its name, a column filled by a sequence (`DEFAULT nextval(...)`) is `auto_increment`.

The files of the allowed folders are listed in the navigator under **Fichiers**, read by `FROM '<path>'` and described by `DESCRIBE` (`crates/connectors/src/duckdb/folder_files.rs`, decisions 49 to 52).

## Dialect

- **Lexical rules** (`crates/dialects/src/lib.rs`, `docs/reference/SQL-COMPARISON.md`, section 7): block comments nest; `--` opens a comment without a space after it, `#` opens none; strings in dollars, tagged or not (`$$it's$$`, `$tag$...$tag$`); the backslash escapes in an `E''` string only; a quote is doubled; names in double quotes or backticks, `[a]` being a list.
- **Keywords**: `crates/dialects/keywords/duckdb.yaml`, the 502 keywords of `duckdb_keywords()` and the names of `duckdb_types()`, checked against the library by the test `keywords_are_those_of_the_library`.
- **Parser**: the `DuckDbDialect` of `sqlparser`, with the statements Prisme parses itself (`crates/dialects/src/duckdb/statements.rs`: variables, `RESET` with a scope, `PIVOT` and `UNPIVOT`, `SUMMARIZE`, `COMMENT ON`, `CREATE TRIGGER`, `DROP MACRO`, `ALTER SEQUENCE`, `ATTACH` with its options, `CONNECT`, `INSTALL`, `COPY FROM DATABASE`, `EXPORT` / `IMPORT DATABASE`, `CHECKPOINT`, `VACUUM`, `PRAGMA` with several arguments) and its tokens (`duckdb/tokens.rs`). A statement left unparsed is refused.
- **Default limit** (`crates/dialects/src/limit.rs`): added to `FROM t` (`FROM` first), `VALUES`, `PIVOT` and `UNPIVOT`, a `USING SAMPLE` or `TABLESAMPLE` kept; `LIMIT 10%` is a limit written; `DESCRIBE`, `SHOW`, `SUMMARIZE`, `CALL`, `PRAGMA`, `EXPLAIN`, `EXECUTE` take none (`capped`).

## Writes, pragmas and functions

The classification (`crates/dialects/src/classify.rs`) gives each statement its switches, as for MySQL (`docs/roadmaps/V1.md`, section 2.4). DuckDB brings its rules through two methods of `DialectRules` (`crates/dialects/src/rules.rs`), whose defaults are the rules shared by the dialects: `need` (`crates/dialects/src/duckdb/classify.rs`), what a statement needs when DuckDB differs from the shared rules, and `function_kinds`, the switches of the functions a statement calls. What DuckDB adds:

- switches of its own: **Écriture de fichiers**, **Extensions**, **Secrets enregistrés**, **Réglages de sécurité**; `USE`, `ATTACH`, `DETACH`, `CONNECT` under **ATTACH / DETACH**, `CHECKPOINT`, `VACUUM`, `ANALYZE` under **Maintenance**. `CALL` has its switch for every engine;
- pragmas (`crates/dialects/src/duckdb/pragmas.rs`): `PRAGMA name = value` sets the setting `name`, as `SET`; `PRAGMA name` and `PRAGMA name(arguments)` call a pragma function, whose role a closed list gives (the 38 of the library, measured by `duckdb-measures pragmas`, and three of the extensions); a pragma out of the list is refused;
- settings of security (same module): a closed list of the settings that open the files, the extensions, the secrets or the network. Their `SET`, `RESET`, `PRAGMA name = value`, and `RESET ALL`, need **Réglages de sécurité**; every other setting is free. Almost every setting of DuckDB is global to its instance, hence to the editors of a connection;
- functions (`crates/dialects/src/duckdb/functions.rs`): each function that does more than compute a value has a role, read wherever it is called, in a `FROM`, an expression or a `CALL`. `checkpoint`, `force_checkpoint`: **Maintenance**; the functions of the journal and of the profiling: **Réglages de sécurité**; the functions of extensions that write outside DuckDB or run a text on another engine (`postgres_execute`, `postgres_query`, `mysql_execute`, `mysql_query`, the maintenance of `ducklake` and the changes of a catalog of `iceberg`), and those that change the parser (`add_grammar_extension`): **Extensions**; `query('...')`: its text is classified in turn, refused when computed; `json_execute_serialized_sql` and `arrow_scan`: refused.
- functions free by decision, listed with the role `Free` (`docs/roadmaps/DUCKDB.md`, decisions 32 and 33): `nextval` and `setval`, which change a sequence; the functions of the external resources of 2.0 (`register_external_resource_type`, `create_external_resource`, `destroy_external_resource`, `register_external_resource`, `deregister_external_resource`). To put them under a switch, change their role in `duckdb/functions.rs` and map it in `Functions::called` (`duckdb/classify.rs`), then update the tests `reads` and `asks_the_switches_of_duckdb`. An external resource runs the callbacks of its type (table functions or macros, named when the type is registered) on an internal connection of DuckDB: those calls escape the classification, whatever the function they name. The statements of the resources (`CREATE EXTERNAL RESOURCE`...) are not parsed, hence refused; parsing them is the way to classify them.

Queries run when a connection opens (`init_sql`): checked as for every engine (`session_setting_refusal`): `SET GLOBAL` and `RESET GLOBAL` are refused, any other `SET` is accepted, whatever the scope DuckDB gives the setting. Most settings of DuckDB are global to the instance (`threads`, `memory_limit`), and the instance is shared by the editors of a connection: a `SET threads = 1` among these queries changes it for all of them, each time a session opens (`docs/roadmaps/DUCKDB.md`, decision 46).

The functions of the extensions are not in the executable: their list comes from the documentation of DuckDB (<https://duckdb.org/docs/2.0/core_extensions/overview>), and a function missing from it is read as a computation. With each new version of DuckDB, before its release: read again the pages of the extensions `postgres`, `mysql`, `sqlite`, `ducklake`, `iceberg`, `full_text_search`, `vss` and `httpfs` for new functions or pragmas that write, run `duckdb-measures pragmas` for those of the library, and update the lists, `docs/reference/SQL-COMPARISON.md` (section 7) and the README.

## Interface

What the interface knows of DuckDB (`web/src/api/flavors.ts`, `FLAVORS.duckdb`), besides its capabilities:

- **Editor**: operators `*+-/%<>!=&|^~@`, parameters `$` and `?`; no `_charset` cast nor unquoted bit literal.
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`): rows in `VALUES (...)` without `ROW`, typed temporal literals (`DATE '...'`), a type `JSON`, bytes in `X'...'`, lists, structures and maps written as their text cast back to their type (`castsNested`).
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX new_index_name ON "c"."s"."t" (...)`, the index unqualified, in the schema of its table; `DROP INDEX "c"."s"."i"`, never for `PRIMARY`. DuckDB neither renames nor rebuilds an index.
- **Badge**: black on yellow (`--badge-duckdb`, `--badge-duckdb-bg`, `web/src/assets/main.css`).
- **Connections manager**: the form of the sources held in files, shared with SQLite (`ConnectionFormFiles.vue`), with the name of the main catalog shown, the allowed folders and their switch; the **Vérification** step database by database.
- **Navigator**: catalogs then schemas, **Utiliser ce schéma**, the folders of the sequences, macros and types, and **Fichiers** for the files of the allowed folders.
