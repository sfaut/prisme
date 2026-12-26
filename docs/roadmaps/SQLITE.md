# SQLite: progress

> | 📌 Status | ✅ Finished |
> |---|---|
> | **Created** | 2026-11-22 |
> | **Work started** | 2026-11-22 |
> | **Finished** | 2026-11-24 |
> | **Last change** | 2026-12-06 |
> | **Released** | v0.15.0 (2026-11-24) |

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on SQLite as a source, and on the engine contracts it is the first to fill after MySQL. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. Mockups of the structure of the interface (their style is not Prisme's): design canvas "Connexions SQLite", https://claude.ai/artifact/6S8PeMpF5p7ESik8bHpbM7.

## Decisions

Functional:

1. A database is designated by a location whose protocol is explicit: `file` (a bare absolute path, with `\` or `/`, or a `file:///` URL), public `http` / `https` (no authentication), `memory` (`:memory:`). `s3`, `ftp` and others come later through the same contract. Any file the process of Prisme can reach.
2. The protocol of each database shows in the interface: settings, check, list and card of the connections, navigator.
3. Writes: the same switches as MySQL; the files open read-only while **Sessions en lecture seule** is on. A remote database (`http`, `https`) is always read-only.
4. A closed list of the pragmas of the library gives each its role (`crates/dialects/src/sqlite/pragmas.rs`): a read without a value; a read with an argument (`table_info(t)`); a setting of the connection (`busy_timeout`, `cache_size`, `case_sensitive_like`, `defer_foreign_keys`, `foreign_keys`, `recursive_triggers`, `temp_store`), changed like a `SET SESSION` in the editor and in the SQL run at connection, whose field states the list; a write in the file, under the **Maintenance** switch (`optimize`, `wal_checkpoint`, `incremental_vacuum`). Any other assignment, and any pragma out of the list, which SQLite would run silently, are refused. The `pragma_*()` functions stay possible in a `SELECT`; `pragma_optimize`, the only one that writes, needs **Maintenance**.
5. New database: the empty file is created when the connection is saved, refused if it exists; a session then only opens existing files. Only for `file`.
6. Settings in two sections: the **main database** (`main`: existing file, new file or in memory), then the **attached databases** (0 to n: schema, location and "create the file" box, or `:memory:`). Every database of the connection is attached at each opening of a session.
7. Step 3 of a creation, **Vérification**, database by database: correct (size, journal, read-only), to create, in memory, not found ("create it" / "remove"). A database not found does not prevent saving; the session opens without it and says so.
8. Detaching: in the navigator, **Détacher pour la session** (`DETACH`, back at the next session) and **Retirer de la connexion…** (opens the connections manager); in the manager, removal for good, the line struck through and restorable until saved, with the warning of the sessions closed and transactions rolled back; the file stays on the disk.
9. Attaching from the navigator: "⋮" menu of the source, window **Attacher une base** (origin, schema, location), for this session only or in the connection (attached at once, without closing the session).
10. `ATTACH` / `DETACH` written in SQL: allowed for the session under an `ATTACH / DETACH` switch, read-only sessions included (the database attached is read-only too). The file of an `ATTACH` is a literal absolute path, `':memory:'`, or the URI of a file in the default file system of SQLite (`file:///D:/data/v.db?vfs=win32`, `vfs=unix` on Linux and macOS), its only parameter: a computed name, a relative path or any other URI is refused. On a main database in memory (`memdb`), a path alone is refused too, the message giving the URI to write (`docs/guides/engines/SQLITE.md`, section "Databases in memory").
11. `VACUUM`, `REINDEX`, `ANALYZE` under a **Maintenance** switch, with the pragmas that write in the file (decision 4); `VACUUM INTO` always refused. `CREATE VIRTUAL TABLE` needs `CREATE TABLE`, a table of the schema `temp` is a temporary table, triggers are refused.
12. A database in memory has **Enregistrer dans un fichier…** (SQLite's backup API), an existing file refused.
13. The interface is coded with the `frontend-design` skill, in Prisme's theme and rules.
14. Numbers are shown in one normalized writing, whatever the engine: plain decimal, roughly `[+-]?[0-9]*\.?[0-9]+`, never in scientific notation. A floating-point number is written with the fewest digits that read back the same value (`100`, `100000000000000000000`, `0.0000001`, `3.141592653589793`). MySQL and MariaDB send their `DOUBLE`s in scientific notation beyond some sizes (`1e20`, `1.5e300`, `1.2345678901234568e17`, measured on 8.0.11, the latest MySQL, 10.6.3 and the latest MariaDB on 2026-11-22), and SQLite writes `1.0e+20`, `100.0`: the connectors normalize them.
15. Remote locations (`http`, `https`): 10 s to connect, 5 min for a whole download, 1 GB at most per download, 5 redirects at most and never from `https` to `http`; private addresses (`127.0.0.1`, local network) accepted. Prisme keeps the copy of a remote database in its data folder (`cache/locations/`), opens it read-only and downloads it again only when the server says it changed (`ETag` / `Last-Modified`); a copy no session opened for 30 days is deleted. The timeouts, the largest download and the delay of the purge are preferences of each user, saved in the internal database.
16. A database of the settings that cannot be opened (missing file, not a database, unreachable location) is left out of the session, which opens without it; only the main database fails the opening. The identity of the source tells the state of each database (`SourceInfo::databases`): open, with its size, its journal and whether it is read-only, or unavailable, with its failure (`ConnectFailure`), read when the source is tested and when a session opens.
17. An error of the library is an answer of the engine (`FailureCause::Engine`): its extended code (`2067`), the name of that code (`SQLITE_CONSTRAINT_UNIQUE`) and its message. The interface writes "SQLite a répondu (SQLITE_CONSTRAINT_UNIQUE, code 2067)".
18. A session sees the schemas of its connection without changing its current one (`switch_namespace` refused, a session opened on `main` only); the connections of one session share its databases in memory, named by the key of the session (`OpenOptions::session_key`).

Architecture:

19. Connectors through **traits and a registry**, no dispatch enum.
20. Settings of an engine in **columns and tables** of the internal database, with their `CHECK`s; reference tables `engines`, `flavors`, `schemes`.
21. Catalog of the navigator in **namespaces of variable depth** and **open kinds of objects**, labels given by the engine.
22. CSV files are read by a module `csv` of Prisme (`CREATE VIRTUAL TABLE temp.t USING csv(filename = 'D:\data\t.csv', header = yes)`), every value as text (rule 6), adapted from the module `csvtab` of `rusqlite`. With **Dossiers autorisés**, the module checks the path of the file against the allowed folders and the files of the connection each time a table opens: when it is created, and when a table kept in a database file is read, described or dropped, wherever it was written. The alternative, the module of `rusqlite` as it is with a check of the text of `CREATE VIRTUAL TABLE` by Prisme, was set aside: it leaves unchecked the tables kept in a file written by another tool or a session without the restriction, and the module of `rusqlite` stops the process on `USING CSV` in capitals (a `debug_assert` in a function that cannot unwind). A row of another width than the table is read by default as the extension `csv` of SQLite reads it (`docs/reference/SQL-COMPARISON.md`, section 6): a missing value is an empty text, the values beyond the width are ignored. `flexible = no`, a parameter of the table kept with it, makes such a row fail the read; the name comes from the option of the crate `csv` the module sets (`ReaderBuilder::flexible`). The alternative can come back if the module of `rusqlite` gains a hook on the path; a table kept in a file out of the allowed folders is then dropped from a session without the restriction, as today.
23. With **Dossiers autorisés**, an `ATTACH` reaches the same files as the module `csv`: the allowed folders and the databases of the connection, whether it is written in SQL or asked from the navigator; a database in memory is always attached. An authorizer of SQLite checks the name of the file once the databases of the connection are attached, and refuses an `ATTACH` whose name it cannot read (an expression). The switch is on by default, as for DuckDB (`docs/roadmaps/DUCKDB.md`, decision 43).

## Contracts

- **Connector** (`crates/connectors`, module `api`): `Engine` (family of a driver) and `Flavor` (product detected); `Driver` (`probe`, `open`), `Session` (`execute`, transaction state, namespace, attach / detach, notices, catalog, canceller), `CatalogReader` (`namespaces`, `objects`, `details`, through the connection of the session), `Rows` (columns, rows read one at a time, outcome: the server gathers them into batches by their arrival, and a read is never cut in the middle of a message of the protocol), `Canceller`, behind boxed futures; `OpenOptions { read_only, namespace, session_key }`, read-only applied by the connector; `Capabilities` sent to the interface; `SourceInfo` with `DialectOptions`; `ConnectorError` with `Unsupported`; `TypeFamily` only gains variants.
- **Catalog**: `Namespace` (path of names), `NamespaceInfo { namespace, system }`; events `namespaces { source, namespaces }`, `objects { namespace, objects }`, `details { namespace, tables }`; `ObjectInfo { name, kind, rows, enabled }`, `ObjectKind` open, each kind in a folder of the navigator.
- **Synchronous engines**: module `blocking`, one thread per connection, bounded channel of batches, interrupt handle (SQLite now, DuckDB later).
- **Locations** (module `location`): `Location { scheme, address }`, `LocationProvider` (capabilities, `probe`, `create`, `materialize`) in a registry; `FileProvider`, `HttpProvider` (`reqwest`, `rustls`); cache of the remote copies in the data folder, revalidated by `ETag` / `Last-Modified`; an engine declares the protocols it reads natively.
- **Dialect**: `DialectSpec` per dialect, `LexicalRules` read by the splitter and the editor.
- **Storage**: `engines`, `flavors`, `schemes`; `connections` with the common columns; `connection_servers`, `connection_files`, `connection_probes`.
- **Interface**: the registry of the flavors (`web/src/api/flavors.ts`, `Record<Flavor, FlavorSpec>`), components that test capabilities, never a flavor; one form per family of settings.
- **Contract suite** (`crates/connectors/tests/integration/contract/`): generic tests over a `Fixture` per engine.
- **Checklists**: `docs/guides/DEVELOPER.md`, sections "Adding an engine" and "Adding a protocol".

## 0. Measures

- ✅ Read-only inherited by an `ATTACH` on a connection opened read-only
- ✅ File created by an `ATTACH` of a missing path
- ✅ A `memdb` database shared by the connections of a process, and its lifetime
- ✅ Text of a `REAL` (SQLite's conversion against Rust's shortest round trip)
- ✅ `interrupt` on a running query, connection kept
- ✅ `is_autocommit` after an error inside a transaction
- ✅ `DETACH` during a transaction and during a read
- ✅ Paths with `/` and `\` on Windows
- ✅ Measures recorded in `docs/reference/SQL-COMPARISON.md`, with their date

## 1. Connector contracts, MySQL alone

- ✅ Module `api`: traits, registry, `Capabilities`, `SourceInfo`, errors
- ✅ Neutral types moved out of `mysql::`, serialization unchanged
- ✅ Catalog in namespaces and open kinds of objects
- ✅ MySQL connector behind the traits, read-only moved into it
- ✅ Contract suite, on MySQL and MariaDB
- ✅ Server on the traits only
- ✅ Interface on the capabilities, the registry of the flavors and the general catalog
- ✅ Nothing visible changed: checks and MySQL / MariaDB walk-through on screen

## 2. Storage and locations

- ✅ Reference tables `setting_families`, `engines`, `flavors`, `schemes`
- ✅ `connections` rebuilt; `connection_servers`, `connection_files`, `connection_probes`
- ✅ API of the connections tagged by family of settings (the family `files` joins it with the SQLite connector)
- ✅ Module `location`: parsing, registry, `FileProvider`, `HttpProvider`, `MemoryProvider`, cache and its purge, tests
- ✅ Preferences of the remote locations: timeouts, largest download, delay of the purge (`users`, migration 0039; **Bases distantes** section of the preferences)
- ✅ Migration tried on a copy of the development internal database

## 3. SQLite dialect

- ✅ `DialectSpec`, `LexicalRules` (splitter and editor)
- ✅ Default limit, `LIMIT -1` counted as a limit written; a query ending with `VALUES`, which takes no `LIMIT`, read up to the extra row (`capped`)
- ✅ Classification: `PRAGMA`, `ATTACH` / `DETACH`, maintenance, `VACUUM INTO`, triggers, `INSERT OR REPLACE`, `ON CONFLICT DO UPDATE`, `temp.`
- ✅ `ends_transaction`, `session_setting_refusal`
- ✅ `keywords/sqlite.yaml`, checked against `sqlite3_keyword_name`

## 4. SQLite connector

- ✅ Module `blocking`
- ✅ `Driver`, `Session`, `CatalogReader`, `Rows`, `Canceller`
- ✅ Attachments, remote copies read-only, databases in `memdb`
- ✅ Backup of a database in memory (and attaching, detaching for the session: `Attachments::attach`, `detach`, `backup`)
- ✅ Catalog
- ✅ Check database by database
- ✅ `Fixture` SQLite in the contract suite

## 5. Server, SQLite part

- ✅ Connections of the family `files` in the API (`connection_files`), checked as their table: `main` first, 10 attached databases at most, schemas unique whatever their case, `temp` reserved; remote copies in the cache of their user, within the limits of their preferences
- ✅ Files created when the connection is saved
- ✅ Sessions, their parallel queries and exports opened on `main` whatever the database asked for, when the engine does not change databases
- ✅ Sessions: a key of their own, shared by their parallel connections (databases in memory)
- ✅ Exports of a database in memory: their connection takes the key of the session of their editor
- ✅ Navigator and exports of an editor: their connection opens on the databases of the session of that editor, those in memory and those it attached
- ✅ Parallel queries of a session: their connections attach the databases of the session's connection, listed when it opens and after each `ATTACH` / `DETACH`; a database private to it (`ATTACH ':memory:'` in SQL) runs the batches in sequence on it
- ✅ API of the attachments of the navigator, for the session: `attach` and `detach` requests, without a switch
- ✅ `ATTACH` written in SQL on a main database in memory: a path alone refused (`attach_path_in_memory`), the message giving the URI of the file for the system; the URI naming the file system of the disk accepted (`docs/guides/engines/SQLITE.md`, section "Databases in memory")
- ✅ API of the attachments of the navigator, in the connection: `attach` with `save`, the database also saved in `connection_files`, without closing the session
- ✅ Saving a database in memory to a file: `backup` request of the session, without a switch, allowed in a read-only session; `databases` action of the console
- ✅ Schemas read again after `ATTACH` / `DETACH` written in SQL: `databases` message, the page reads the catalog again
- ✅ Switches `attach` and `maintenance` (classification of step 3, migration 0040)
- ✅ Remote databases read within the preferences of their user (`RemoteLimits`), cache of each user in `cache/locations/<user>`, purged by `location::purge` after `remote_cache_days`

## 6. SQLite interface

- ✅ Family of the files ready, form of the files (main database, attached databases, location field with its protocol)
- ✅ Step **Vérification** database by database: the test of a source held in files gives the state of each database even without its main one, attached then to a main database in memory in its place; the fixes "Le créer", "L’ouvrir tel quel" and "Retirer" change the input without a new test; the banner of the test warns while a database is to look at again
- ✅ Saved connection: removal struck through and restorable ("Rétablir") until saving, which closes the sessions; the file stays on the disk, a database in memory goes with its content; a database added since goes at once
- ✅ List and card: location of `main`, number of attached databases, protocol (protocol pill beside every location field, the protocol alone for a main database in memory)
- ✅ Badge SQLite, light and dark (teal, beside the blue of MySQL and the brown of MariaDB)
- ✅ Navigator: schemas, protocol, badge `memdb` (database in memory shared by the session) or `memory` (`ATTACH ':memory:'`, private to its connection), menus, window **Attacher une base**; labels of the namespace levels (`NamespaceLevel`) in the navigator and the completion (the session tells its databases as soon as it opens; icon of the source by its kind; menu of a database: "Enregistrer dans un fichier…", "Détacher pour la session", "Retirer de la connexion…"; menu of the source: "Attacher une base…", "Pour cette session" or "Dans la connexion")
- ✅ Editor dialect, CTE and `IN` clause in SQLite (literals of the dates, times and bytes): the editor reads the tokens of its flavor (parameters `:name` and `$name`, square brackets); dates and times written as strings, bytes in hexadecimal; names in double quotes and backslashes left as they are, which the SQLite session tells (`DialectOptions`); a CTE for another dialect follows the default reading of that dialect
- ✅ Operations on the indexes in the navigator, in SQLite (`CREATE INDEX`, `DROP INDEX`): unique index and index added by `CREATE [UNIQUE] INDEX`, the schema on the index; `REINDEX`; `DROP INDEX`, except for the primary key and the indexes of a constraint (`sqlite_autoindex_…`); `CREATE INDEX temp.i` and `DROP INDEX temp.i` classified as acting on a temporary table
- ✅ Messages of the states of the databases (`DatabaseState`) in the interface: a session opened without databases that could not be opened says so in a banner of the editor, each with why; the test of a saved connection ("Tester", in the navigator and the manager) turns into a warning with them; the step "Vérification" keeps its state database by database
- ✅ Switches of the engine in the settings: every switch stays shown, the settings being the user's for every connection; its tooltip names the engines it concerns ("Pour MySQL et MariaDB"), from the capabilities of each engine (`GET /api/engines`)
- ✅ SQL run at connection: the pragmas of the connection it accepts, stated beside the field (decision 4), from the capabilities of the engine (`session_settings`, read from `SESSION_PRAGMAS`)

## 7. Documentation

- ✅ `docs/guides/DEVELOPER.md`: "Adding an engine", "Adding a protocol", schema, API, tests; `docs/guides/engines/SQLITE.md`: the specifics of the engine
- ✅ `docs/roadmaps/V1.md`: SQLite, sections 2.3, 2.4, 2.5 and 2.10; section 3.2 already lists every crate of SQLite (`rusqlite` and its features, `reqwest`, `url`, `sha2`, `httpdate`, `futures-util`)
- ✅ `README.md` (section "SQLite databases", writes, transactions, data folder), `docs/ideas/QUESTIONS.md` (timeline, ideas kept and dropped)

## Open points, settled at their step

- Switch needed by **Enregistrer dans un fichier…**, and its fate in a read-only session: settled at step 5, no switch, read-only sessions included, as the copy writes a new file and no database of the session (`crates/server/src/query_session/session.rs`, `backup`).

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-11-22 | Roadmap created; work started the same evening, with the measures of step 0; contracts of the connectors, storage, locations |
| 2026-11-23 | Dialect, connector, server, start of the interface |
| 2026-11-24 | End of the interface, documentation. Finished, merged into `master` and released in v0.15.0 |
| 2026-12-03 | CSV files read as tables, files limited to the allowed folders (v0.17.0) |
| 2026-12-06 | Attachments of a session behind a trait of their own, with the uniform contracts of the engines (v0.17.0) |

**Delivered**: the eight steps, every box ticked: SQLite is the first engine of Prisme after MySQL and MariaDB.

**What it brought to the next ones**: the contracts written here (driver, session, catalog, capabilities, locations) are those that DuckDB, PostgreSQL and ClickHouse filled after it.

**Left**: the protocols `s3` and `ftp`, which decision 1 leaves for later behind the same contract.
