# Prisme v1: multi-database client as a notebook

This document sets the scope of the v1, the decisions taken and the known risks. The **[to confirm]** marks flag a proposal not explicitly approved yet.

## 1. Scope

The v1 is a web database client, shaped like a notebook:

1. Save connections to various databases.
2. Record metrics on the database, the tables, the rows and the columns.
3. A simple object navigator.
4. SQL input in various versioned dialects, to choose from: MySQL, MariaDB, PostgreSQL, SQLite, Tutorial D, DuckDB, ClickHouse.
5. Support for native transactions.
6. Query various databases in their native dialect.
7. Several queries typed in a single field: Ctrl+Enter runs the one where the cursor is, Ctrl+Shift+Enter runs them all, one after another or in parallel.
8. If several queries are run, one result tab per query.
9. All of it as a notebook.
10. Being able to enable or disable UPDATE, DELETE, CREATE, DROP, ALTER.
11. Limit the number of rows returned ("hard" limit).

The input dialect can differ from the dialect of the target database. **Queries must therefore be rewritten from one dialect to the other as early as the v1**, which brings the core of the engine (parser, AST, emitters per dialect) into the v1. It is the same core as the future federated engine's (see `docs/FEDERATED.md`).

## 2. Decisions

### 2.1 Translation between dialects

- Same input and target dialect: the query goes through as is, without rewriting. It is the common case and the safest one.
- Different dialect: parser of the input dialect, AST, then emitter of the target. Pairs are added one at a time, with tests: MySQL and MariaDB first (very close), then PostgreSQL, SQLite, DuckDB, then the Tutorial D subset.
- Principle: "nothing is untranslatable". For example, `date_trunc` can be rephrased with `date_format`. The function catalog of each dialect therefore has three levels:
  1. **Native**: the function exists, it goes through as is.
  2. **Emulated**: an equivalent expression is generated. It must keep the result **type**: `DATE_FORMAT` returns a string, so it is wrapped in `CAST(... AS DATE)` or `CAST(... AS DATETIME)`. For the week: `DATE_SUB(d, INTERVAL WEEKDAY(d) DAY)`. For the month: `DATE_FORMAT(d, '%Y-%m-01')`.
  3. **Unsupported**: explicit error, only when no correct emulation exists. Expected remaining cases: old versions (MySQL 5.7 has neither CTEs nor window functions) and needs for local evaluation, impossible as long as a query targets a single database.
- An emulation can prevent the use of an index: `WHERE CAST(DATE_FORMAT(col, ...) AS DATE) = X`. When possible, rewrite as a range (`col >= start AND col < end`).
- **Preview of the translated query** available before running, with an "emulated" marker.
- DDL (types, auto-increment, indexes): stay in the native dialect in the v1, as it diverges too much. **[to confirm]**
- Translation scope in the v1: `SELECT`, and simple `INSERT` / `UPDATE` / `DELETE`.
- The v1 translation relies on the AST of `sqlparser-rs` and its visitor (functions, `LIMIT`, identifier quotes). Prisme's own logical plan is only needed for Tutorial D and the federated engine.
- The same query must give the same result on each database: the NULL rules of `docs/FEDERATED.md` (section 7, points 1 to 6) are therefore needed from the v1.

### 2.2 MySQL and MariaDB

They are told apart: close but not identical syntaxes. Each has its catalog and its versions, with a common base. Differences to handle, to check version by version:

- `RETURNING` on `INSERT` and `DELETE` (MariaDB only), and sequences.
- `JSON`: an alias for text in MariaDB, a native type in MySQL, different functions.
- `EXCEPT ALL` and `INTERSECT ALL`: different minimum versions (MySQL 8.0.31 or later for MySQL).
- Default collations, authentication plugins, `information_schema` tables and `EXPLAIN` output (navigator and metrics).
- `mysql_async` serves both, but the conformance tests run on both separately.

### 2.3 Row limit ("hard")

Final rule: the application adds a `LIMIT` if the user did not specify one. Otherwise, the user's limit applies, whatever it is, without a ceiling.

- No limit written: add `LIMIT N + 1`, show N rows, report "truncated result" if the extra row arrives.
- **Value of N**: 1,000 by default, to choose among 1,000, 2,000, 5,000, 10,000 and 50,000. It is a user setting, which a query can also specify for itself only. The list of choices is a single constant of the code, easy to change.
- Limit written: it goes through as is, without a truncation message. The following count as limits: `LIMIT n`, `LIMIT a, b`, `FETCH FIRST`, `LIMIT ALL` (PostgreSQL), `LIMIT -1` (SQLite, meaning no limit).
- Only for queries that return rows (`SELECT`, `WITH ... SELECT`, `VALUES`, `TABLE`). Never on `SHOW`, `EXPLAIN`, `PRAGMA`, `CALL`, nor on writes.
- In SQLite, a `LIMIT` belongs to a `SELECT`: a query whose last term is a `VALUES` takes none (`VALUES (1), (2) LIMIT 1` is a syntax error), so Prisme adds nothing and stops reading after the extra row (`docs/SQL-COMPARISON.md`, section 6).
- In DuckDB, `DESCRIBE`, `EXPLAIN`, `SHOW`, `SUMMARIZE`, `CALL`, `PRAGMA` and `EXECUTE` return rows but take no `LIMIT`: Prisme adds nothing and stops reading after the extra row. `PIVOT` and `UNPIVOT`, statements of their own, take one at their end, as a query (`docs/SQL-COMPARISON.md`, section 7).
- In PostgreSQL, `SHOW`, `EXPLAIN` and `FETCH` return rows but take no `LIMIT`: Prisme adds nothing and stops reading after the extra row. `TABLE t` takes one at its end, as a `SELECT * FROM t`, and `LIMIT ALL` is a limit written (`docs/SQL-COMPARISON.md`, section 8).
- In ClickHouse, the limit goes before `SETTINGS` and differs from `LIMIT BY`. A `UNION` gets none, as its last `LIMIT` is that of its last `SELECT` alone: Prisme stops reading after the extra row. The clauses `FORMAT`, `INTO OUTFILE` and `FROM INFILE`, which belong to its client, are refused (`docs/ROADMAP-CLICKHOUSE.md`, decisions 10, 22 and 24).
- Inserted at the AST or token level, without concatenating text. In MySQL, `LIMIT` comes before `FOR UPDATE` and `INTO OUTFILE`. On a `UNION`, it applies to the whole.
- Query that cannot be analysed: do not rewrite it, read in streaming, stop at N rows and cancel on the server side.
- Tutorial D has no `LIMIT`: the `Limit` node of the plan handles it.
- This limit is a **default**, not a protection. A `LIMIT 50000000` typed by the user must stay bearable: streaming reads (never a full array in memory), paginated or virtualised display on the Vue side, cancellation possible at any time.
- Future option: an absolute ceiling configurable per role, disabled by default.

### 2.4 Write switches

- Classification by the **AST**, not by the text: the analyser knows whether a query is a read, a write or DDL, and blocks it before running.
- Text alone can be bypassed: `WITH ... DELETE` in PostgreSQL, stored procedures, `SELECT ... INTO OUTFILE`, `COPY`, `PRAGMA` in SQLite, `ATTACH` in DuckDB.
- Hence **double protection**: a read-only connection account on the database side, or a `READ ONLY` transaction when the engine offers it. Without it, the switch is only a convenience safeguard.
- Implemented for MySQL and MariaDB: the settings of the user have **Sessions en lecture seule**, on by default (`users.read_only_session`). When it is on, each connection of a query session runs `SET SESSION TRANSACTION READ ONLY` as its last initialisation statement (the standard statement: the variable it sets is `transaction_read_only` in MySQL and from MariaDB 11.1, `tx_read_only` in MariaDB before 11.1), so that the connection's own statements cannot switch it off. The server asks it of the connector (`OpenOptions::read_only`), which applies it (`crates/connectors/src/mysql/driver.rs`).
- Implemented for SQLite: a read-only session opens its connection with `SQLITE_OPEN_READ_ONLY`, which every database attached to it inherits, those of an `ATTACH` written in SQL included: the library refuses each write ("attempt to write a readonly database"), and a missing file is never created (`crates/connectors/src/sqlite/databases.rs`). A database read from a web server (`http`, `https`) is a copy attached read-only (`mode=ro`) in any session.
- Audit log of all writes.
- Reads are always allowed: `SELECT` and its variants that return rows, `SHOW`, `DESCRIBE`, `EXPLAIN` (except `EXPLAIN ANALYZE` of a write) and `USE`. A stored function called in a `SELECT` can still write: only a read-only account prevents it.
- **Writes, switch by switch**: the settings of the user allow, one by one, `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE TABLE`, `CREATE TABLE`, `ALTER TABLE`, `RENAME TABLE`, `DROP TABLE`, `CREATE TEMPORARY TABLE` and the `ALTER`, `RENAME`, `DROP` of the temporary tables, `CREATE [OR REPLACE] VIEW`, `DROP VIEW`, `CREATE FUNCTION`, `DROP FUNCTION`, `CREATE PROCEDURE`, `DROP PROCEDURE`, `CREATE EVENT`, `ALTER EVENT` and `DROP EVENT`, the `CREATE`, `ALTER`, `DROP` of the triggers, of the schemas, of the roles (with `GRANT` for the privileges), of the servers, of the replication and of the tablespaces, and `ALTER SYSTEM` (table `user_allowed_writes`), none by default. The classification (`crates/dialects/src/classify.rs`) gives each write the switches it needs: `REPLACE` needs `INSERT` and `DELETE`, `INSERT ... ON DUPLICATE KEY UPDATE` needs `INSERT` and `UPDATE`, `CREATE INDEX` / `DROP INDEX` need `ALTER TABLE`, `ALTER VIEW` needs `CREATE VIEW`, multiple-table `UPDATE` / `DELETE` and `WITH ... UPDATE` / `DELETE` need `UPDATE` / `DELETE`; a text of several queries needs the switches of all of them. The refusal names the switches missing. SQLite adds two switches, `ATTACH / DETACH` (for the session, a file named by a literal absolute path, `':memory:'` or the URI of a file in the default file system of SQLite, `file:///D:/data/v.db?vfs=win32`) and `Maintenance` (`VACUUM`, `REINDEX`, `ANALYZE`, the pragmas that write in the file); `INSERT OR REPLACE` and `REPLACE` need `INSERT` and `DELETE`, `UPDATE OR REPLACE` needs `UPDATE` and `DELETE`, `ON CONFLICT DO UPDATE` needs `INSERT` and `UPDATE`, `CREATE VIRTUAL TABLE` needs `CREATE TABLE`, `CREATE TRIGGER` and `DROP TRIGGER` the switches of the triggers, and a table of the schema `temp` is a temporary table. A closed list of its pragmas gives each its role (`crates/dialects/src/sqlite/pragmas.rs`): the settings of the connection change like a `SET SESSION`, the others only read; a pragma out of the list is refused. `VACUUM INTO` is refused.
- **Temporary tables**: their switches allow changing the temporary tables without the right to change the permanent tables; their data stays under the switches of the data (`INSERT`, `UPDATE`, `DELETE`, `TRUNCATE TABLE`). `CREATE TEMPORARY TABLE` and `DROP TEMPORARY TABLE` need them by their syntax. For the other changes, the session follows the temporary tables that its own queries create, rename and drop (`crates/server/src/query_session/temporary_tables.rs`), as MySQL and MariaDB before 11.2 list none: an `ALTER TABLE`, `CREATE INDEX`, `DROP INDEX`, `RENAME TABLE` or `DROP TABLE` needs the switch of the temporary tables when all the tables it names are among them, otherwise the switch of the tables. When in doubt, a table counts as permanent: a creation that fails adds nothing, a drop or renaming removes the table even when it fails, an `ALTER TABLE` that `sqlparser` does not parse forgets it, and names are compared as written, case included, the database written or the current one. A new session starts without temporary tables, like its connection. Migration 0019 gave each existing right on the tables to the matching switch of the temporary tables, which the switches of the tables covered until then.
- While **Sessions en lecture seule** is on, every write is refused, whatever the switches (the interface greys them out): the database would refuse them too. Only `ATTACH` / `DETACH` of SQLite stay allowed under their switch: a file attached by a read-only connection is read-only too, and a missing one is not created. Prisme reads the switches and the read-only mode at each request; the database applies the read-only mode from the opening of the session.
- **Database name required**: a `DROP TABLE`, `DROP INDEX`, `DROP VIEW`, `DROP FUNCTION`, `DROP PROCEDURE`, `DROP EVENT` or `TRUNCATE TABLE` that names its object without its database (`DROP TABLE orders`) is refused, so that the current database of the session does not decide unseen which object is dropped; `DROP TABLE shop.orders` goes through (`main.t` in SQLite). One switch per kind in the settings of the user, all on by default (`user_unqualified_names` lists those switched off); the analysis reads the syntax tree (`crates/dialects/src/qualified.rs`), as the classification of the writes does, and exempts the temporary tables. It applies after the switches of the writes. For `DROP INDEX i ON t` of MySQL and MariaDB, the table is the one to qualify.
- **`CALL`** has its switch, for every engine (`docs/ROADMAP-DUCKDB.md`, decision 28): a procedure of MySQL and MariaDB, whose body may do anything, or a table function of DuckDB.
- **Schemas**: `CREATE`, `ALTER`, `DROP` of a schema, each under its switch, as for the other objects; with MySQL and MariaDB, whose databases are the schemas, `CREATE`, `ALTER`, `DROP DATABASE` too (`ALTER DATABASE` parsed by Prisme, `crates/dialects/src/mysql/statements.rs`). The settings name no engine in their labels; the tooltip of a switch names those it concerns.
- DuckDB adds the switches **Écriture de fichiers**, **Extensions**, **Secrets enregistrés** and **Réglages de sécurité**, and puts `USE`, `CONNECT`, `CHECKPOINT`, `VACUUM` under those of SQLite (`ATTACH / DETACH`, `Maintenance`); a function in a statement adds the switch of its role (`checkpoint()`, `postgres_execute()`). The rules are in `crates/dialects/src/duckdb/classify.rs`, the lists of the pragmas, of the settings of security and of the functions in `duckdb/pragmas.rs` and `duckdb/functions.rs`, the details in the decisions of `docs/ROADMAP-DUCKDB.md` and in the README.
- PostgreSQL follows the same switches, with its own forms: `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX`, `REPACK` and `CHECKPOINT` under **Maintenance**, `DO` under **CALL**, extensions, procedural languages, access methods and `LOAD` under **Extensions**, `COPY ... FROM 'file'` under **INSERT** and `COPY ... TO 'file'` under **Écriture de fichiers** (a `COPY` through `STDIN`, `STDOUT` or a program is refused), `CREATE` / `ALTER` / `DROP DATABASE` under the switches of the schemas; foreign tables, sequences, types, domains, collations, conversions and the objects of the text search under those of the tables; indexes, extended statistics and policies under `ALTER TABLE`; aggregates, operators, casts and transforms under those of the functions; `SELECT ... INTO t` and `CREATE TABLE ... AS` under `CREATE TABLE`, with the writes of their query; `COMMENT ON` and `SECURITY LABEL` under the switch that changes their object. `LISTEN`, `NOTIFY`, `LOCK`, `DISCARD`, `PREPARE` (which needs the switches of the statement it prepares), `DECLARE` are free. Triggers, event triggers and rules under the switches of the triggers; roles, users and groups under those of the roles, `GRANT`, `REVOKE`, `ALTER DEFAULT PRIVILEGES`, `REASSIGN OWNED` under **GRANT**, `DROP OWNED` under **GRANT** and the `DROP` of every object; foreign data wrappers, servers and user mappings under the switches of the servers; publications and subscriptions under those of the replication; tablespaces under theirs; `ALTER SYSTEM` under its own. `SET ROLE` and `SET SESSION AUTHORIZATION` are settings of the session. Prepared transactions (`PREPARE TRANSACTION`, `COMMIT PREPARED`) are refused as the XA transactions of MySQL. A read-only session refuses what sets `default_transaction_read_only` back: its `SET` and `RESET`, `RESET ALL`, `DISCARD ALL`, `set_config` on it. The rules are in `crates/dialects/src/postgresql/classify.rs`, the details in the decisions 22 and 23 of `docs/ROADMAP-POSTGRESQL.md`.
- ClickHouse follows them too: `ALTER TABLE ... UPDATE` and `ALTER TABLE ... DELETE` under **UPDATE** and **DELETE**, `OPTIMIZE` and the `SYSTEM` commands that destroy nothing under **Maintenance**, `INSERT INTO FUNCTION` and `BACKUP` under **Écriture de fichiers**, the objects without a switch of their own under the nearest one (`docs/ROADMAP-CLICKHOUSE.md`, decisions 11 and 25). A read-only session runs `SET readonly = 2`, and refuses the `SET` of `readonly` and `allow_ddl`.
- `LOAD DATA INFILE` and `LOAD XML INFILE` (a file of the server) need `INSERT`, and `DELETE` with `REPLACE`; `LOAD DATA LOCAL` is refused, as the driver sends no file of the client and closes the session when the server asks for one (`docs/SQL-COMPARISON.md`, section 3.22). `SELECT ... INTO OUTFILE` and `INTO DUMPFILE` need the writing of files; `SELECT ... INTO @v` is a setting of the session; neither gets the default limit, which would cut the file or change the row read. The global settings (`SET GLOBAL`, `SET @@global.x`, `SET PERSIST`, `RESET PERSIST`, `SET GLOBAL TRANSACTION`; `SET GLOBAL` and `RESET GLOBAL` of DuckDB; `ALTER SYSTEM` of PostgreSQL) need the switch of the settings of the server, which a read-only session refuses as every write.
- MySQL and MariaDB: every command of their help is parsed and classified (`docs/SQL-COMPARISON.md`, section 3.23). The maintenance of tables (`ANALYZE`, `OPTIMIZE`, `REPAIR`, `CHECK TABLE`, `FLUSH`), the plugins, the replication and the tablespaces go under the switches of the other engines; two switches of the group **Serveur** cover the rest: **KILL** (the sessions of the server) and **SHUTDOWN** (`SHUTDOWN`, `RESTART`, `ALTER INSTANCE`, `CLONE INSTANCE`, the locks of a backup). A statement that runs another (`PREPARE s FROM 'text'`, `EXECUTE IMMEDIATE`, MariaDB's `ANALYZE statement` and `SET STATEMENT ... FOR`) and a compound statement of MariaDB need what their statements need; `BINLOG` and a statement whose text is computed are refused.
- Always refused, as no switch covers them: the queries that cannot be analysed, whose effect Prisme cannot verify.
- A setting of the session (`SET @v = 1`, `SET SESSION sql_mode = ...`, `SET NAMES`) is always allowed, even read-only: it writes nothing in the database. In SQLite, the settings of the session are the pragmas of the connection, with their value (`PRAGMA foreign_keys = ON`, `busy_timeout`, `cache_size`, `case_sensitive_like`, `defer_foreign_keys`, `recursive_triggers`, `temp_store`); the SQL run at connection accepts them alone, and its field lists them.
- The control of transactions is always allowed, even read-only, without a switch: `START TRANSACTION`, `BEGIN`, `COMMIT`, `ROLLBACK`, `SAVEPOINT`, `ROLLBACK TO SAVEPOINT`, `RELEASE SAVEPOINT`, `SET [SESSION] TRANSACTION`, `SET autocommit`. A read-only session refuses only the forms that would lift its mode, which the servers apply (measured on MySQL 8.4.11 and MariaDB 11.4.2): `START TRANSACTION READ WRITE`, `SET [SESSION] TRANSACTION READ WRITE`, and the variables `transaction_read_only` and `tx_read_only`. A plain `START TRANSACTION` and `SET autocommit = 0` keep the read-only mode. SQLite writes its transactions `BEGIN [DEFERRED | IMMEDIATE | EXCLUSIVE] [TRANSACTION]`, `COMMIT` or `END`, `ROLLBACK`, `SAVEPOINT`, `RELEASE [SAVEPOINT]`, `ROLLBACK TO [SAVEPOINT]`, all allowed; it has no `START TRANSACTION`, which the library refuses as a syntax error. The writes inside a transaction stay under their switches. XA transactions (`XA START`, `XA PREPARE`, `XA COMMIT`...) are refused with their own message: a prepared one outlives the closing of its session and keeps its locks until an explicit `XA COMMIT` or `XA ROLLBACK` (measured on MySQL 8.4.11 and MariaDB 11.4.2), which a notebook would leave behind too easily.
- `sqlparser` does not parse the stored routines, the events, the operations of `ALTER TABLE` on an existing index (`ALTER INDEX ... VISIBLE` / `IGNORED`, `RENAME KEY`, `DROP KEY name`), nor `START TRANSACTION WITH CONSISTENT SNAPSHOT` and the `RELEASE` of `COMMIT` / `ROLLBACK`, and it parses `SET GLOBAL TRANSACTION` without its scope: Prisme parses them itself (`crates/dialects/src/mysql/statements.rs`), header to the end, body kept as is. A `BEGIN ... END` body needs a `DELIMITER` command before it, so that the splitter does not cut it at its first `;`; the error says so.

### 2.5 Transactions, sessions, cancellation

- An HTTP request is stateless, whereas a transaction lives on a connection. Each notebook session therefore keeps its connections in a **long-lived task**, with an idle timeout and an automatic rollback if the user disappears.
- Implementation: an editor's session outlives its WebSocket. After a disconnection (page reloaded, browser closed), it stays open for the delay set on the connection (5 minutes by default, from 0 to 24 hours, **Session gardée** (Session kept) field), running queries included; the page that comes back reattaches to it and receives the last batch where it stands. After that delay, the queries are interrupted and the connection closed, which rolls back an open transaction on the server side. Closing the editor, editing or deleting its connection, or **Déconnecter** (Disconnect) in the object navigator (`DELETE /api/editors/{id}/session`, disabled while queries run), closes the session at once (`crates/server/src/sessions.rs`, `session_relay.rs`). The current namespace of the session (a database, a schema, or a catalog then a schema in DuckDB) is saved on its editor as it changes (`editors.namespace`, a path, migration `0049_editors_namespace.sql`; `recorder.rs`): a session that opens without a namespace chosen (`?namespace=`, a JSON array of names) opens on it, else on the connection's; another connection empties it, and a database that no longer opens (unknown, access denied) is forgotten.
- **Open transaction**: at the end of each request, the session reads whether a transaction is open on its connection, from the status the server returns with each successful answer (`SERVER_STATUS_IN_TRANS`); after an error, which carries no status and may have ended the transaction (deadlock, statement that commits implicitly), from the answer to a ping (`COM_PING`, a command of the protocol, without SQL). After a `COMMIT` or a `ROLLBACK`, the ping is sent in any case: the server may have closed the connection (`RELEASE`, `completion_type = 2`). A connection lost ends the session, with a message that says so; the cell shows it closed, with **Reconnecter**, which opens a new session in place (new WebSocket, tabs kept). A query run or a tab refreshed on a closed session opens one the same way, and waits for it to be ready (`querySession.ts`, `reopen`). It tells the client of each change (`transaction` message, its state none, open or failed, `TransactionState`), and `ready` gives the state to a page that reattaches. The cell shows a **Transaction ouverte** badge meanwhile, a red **Transaction en échec** one when a statement failed in a transaction that the engine then refuses until its `ROLLBACK` (PostgreSQL, DuckDB; `docs/ROADMAP-POSTGRESQL.md`, decision 51) (`crates/connectors/src/mysql.rs`, `in_transaction`). **Déconnecter**, closing the editor and giving it another source (a source, table or database of another source chosen in the navigator, a connection just created) ask for a confirmation while it is open, as closing the session rolls it back; the windows that change or delete the connection, which close its sessions, warn of the transactions open on them and name the rollback on their button; the expiry of the keep-alive delay rolls it back without asking.
- SQLite: a session is one connection, held by a thread of its own as the library blocks (`crates/connectors/src/blocking.rs`). Whether a transaction is open is read after each request by `is_autocommit()`, without a statement: a failed statement leaves the transaction open, `INSERT OR ROLLBACK` that fails rolls it back. The other connections of the session (parallel queries, navigator, exports) open the same databases under the key of the session: its databases in memory (`memdb`) and its attachments are shared, except a database private to its connection (`ATTACH ':memory:'`), whose session then runs its batches in sequence (`docs/DEVELOPER.md`, sections "SQLite engine" and "SQLite databases in memory"). A session stays on `main`: SQLite has no statement that changes the current schema.
- DuckDB: the connections of a session are connections of one instance of DuckDB, shared by every editor of the connection (one instance per file or source, and mode; `docs/ROADMAP-DUCKDB.md`, decision 8): its attachments, databases in memory, extensions, secrets and global settings are common to those editors, the temporary tables, the current namespace and `TimeZone` are each connection's. Whether a transaction is open is read after each request by `txid_current()` twice, the same identifier inside a transaction, as the library always answers autocommit (decision 17). An error inside a transaction aborts it (DuckDB 2.0): every next statement fails until its `ROLLBACK`. A statement that writes is never given up: one whose reader goes away runs to its end, as DuckDB 2.0 aborts a write dropped before its end, and its transaction (decision 36). The current namespace changes by `USE catalog.schema` (`docs/DEVELOPER.md`, section "DuckDB engine").
- PostgreSQL: a session is one connection, bound to its database; its schema changes in place (`SET search_path`), another database opens the session again, refused while a transaction is open (`docs/ROADMAP-POSTGRESQL.md`, decision 8). Whether a transaction is open, or failed, is read from each `ReadyForQuery` of the protocol (`I`, `T`, `E`), without a statement. An error inside a transaction makes it fail: every next statement is refused until its `ROLLBACK`. The DDL is transactional. The types and relations that a result names, and the progress, are read through connections beside the session's (`docs/DEVELOPER.md`, section "PostgreSQL engine").
- ClickHouse: a session is a `session_id` asked by each HTTP request, which keeps the current database, the settings and the temporary tables; requests keep it alive while it is idle, and a session lost is told, never created again silently. No transactions: they are experimental, off by default on the server (`docs/DEVELOPER.md`, section "ClickHouse engine").
- A transaction cannot span queries run in parallel, which use distinct connections. The control of a transaction needs the session's connection: a text that holds one runs in sequence. While a transaction is open, **Exécuter tout** runs every batch in sequence on the session's connection, reads included, so that they see the transaction.
- Cancellation: `KILL QUERY` through a second connection in MySQL and MariaDB, a cancel request of the protocol in PostgreSQL (a connection of its own, with the key of the session), `KILL QUERY` by a request beside the session in ClickHouse, interruption of the running query for SQLite (`sqlite3_interrupt`, through the `InterruptHandle` of `rusqlite`, callable from any thread) and DuckDB (the `InterruptHandle` of `duckdb-neo`, callable from any thread, which stops a statement run step by step: measured, `docs/SQL-COMPARISON.md`, section 7). In SQLite, the statement stops at once and the connection stays usable; interrupted inside a transaction, it rolls the whole transaction back (measured, `docs/SQL-COMPARISON.md`, section 6).
- **Stop**: while queries run, the button that started them, **Exécuter** (Run), **Exécuter précisément** (Run exactly) or **Exécuter tout** (Run all), becomes a stop button, and the others stay disabled until the end; a click stops all the running queries and loads of the cell. In MySQL and MariaDB, each running query receives `KILL QUERY` on its connection, in PostgreSQL a cancel request, in ClickHouse `KILL QUERY` by its identifier, in SQLite and DuckDB the interruption of its connection; the reading of its rows stops, and the queries waiting for their turn (parallel execution) do not start. Each one ends with the error "query interrupted by the user".

### 2.6 Query splitter (Ctrl+Enter)

Knowing which query is under the cursor requires a splitter **per dialect**: strings, comments, MySQL's `DELIMITER`, PostgreSQL's dollar quoting. It is simpler than a full parser, but it has to be written (`splitter` crate).

Behaviour:

- **Ctrl+Enter** runs the query under the cursor. If the cursor is between two queries (after the `;` of one, before the start of the next), it is the previous one.
- **Ctrl+Shift+Enter**, or the **Exécuter tout** button, runs all the queries, and each query opens its own result tab: **in parallel** when they only read, **one after another** on the session's connection, in the order of the text, as soon as one writes, sets the session (`SET`), controls a transaction or cannot be parsed, and while a transaction is open on the session. In sequence, a failure stops the batch: the next queries end with the error "query not run". With text selected, only the queries the selection touches run, from their first significant character to their separator: the comments before a query do not count.
- The **Exécuter précisément** (Run exactly) button runs only the selected text, as "Exécuter tout" runs its queries: of each query the selection touches, the part inside it, without the blanks around it nor the separator (`SELECT ALL id, name FROM user WHERE id > 1`, selected up to `user`, runs `SELECT ALL id, name FROM user`). Two separate passages of a query run as two queries. The cutting works on the queries already split, so a `DELIMITER` keeps its effect. Without a selection, the button is disabled; it has no shortcut.
- Implementation: the session splits the text on the server side (`splitter` crate, positions in UTF-16 units like the editor). In parallel, each query has its own connection, opened on the session's current database, eight at most at a time; a `USE` of the batch therefore touches neither the other queries nor the session. In sequence, the queries share the session's connection: a temporary table, a variable or a `USE` is seen by the next ones. PostgreSQL's dollar quoting will come with PostgreSQL.

### 2.7 Metrics

A `COUNT(*)` over tens or hundreds of millions of rows is slow: use the estimates of `information_schema` or of the engine's catalog, with an explicit refresh. The exact list of v1 metrics is still to be set (see `docs/QUESTIONS.md`, section 5).

### 2.8 Security and users

- Two deployment modes:
  - **Workstation**: a single user, without authentication. The server only listens on `127.0.0.1`, so that no other machine of the network can reach the saved connections.
  - **Server**: several users, mandatory authentication, users' passwords hashed (`argon2`).
- **The v1 targets the workstation.** Moving to the server mode must stay easy, hence three rules from stage 1:
  1. A users table exists from the start. The first user is created on first launch, with the email address asked in the terminal (`me@local` by default, ticket #6), along with the listening port; both are saved in the internal database.
  2. Everything that belongs to a user (connections, notebooks) carries their id from the start, even with a single user.
  3. Routes always receive "the current user" from a single entry point: the `axum` extractor `CurrentUser` (`crates/server/src/auth.rs`), which plays the role of a middleware. In workstation mode, it returns the single user. In server mode, it will check the session. Switching from one mode to the other amounts to changing this extractor and adding a login screen.
- **Requests** (workstation mode): the server accepts a request only if its `Host` names this machine (`127.0.0.1`, `[::1]`, `localhost` and any name under `.localhost`, such as `prisme.localhost`) and, when the browser sends an `Origin`, that origin is the same host. This closes DNS rebinding, where a page of another site would reach the server through `127.0.0.1` (`crates/server/src/request_guard.rs`).
- **Roles** (read-only, administration with deletion and updates on the servers): after the v1. The allowed CSV folders are set per role (see `docs/FEDERATED.md`, section 8).
- **Encryption** (`aes-gcm`), in both modes: only the secrets of the connections are encrypted (password, and later TLS or SSH keys). Host, port, user and database stay in clear, so that the navigator lists the connections without decrypting anything.
- **Master key** of the encryption: 32 random bytes (AES-256), generated on first launch and stored base64-encoded in a `prisme.key` file of the data folder (`%APPDATA%\Prisme` on Windows), readable by the user's account only. Whoever copies the whole folder takes the database and the key. Losing the key requires typing the connection passwords again, without touching the rest. Another source (environment variable, system keychain) can be added for the server mode without migration, the encrypted format staying the same.

### 2.9 Beautifier (**Enjoliver**, Beautify)

Button that rewrites the editor's text as "beautiful SQL", following rules added one at a time. The rest of the text (comments, strings, identifiers between backticks) is kept identical, and Ctrl+Z undoes it.

1. **Normalised whitespace**: "exotic" whitespace (no-break space, thin space, ideographic space...), frequent in text copied from a web page or a word processor, becomes normal spaces; Unicode line separators, line breaks; a tab, four spaces. Zero-width invisible characters (zero-width space U+200B, byte order mark U+FEFF...), which arrive the same way and make a query fail without showing anything, are removed. Strings and identifiers between backticks stay intact: a whitespace there is part of the value. Comments are normalised.

2. **`AS` before aliases**: a column or table alias written without `AS` gets it (`SELECT count(*) n FROM video v` becomes `SELECT count(*) AS n FROM video AS v`). `AS` is optional in MySQL and MariaDB: the meaning does not change. Aliases are found by `sqlparser`'s analyser (AST visitor), never by the text: `DAY` in `INTERVAL 1 DAY` is not an alias. After a part the analyser does not understand, analysis resumes at the point of failure: `sqlparser` skips the body of MySQL procedures, but the queries of that body (`SELECT`, `DELETE`, `IF ... END IF`...) are analysed. The same analysis serves the function name rule.

3. **Function names in capitals** (`COUNT(*)`, `CONCAT(...)`, `NOW()`), except the user's functions and procedures, written in the case of their definition: the interface sends the server the names read in the connection's catalog. The meaning does not change: in MySQL and MariaDB, a function or procedure name is case-insensitive. Calls are found by the analyser (`Function` nodes of the AST, `CALL`): in `INSERT INTO t (a)`, `t` is not a function. The few functions with their own syntax (`EXTRACT`, `SUBSTRING`, `TRIM`, `POSITION`, `FLOOR`, `CEIL`...) are recognised by their name followed by a parenthesis, except after a word that announces a table or an index (`INTO`, `TABLE`, `ON`...). Without a loaded catalog, a user function goes to capitals.

4. **Keywords in capitals, names as written in the catalog**: beautifying starts from the analysis of the query (`analysis` module of `crates/dialects`), the same understanding as the one before running, and which will serve name resolution in the federated engine.
   - A word that the query uses as a keyword goes to capitals, reserved or not: `CAST(x AS CHAR)`, `DATE '2026-10-14'`, `INTERVAL 1 DAY`.
   - A name (database, table, view, column) takes the exact spelling of the connection's catalog (`select OPERATION_ID from Operations` becomes `SELECT operation_id FROM operations`); an alias takes the one of its declaration. A name that looks like a keyword (`cast`, `date`, `status`) stays a name. A name unknown to the catalog, present under several spellings (`Clients` and `clients`, possible on Linux) or between backticks keeps the typed spelling: the targeted table never changes.
   - The server version matters: a keyword that this version does not know (`since` / `until` fields of the keyword files) stays as is.
   - Identifiers are collected in `sqlparser`'s serialised tree, where each one carries its position; their nature comes from a walk of the tree.
   - A query that `sqlparser` does not understand (procedure body, syntax specific to a version) is handled word by word: only the words of the `crates/dialects/keywords/*.yaml` files known to the version go to capitals, plus time units (`second`, `day`...) where they can only be a unit (after `INTERVAL <value>`, as the first argument of `EXTRACT`, `TIMESTAMPADD` and `TIMESTAMPDIFF`). A keyword that is also the name of a table or a column of the catalog (`comment`), whatever its case, stays as typed: without the analysis, nothing tells the keyword from the name.

5. **Layout** (an indentation level is as wide as the **Indentation** of the settings, 4 spaces by default, the same as the SQL editor):
   - each main clause starts a line (`SELECT`, `FROM`, joins, `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `UNION`...), except `FROM` right after `DELETE`: `DELETE FROM t` stays on one line (after a list of tables, `DELETE t1 FROM ...`, `FROM` starts a line);
   - several columns after `SELECT`: one per line, indented; a single column stays on the `SELECT` line;
   - several predicates in `WHERE`, `HAVING` or `ON`: one per line, `AND` and `OR` at the start of the line, indented under the clause (`WHERE p1` / `    AND p2` / `    AND p3`); `ON` stays on the line of its join. The `AND` of a `BETWEEN` and those of a `CASE` stay on their line;
   - when there are several predicates, they are preceded by `TRUE` (if the first link is `AND`) or by `FALSE` (if it is `OR`), so that each has its line, link first: `WHERE FALSE` / `    OR p1` / `    OR p2`, `INNER JOIN t2 ON TRUE` / `    AND p1` / `    AND p2`. The meaning never changes: in three-valued logic, `TRUE AND x` and `FALSE OR x` equal `x`, NULL included; and since `AND` binds tighter than `OR`, the prefix only attaches to the first term, even when `AND` and `OR` are mixed. A prefix already present is not doubled. A test runs each query before and after beautifying on data containing NULLs, and compares the results;
   - subquery between parentheses indented, closing parenthesis on its own line;
   - a space around binary operators, none after a unary operator (`-1`), a space after a comma;
   - `ALL` after each `SELECT` that has neither `DISTINCT`, nor `DISTINCTROW`, nor `ALL` already (`SELECT ALL` is equivalent to `SELECT`); not in `GRANT` nor `REVOKE`, where `SELECT` is a privilege;
   - an empty line between two queries.

   Only spaces and line breaks change: the text of each token is kept, and a function name stays stuck to its parenthesis (MySQL requires it for its functions).

   **Text with `DELIMITER`** (all the rules, piece by piece): the query splitter cuts the text around the `DELIMITER` commands. Each command stays on its line (`DELIMITER //`), each query gets all the rules and gets its separator back. In the body of a stored program (procedure, function, trigger, event), `;` ends a statement: the next one goes to a new line, at the same indentation. Blocks are indented by four spaces: `BEGIN ... END`, `IF ... THEN ... ELSEIF ... ELSE ... END IF`, `WHILE ... DO ... END WHILE`, `LOOP ... END LOOP`, `REPEAT ... UNTIL ... END REPEAT`, `CASE ... WHEN ... THEN ... ELSE ... END CASE`; a label (`my_loop: LOOP`) stays on the line of its block. These structure words go to capitals, even those that are not reserved (`DO`, `UNTIL`), since their role is then certain. A `CASE ... END` expression inside a statement stays on its line.

The following rules are still to be defined. They live in `crates/dialects/src/beautify.rs` and `crates/dialects/src/layout.rs`.

### 2.10 Supported versions

Each server engine has a fixed oldest supported version, the first general availability release of a major version. For a new engine, it is the oldest major version its vendor still supports when the work on its connector starts, or an older one when supporting it costs little, measured (`docs/DEVELOPER.md`, section "Adding an engine"):

| Engine | Oldest supported version | Released | End of community support |
|---|---|---|---|
| MySQL | 8.0.11 | 2018-04-19 | 2026-04-30 (8.4 LTS: 2032) |
| MariaDB | 10.6.3 | 2021-07-06 | 2026-07-06 (enterprise: 2029) |
| PostgreSQL | 12.0 (step 0 of `docs/ROADMAP-POSTGRESQL.md`; oldest still supported: 15.0) | 2019-10-03 (15: 2022-10-13) | 2024-11-21 (15: 2027-11-11) |
| ClickHouse | 25.3 (`docs/ROADMAP-CLICKHOUSE.md`, decision 17; oldest still supported: 26.3) | 2025-03-20 | 2026-03-20 |

- Prisme is tested from these versions on. An older server still works: the test of a connection and the opening of a session show a warning, without refusing anything (`Flavor::oldest_supported`, `crates/connectors/src/mysql.rs`).
- PostgreSQL's dates are those of <https://www.postgresql.org/support/versioning> (2026-12-13); 12.0 is kept below the oldest version still supported, its cost measured low (`docs/ROADMAP-POSTGRESQL.md`, decision 1).
- ClickHouse's dates are those of <https://endoflife.date/clickhouse> (2026-12-23); 25.3 is kept below the oldest version still supported, as the connector needs no branch on the version for it.
- SQLite and DuckDB have no minimum: their engine is built into Prisme (`rusqlite`, `duckdb-neo`), so their version is the one Prisme ships: SQLite 3.54.1 (`rusqlite` 0.43.0, `bundled`), read by `sqlite_version()`; DuckDB 2.0.1 (`duckdb-neo` 0.20001.0, `bundled`), read by `version()`.

### 2.11 Text of the values

A value keeps the text its engine writes, unless a function of Prisme has to read it: the sort and the filters of the grid, the computations of the Pivoteur, the exports. Prisme then rewrites it, and only it, into the neutral form these functions read, the same for every engine. The rule answers in advance, type by type, why a value is rewritten or kept:

- **Rewritten**: the numbers, in plain decimal, never in scientific notation (`1e+20` of PostgreSQL, `1.0e+20` of SQLite, the `DOUBLE`s of MySQL and MariaDB become `100000000000000000000`; `docs/ROADMAP-SQLITE.md`, decision 14), as the grid sorts two plain decimals by value and the Pivoteur sums them; PostgreSQL's `money` (`$1,234.50` becomes `1234.50`), whose currency symbol and separators come from the `lc_monetary` of the session, not from the value, an integer of the smallest unit of the currency (<https://www.postgresql.org/docs/current/datatype-money.html>); the bytes, in hexadecimal, and the bits, in binary digits, the same for every engine (`docs/DEVELOPER.md`, section "Adding an engine").
- **Kept**: everything no function of Prisme reads otherwise: the booleans (`t` and `f` of PostgreSQL, `true` and `false` of DuckDB, which the grid sorts the same way, false first), the dates, times and intervals, the JSON, the arrays and structures, the ranges, the network addresses.

An appearance common to the engines (the same booleans everywhere, for example) would be a choice of the interface, decided for itself, outside this rule.

## 3. Stack

### 3.1 Structuring choices

- **Rust**, since it is the target (the federated engine will be in Rust). Python with SQLGlot would have been faster for the v1, but a single language was preferred.
- **Native drivers** rather than `sqlx`, which handles dynamic results without a known schema poorly, and because they give direct access to cancellation.
- **Frontend "the industry way"**: Vue 3, TypeScript, Vite, `.vue`. Browsers do not run TypeScript: the TC39 "type annotations" proposal is at stage 1 (source from late 2025, no progress found since), so a build is needed. Avoiding dependencies and transpilation was considered, but types matter more: the Vite build is the only path where `vue-tsc` also checks the templates and where interface libraries are usable. Dependencies are only for development, the deployed binary stays single.
- **Interface components: Reka UI and Tailwind CSS** (MIT licenses). Reka UI provides the behaviour, without any style: keyboard, focus, positioning of menus and tooltips, accessibility of menus, dialogs, select lists, tabs, toasts and the tree. The rendering is that of small components specific to Prisme (`web/src/components/ui/`), in direct Tailwind classes, without a third-party theme to override. The theme fits in CSS variables (`web/src/assets/main.css`): colors by role, font sizes, spacing, heights and radii, each color with its light and dark value (`light-dark()`). Icons come from `@lucide/vue` (ISC license), embedded in the bundle: only the imported icons. It is the package `lucide-vue-next` under its new name, which stopped at 1.0.0 while the new icons (`database-check`...) only reach `@lucide/vue`. History: PrimeVue, planned at first, moved to a key-based commercial license since its v5 (July 2026), incompatible with a single executable distributed under MIT; Naive UI replaced it, then Nuxt UI, dropped for its theme layer (configuration per component, imposed classes to override).
- **Types shared from Rust to TypeScript**: a disagreement between server and interface becomes a compilation error.
- **Result grid**, needs: compact display, sorting by column, filtering on one column or on all, selection of columns, rows and ranges of cells, copying the values. The tables of component libraries (Naive UI, Nuxt UI) cover sorting and filtering, but neither column selection nor cell range selection: the grid is therefore a component specific to Prisme, with its own virtual scrolling (only the visible rows exist in the page, placed from the scroll position, as all the rows have the same height) **[to confirm]**. Sorting, filtering, selection and copying are pure TypeScript functions, tested separately. The volume test (millions of rows) is still to be done.
- **Search of the data explorer**: XPath 1.0 is the browser's (`document.evaluate`), without a dependency. JSONPath follows RFC 9535 with [`json-p3`](https://github.com/jg-rp/json-p3) (MIT, a single dependency of the same author, `iregexp-check`, MIT, which checks the regular expressions of the filters against RFC 9485), in its strict mode: it passes the official compliance suite, and its filters are an expression language, never JavaScript run. `jsonpath-plus`, more widespread, follows the informal syntax of S. Goessner with its own extensions, and evaluates its filters as JavaScript. Since 3.0.2, `$.a-b` is refused, as the RFC requires `$['a-b']`, and a selector that matches a very large number of nodes no longer overflows the stack (measured: 1,000,000 nodes; 2.3.1 overflowed at 200,000).
- **DuckDB build**: the crate embeds the engine, whose first build takes about 27 minutes, hence a Cargo feature `duckdb`, on by default: build, tests, release and CI include DuckDB, and `cargo build --no-default-features` builds without it (`docs/ROADMAP-DUCKDB.md`, decision 4).

### 3.2 Dependencies

Each crate used by the backend, and each package of the interface, has its entry in `docs/DEPENDENCIES.md`: its role, the stage where it entered, its features, the options it was chosen over and its constraint of version.

## 4. Development order

1. **Foundations**: workspace skeleton, internal database, encrypted connections, MySQL/MariaDB connector, running a streaming query with a default limit.
2. **Minimal interface**: object navigator, SQL cell, paginated results.
3. **Notebook**: splitter, Ctrl+Enter and Ctrl+Shift+Enter, result tabs, successive execution.
4. **Controls**: transactions, cancellation, parallel execution, write switches.
5. **Other engines and translation**: PostgreSQL and SQLite, then translation between dialects with the conformance suite.
6. **Metrics, DuckDB, Tutorial D.** Tutorial D is not a native dialect of any database: it must be translated to SQL for each source, which is the beginning of the engine. Start with a subset (`WHERE`, projection, `JOIN`) on a single source.

For each stage, a vertical slice usable end to end is preferable to complete but isolated layers.

## 5. Risks

| Risk | Lead |
|---|---|
| Transpiler: no equivalent of SQLGlot in Rust (`sqlparser-rs` parses and prints back, but does not translate) | Take inspiration from SQLGlot's design, write the catalog and the emulations, test with the conformance suite. See also DataFusion's "unparser" (dialect coverage to check). |
| No MariaDB dialect in `sqlparser-rs` | Checked (2026-10-25): none, and none planned. Prisme extends the MySQL dialect (`mysql/parser.rs`, `mysql/statements.rs`) and tells MySQL from MariaDB itself (`docs/DEVELOPER.md`, section "Workarounds"). |
| Write switches that can be bypassed | AST plus a read-only account on the database side. |
| Transactions and connection pool on the web | Long-lived sessions, automatic rollback. |
| Splitter per dialect | Tests on edge cases (strings, comments, `DELIMITER`, dollar quoting). |
| Volumes: grid and streaming | Unbuffered reads, virtualisation, stop and cancellation on the server side. |
| Slow build (DuckDB) | Cargo feature. |
| "Zero dependencies" | True at runtime (one binary, no external service), not in `Cargo.toml` nor `package.json`. |

## 6. Quality and delivery

- **Conformance suite**: the same query on MySQL, MariaDB, PostgreSQL, SQLite, DuckDB and ClickHouse, with comparison of the results. It is the safety net of the translation, and it will also serve to validate the future federated executor.
- The development servers of `compose.yaml`, in Docker, for the server databases; SQLite and DuckDB in memory.
- CI: `cargo test`, `vue-tsc`, `vitest`, ESLint, then conformance.
- Git for versioning, one folder per crate, one test suite per module.

## 7. Status

State on 2026-12-23, after v0.20.0. ✅ done, ⬜ to do.

| Stage | Status |
|---|---|
| 1. Foundations (workspace, internal database, encrypted connections, MySQL / MariaDB connector, streaming with default limit) | ✅ |
| 2. Minimal interface (navigator, SQL cell, results) | ✅ |
| 3. Notebook (splitter, Ctrl+Enter, Ctrl+Shift+Enter, result tabs) | ✅ |
| 4. Controls (transactions, cancellation, parallel execution, write switches) | ✅ |
| 5. PostgreSQL and SQLite | ✅ |
| 5. Translation between dialects and conformance suite | ⬜ Postponed to a later version, undated (2026-12-20): section 2.1 describes it, and `docs/QUESTIONS.md` lists it |
| 6. DuckDB | ✅ |
| ClickHouse, added to the stages | ✅ Done (2026-12-23): `docs/ROADMAP-CLICKHOUSE.md` |
| 6. Metrics | ⬜ Not defined: the list of metrics and their refresh are open (section 2.7, `docs/QUESTIONS.md`, section 5, point 5) |
| 6. Tutorial D | ⬜ Wanted for the v1, subset first (section 4) |
| Interface in five languages (French, English, Spanish, German, Italian) | ✅ Done (2026-12-20): `docs/ROADMAP-I18N.md`, guide for translators in `docs/TRANSLATING.md` |

Write statements (`INSERT`, `UPDATE`, `DELETE`, DDL) run in the native dialect of each connection, under the write switches. Only their translation between dialects is postponed with the rest of section 2.1.
