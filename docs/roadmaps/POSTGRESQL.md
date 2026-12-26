# PostgreSQL: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-13 | 2026-12-13 | 2026-12-17 | — | v0.20.0 (2026-12-18) |
>
> **Left**: extensions, plans of a query, settings behind a pooler, moved to `docs/ideas/`.

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on PostgreSQL as a source, the fourth engine after MySQL / MariaDB, SQLite and DuckDB, and the second one reached over the network. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. Each step is worked on a local branch of its own (`postgresql-measures` for step 0), merged into `master` once the maintainer validates it: a session that resumes the work switches to the branch of the step under way, if there is one (`git branch --list 'postgresql-*'`), reads this file and starts again from its first box ⬜. The state of the work lives in the repository only (boxes, dated decisions, measures in `docs/reference/SQL-COMPARISON.md`, one commit per reason), never in a conversation.

PostgreSQL brings notions Prisme has not met yet: a connection bound to one database, without `USE`; a `search_path` of several schemas; TLS, which hosted servers often require; errors with a SQLSTATE code and the position of the error in the query; a rich set of types (arrays, ranges, network addresses, composites, domains); materialized views, partitions and many other kinds of objects; transactional DDL; a transaction that fails stays aborted until its `ROLLBACK`. The common contracts (`crates/connectors/src/api.rs`, `crates/connectors/src/server.rs`) change with it, and the MySQL connector where they do.

PostgreSQL supports a major version for five years after its first release, then publishes a final minor release and ends its support (<https://www.postgresql.org/support/versioning>). PostgreSQL 14, released on 2021-09-30, reached its end on 2026-11-12 (`docs/roadmaps/V1.md`, section 2.10): on 2026-12-13, the oldest major version still supported is 15.

## Decisions

Proposed on 2026-12-13. Each one is validated with the maintainer at the step that needs it, and dated then; the measures of step 0 may amend them.

Version and product:

1. **Oldest supported version** (validated on 2026-12-13): 12.0. At the start, 15.0, the oldest major version its vendor still supports (rule of `docs/guides/DEVELOPER.md`, section "Adding an engine"). Step 0 measures what 14, 13 and 12 would cost; expected differences, to measure: `pg_proc.prokind` (11), `pg_attribute.attgenerated` (12), `pg_attrdef.adsrc` removed (12), `reltuples = -1` for a table never analysed (14), multirange types (14). An older version is kept if it only costs branches on the version in a few queries of the catalog. **12.0, validated on 2026-12-13 after the measures.** On 12.22, 13.23 and 14.25, the protocol, the text of the values, the transactions, the cancellation, the notices, the errors, the read-only session, TLS, the authentication methods and the encodings answer as on 15 to 19 (`docs/reference/SQL-COMPARISON.md`, section 8). The catalog costs one branch of its own: `reltuples` before 14 (`0` read as unknown, decision 39); the columns added in 15 and 18 need their branches for 15 already, and the multirange types and the row types of the sequences change no query. The syntax a version refuses (`MERGE` before 15, `SEARCH` before 14...) is refused by its server, not by Prisme. The account `reader` of the development server `postgresql-oldest` gets `GRANT`s by schema, `pg_read_all_data` coming in 14 ([predefined roles](https://www.postgresql.org/docs/14/predefined-roles.html)). Below 12, not measured: `pg_attribute.attgenerated` and the generated columns come in 12.
2. **One flavor, `postgresql`**, recognized by `server_version_num` and `version()`. The products derived from PostgreSQL (CockroachDB, YugabyteDB, Redshift...) are not supported; a hosted PostgreSQL (RDS, Aurora, Neon, Supabase, Azure, Cloud SQL) is a PostgreSQL. Engine `Engine::Postgresql`, family `server`.

Driver and protocol:

3. **Crate `tokio-postgres`** (0.7, pinned), TLS by `tokio-postgres-rustls` with `aws-lc-rs`, the provider `reqwest` and `mysql_async` build already (decision 11): nothing to install on the system. Step 0 chooses between the simple and the extended protocol by two measures:
    - the **text of each value** as PostgreSQL writes it (the simple protocol sends every value as text, the types of the extensions included, and works through PgBouncer in transaction mode);
    - the **type and origin of each column** (its type OID, `table_oid`, `column_id`), which `SimpleColumn` may lack (<https://docs.rs/tokio-postgres>).

    If neither covers both, the fallback is `postgres-protocol`: the extended protocol, its results asked as text. **Settled at step 0 (2026-12-13): the fallback, a client of Prisme over `postgres-protocol`** (`crates/connectors/src/postgresql/wire.rs`).
4. **Transaction state** read from `ReadyForQuery` (`I` idle, `T` in a transaction, `E` in a failed transaction), without a query of its own. The state `E` shows as the invalidation of DuckDB 2.0 (`docs/roadmaps/DUCKDB.md`, decision 17). `tokio-postgres` does not seem to expose it (to check at step 0 on its latest version): step 0 compares a change proposed upstream (draft in `docs/upstream/`) with a query as a fallback.
5. **Cancellation**: `interrupt` through `CancelToken` (a connection of its own, TLS included); `terminate` through `pg_terminate_backend(pid)` from a second connection, closing the socket as a fallback.
6. **Reading in a stream**: the rows come from the socket as they arrive, the default limit `LIMIT N+1` applying as for every engine. `discard` cancels the statement, then drains the stream. No server-side cursor.
7. **`application_name = 'Prisme'`** (validated on 2026-12-14), so that `pg_stat_activity` names Prisme. MySQL does the same (`program_name` of the connection attributes), for harmony.

Common contracts (changes that reach MySQL too):

8. **Namespaces of two levels, database then schema, the database bound to the connection** (validated on 2026-12-14): `Capabilities` tells which levels a session changes without opening again (`reopened_levels`, the outer levels it does not change in place, beside `switch_namespace`). Changing the database opens the session again, on the server's side, refused while a transaction is open. `ServerTarget::of` receives the whole `Namespace`, instead of `database_name = namespace.name()` (MySQL: one level, unchanged in use).
9. **Navigator of several databases**: `CatalogReader::namespaces` lists the databases (`pg_database`, without the templates and the databases that refuse connections). Opening another database opens a connection of the catalog on it (`OpenOptions::namespace`), kept for the reading.
10. **Current schema**: `current_schema()`; `switch_namespace` runs `SET search_path TO "s", public`. A `SET search_path` written in SQL changes the namespace of the editor (`changes_database`).
11. **TLS in the family `server`** (validated on 2026-12-14), for MySQL too: a mode (`disable`, `prefer` by default, `require`, `verify-ca`, `verify-full`) and an optional certificate of authority; a migration of `connection_servers` (columns with their comments, `CHECK`s), the same options given to `mysql_async` (its TLS by rustls, with the provider `aws-lc-rs` that `reqwest` builds already). Measured on the servers of `compose.yaml` (2026-12-14): every one offers TLS but MariaDB 10.6, none requires it, a connection in clear refused by `require_secure_transport` answers 3159 on both engines; over TLS, `mysql_async` 0.37.1 sends no attribute of the connection, and its `verify-ca` checks the name too (drafts in `docs/upstream/`), which refuses the certificates MySQL makes for itself. Client keys come later, encrypted (`crates/server/src/secrets.rs`).
12. **Pasting a connection URL** (`postgresql://...`, `mysql://...`) into the form fills its fields, for both engines; the password is never kept in clear (rule 7 of `CLAUDE.md`).
13. **Errors** (validated on 2026-12-14): `FailureCause::Engine` gains optional neutral fields, in a boxed `EngineAnswer`: `position`, the character of the error in the query, underlined by the editor (DuckDB fills it too when it gives it), `detail` and `hint`. The interface writes "PostgreSQL a répondu (23505 unique_violation)".
14. **Notices**: `NOTICE` and `WARNING` received asynchronously (`AsyncMessage::Notice`, `RAISE NOTICE` included), tied to the running statement, read by `Session::notices`. `client_min_messages` stays the user's.
15. **Outcome of a write**: the command tag (`INSERT 0 5`, `UPDATE 3`, `MERGE 2`, `COPY 10`) gives the count of rows. No identifier of the row inserted (`RETURNING` exists).

Values and types:

16. **Text of the values**: as PostgreSQL writes them; numbers in plain decimal (`number_text`), `NaN` and `±Infinity` as PostgreSQL writes them (read already by `crates/store/src/numbers.rs`), `bytea` in hexadecimal (`hex`). `TypeFamily` gains `Range` (ranges and multiranges) and `Network` (`inet`, `cidr`, `macaddr`). Arrays go to `List`, composites to `Struct`, `jsonb` to `Json`, `money` to `Decimal`, a domain to the family of its base type. A `TIMESTAMPTZ` follows decision 41 of `docs/roadmaps/DUCKDB.md`: in the time zone of the session or in UTC (`OpenOptions::time_zone`, `zoned_text`, through `SET TimeZone`).
17. **Origin of the columns of a result**: `table_oid` and `column_id` of `RowDescription`, resolved into schema, table and column (`docs/reference/SQL-COMPARISON.md`, section 3.15).

Catalog: the navigator shows every kind of object of PostgreSQL:

18. **Kinds of objects** (validated on 2026-12-14), read in `pg_catalog`, each at the level where PostgreSQL defines it, each with its folder, its icon and its comments (`obj_description`, `shobj_description`, `col_description`); only the folders that are not empty show.
    - **Server**: databases, roles (read only: attributes, memberships), tablespaces.
    - **Database**: schemas, extensions (with their version), event triggers, publications, subscriptions, foreign data wrappers and foreign servers (with their user mappings, without their secret options), procedural languages, casts (`pg_cast`, those of the system left out).
    - **Schema**:
        - tables, partitioned tables (their partitions under them, at every level), views, materialized views, foreign tables, sequences;
        - functions, procedures, aggregates, window functions (`prokind`);
        - types, by sort: enumeration, composite, domain, range (and multirange), base type;
        - collations, operators, operator classes and families, extended statistics (`CREATE STATISTICS`), text search configurations, dictionaries, parsers and templates, conversions of encoding.
    - **Table** (details): columns (identity, generated stored or virtual in 18, collation, default value), constraints, indexes, triggers, rules (`pg_rewrite`), row security policies (with whether row security is enabled or forced), the extended statistics on it, its partitions with their bounds.

    Changes of the contracts that follow, for every engine:
    - `CatalogReader::objects` also serves a namespace of the first level (the objects of a database) and a level of the server (roles, tablespaces, the empty namespace), told by `Capabilities::object_depths`;
    - `ObjectKind` gains the variants needed, with the connector (step 4); `ObjectInfo` gains `parent` (partitions), `subkind` (sort of a type, `ObjectSubkind`) and `extension`; the functions, procedures, aggregates and window functions (`prokind`) are kinds of their own;
    - the order of the folders and their labels come from `Capabilities::object_kinds`, as today;
    - the objects of an extension (`pg_depend`, `deptype = 'e'`) are marked by its name (`ObjectInfo::extension`) and can be grouped, so that they do not hide those of the user (PostGIS adds hundreds of them).

    Rows estimated by `reltuples` (`-1`: unknown, from 14). Namespaces of the system: `pg_catalog`, `information_schema`, `pg_toast`, `pg_temp_*` (`show_system_schemas`). Step 0 lists every kind, version by version; the kinds shown first and those left for later are decided at step 6, on the mockups.
19. **Details of the tables** (validated on 2026-12-14): `IndexInfo` gains its method (`btree`, `gin`, `gist`, `brin`, `hash`, `spgist`), the predicate of a partial index, the columns of `INCLUDE`, its expressions (written in its columns), `NULLS NOT DISTINCT` (15) and `WITHOUT OVERLAPS` (18). `TableDetails` gains the `CHECK` and `EXCLUDE` constraints (`ConstraintInfo`), the rules (`RuleInfo`), the row security and its policies (`RowSecurity`, `PolicyInfo`), the key of a partitioned table and the bound of a partition; `ForeignKeyInfo` its deferral (`Deferral`) and `PERIOD` (18). Each field an engine does not tell keeps its default value and is not sent. Triggers from `pg_trigger`. All through `TableDetailsBuilder`. The DDL of an object (`pg_get_*def`) is an idea for later, common to the engines.

Dialect and classification, without any new layer of protection, as the restrictions of every engine are to be simplified:

20. **`Dialect::Postgresql`** over the `PostgreSqlDialect` of `sqlparser`, completed by Prisme for the statements it does not read (corpus of step 0). `LexicalRules`: nested block comments, strings `$tag$...$tag$`, `E''`, `U&''`, `B''` and `X''`, `::`. `standard_conforming_strings = off` reads as `DialectOptions::no_backslash_escapes = false`. A meta-command of psql (`\d`, `\c`) is refused by a message that names it.
21. **Default limit**: `LIMIT ALL` and `FETCH FIRST` are written limits; `TABLE t` and `VALUES` get the limit; `SHOW`, `EXPLAIN` and `FETCH` are read with a capped reading.
22. **Classification** on the existing switches:
    - `TRUNCATE` under **TRUNCATE TABLE**, the switch beside **DELETE** of every engine;
    - `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX`, `CHECKPOINT` under **Maintenance**;
    - `DO` under **CALL**;
    - `CREATE EXTENSION` and `DROP EXTENSION` under **Extensions**;
    - `COPY ... FROM` under **INSERT**; `COPY ... TO 'file'` under **Écriture de fichiers**; `COPY ... TO STDOUT` refused;
    - `CREATE`, `ALTER`, `DROP SCHEMA` under their verbs; `CREATE DATABASE` under the switches of the schemas, as for MySQL;
    - `MERGE` by the actions of its clauses (`docs/roadmaps/DUCKDB.md`, decision 30);
    - `LISTEN`, `NOTIFY`, `LOCK`, `DISCARD`, `PREPARE`, `DECLARE CURSOR` free.

    Roles, `GRANT` and `ALTER SYSTEM` refused, to review with the simplification of the restrictions.

    Amended on 2026-12-15, every command of PostgreSQL being parsed (`tests/fixtures/postgresql/commands.sql`): each kind of object under the switches of its nearest kind, as DuckDB does for its sequences and types (`docs/roadmaps/DUCKDB.md`, decisions 27 and 31): foreign tables, sequences, types, domains, collations, conversions and text search as tables; indexes, extended statistics and policies under `ALTER TABLE`; aggregates, operators, casts and transforms as functions; procedural languages and access methods under **Extensions**; `IMPORT FOREIGN SCHEMA` under `CREATE TABLE`; `COMMENT ON` and `SECURITY LABEL` under the switch of their object. Amended again on 2026-12-15, the switches being left to the needs: new switches for every engine, one per verb as for the other objects (migration `0062_write_kinds_administration.sql`): **Déclencheurs** (`CREATE`, `ALTER`, `DROP`; event triggers and rules too, and the triggers of MySQL, MariaDB and SQLite, refused before), **Rôles et droits** (`CREATE`, `ALTER`, `GRANT`, `DROP`; `GRANT`, `REVOKE`, `ALTER DEFAULT PRIVILEGES`, `REASSIGN OWNED` and the owner of a large object under **GRANT**, `DROP OWNED` under **GRANT** and the `DROP` of every object; the accounts of MySQL and MariaDB too), **Serveurs distants** (`CREATE`, `ALTER`, `DROP`; foreign data wrappers and user mappings too, and `CREATE SERVER` of MySQL and MariaDB), **Réplication** (publications and subscriptions), **Tablespaces**, and **GLOBAL** beside the settings of security, the group becoming **Réglages**: `ALTER SYSTEM`, and the global settings of MySQL, MariaDB (`SET GLOBAL`, `SET PERSIST`) and DuckDB (`SET GLOBAL`, `RESET GLOBAL`), refused before; with them, `LOAD DATA` of a file of the server under `INSERT` and `SELECT ... INTO OUTFILE` under the writing of files. `SET ROLE` and `SET` / `RESET SESSION AUTHORIZATION` are settings of the session: they change the privileges of the session, not its data. Prepared transactions are refused as the XA transactions of MySQL, with the same message.
23. **Read-only**: `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY`, run after the initialisation statements. A read-only session refuses `SET default_transaction_read_only`, `BEGIN` or `SET TRANSACTION` with `READ WRITE`, and `set_config('default_transaction_read_only', ...)`. Temporary tables stay writable, as PostgreSQL allows.
24. **Progress** (validated on 2026-12-17): `pg_stat_progress_*` (`CREATE INDEX`, `VACUUM`, `ANALYZE`, `CLUSTER`, `COPY`), read through a second connection as for MySQL (`docs/reference/SQL-COMPARISON.md`, section 3.19): the phase and the share of the phase. No view tells the share of a `SELECT`; for any statement, the stage is what it waits for (`wait_event_type` and `wait_event` of `pg_stat_activity`, written `Lock: relation`, `IO: DataFileRead`), when no view gives a phase. A share told at a stage is kept only while the stage stays the same (`crates/server/src/progress.rs`).
25. **Extensions**: `pg_extension` (created: `Loaded`) and `pg_available_extensions` (`Installed`), through `ExtensionReader`.

Others:

26. **Encoding**: `client_encoding = UTF8` set on connection. A database in another encoding (`LATIN1`, `SQL_ASCII`) is measured at step 0; bytes that are not UTF-8 show in hexadecimal, as for DuckDB.
27. **Authentication**: SCRAM-SHA-256, md5 (deprecated in 18) and `trust`, measured at step 0; each refusal has its `ConnectFailure`, which says what to check (`pg_hba.conf`, password, TLS required).
28. **Timeouts**: a session sets neither `statement_timeout` nor `idle_in_transaction_session_timeout`, those of the server apply; their error is an answer of the engine, shown as it is. The field of the SQL run at connection gives `SET search_path` and `SET statement_timeout` as examples.
29. **PostGIS**: `geometry` and `geography` in the family `Geometry`, written as WKT rather than as hexadecimal EWKB if step 0 shows a way without rewriting the query of the user.
30. **Data explorer**: `jsonb`, `json`, arrays and composites open in the explorer, as the structures of DuckDB.
31. **Contract suite and comparison**: PostgreSQL enters the contract suite (step 4); it is measured already by `bench/sql/cases.mjs` (18.6). The translation between dialects stays paused.

Amendments proposed by the measures of step 0 (`docs/reference/SQL-COMPARISON.md`, section 8), each validated or settled at its step:

32. **`money`** (validated on 2026-12-13): written in plain decimal by the connector (`1234.50`, `-5.00`), family `Decimal`, as every number (`docs/roadmaps/V1.md`, section 2.11). PostgreSQL writes it in the currency of `lc_monetary` (`$1,234.50`, `-$5.00`, with `en_US.utf8` and with `C`), its symbol and separators coming from the session, not from the value; written so, the grid sorts it wrong (`$1,234.50` before `$9.00`), while PostgreSQL sorts it by value (measured on 18.7). The number of decimals of the currency is read when a session opens (`scale(1::money::numeric)`); how the connector reads the value depends on the protocol (decision 3). Amends decision 16.
33. **Read-only**: a read-only transaction refuses `CREATE TEMPORARY TABLE` too, and `nextval()`; decision 23 loses "temporary tables stay writable". `BEGIN READ WRITE`, `SET default_transaction_read_only = off` and `set_config(...)` lift the mode without an error, hence their refusal by the classification (decision 23). Applied at step 4: the server refuses these in a read-only session, and the classification refuses what lifts the mode.
34. **Transaction state**: the fallback of decision 4 works on every version measured: `SELECT now() <> statement_timestamp()` answers `t` in a transaction, `f` outside, and fails with 25P02 in a failed transaction. Not needed: the transaction state comes from `ReadyForQuery` (decision 4, open points).
35. **Columns**: `prepare` before the simple protocol gives the type and origin of each column (decision 3): a column of a domain has the base type, an enumeration its own OID to read in `pg_type`, a column of a view its view as origin. It costs a round trip per statement: measured with the protocols at the next box. Superseded by the way (c) of decision 3: `Describe` of the portal gives the columns in the same round trip.
36. **Position of an error**: a count of characters from 1, line breaks included; an error inside a function gives an internal position in the query of the function, not to underline in the editor. Applied at step 6: the editor underlines from the position only an error of the query itself (decision 49).
37. **Booleans** (validated on 2026-12-13): written as each engine writes them, `t` and `f` for PostgreSQL, `true` and `false` for DuckDB.
38. **Statements `sqlparser` does not read** (decision 20; 30 of a corpus of 168, `docs/reference/SQL-COMPARISON.md`, section 8): `postgresql/statements.rs` reads the whole statements it does not know (`TABLE`, `DO`, `MOVE`, `CLUSTER`, `REINDEX`, `CHECKPOINT`, `VACUUM (...)`, `CREATE EVENT TRIGGER`, `CREATE PUBLICATION`, `CREATE STATISTICS`, `CREATE RECURSIVE VIEW`, `CREATE OPERATOR`, `ALTER SYSTEM`, `DROP INDEX CONCURRENTLY`, `ALTER TABLE ... SET SCHEMA`, `CREATE DATABASE` with options, `BEGIN ... DEFERRABLE`), as `duckdb/statements.rs` does for DuckDB; `PREPARE TRANSACTION` is refused as an XA transaction is. A clause inside a statement it reads otherwise (`FOR NO KEY UPDATE`, `EXCLUDE` of a window, `ROWS FROM`, `SEARCH` / `CYCLE`, `GROUP BY DISTINCT`, `AT LOCAL`, `xmlelement(name ...)`, `VIRTUAL`, `LIKE ... INCLUDING`, `WITH CHECK OPTION`, `WITH NO DATA`, the elements of `CREATE SCHEMA`, `NOT NULL` of a domain) and the keywords it refuses as names (`exists`, `interval`, `trim` as columns, 19 labels without `AS`) go into drafts of tickets for `sqlparser` (`docs/upstream/`); until they are fixed, such a statement is refused as today, its message naming the clause that `sqlparser` stopped at.
39. **Catalog queries** (`docs/reference/SQL-COMPARISON.md`, section 8, "Catalog"): one query per kind, valid from 12, a column `"char"` always cast to `text` (from 15, `name || "char"` is ambiguous). Version branches: `reltuples = -1` means unknown from 14; before 14, `0` is shown as unknown, as an empty table and a table of rows never analyzed both give `0` (and `relpages = 0`); the columns of 15 and 18 (`indnullsnotdistinct`, `conenforced`, `conperiod`, `datlocale`...) read only on the versions that have them.
40. **`NOT NULL` constraints** (`contype = 'n'`, from 18): shown as the nullability of their column, as before 18, and not as constraints of their own.
41. **Text of PostGIS** (decision 29 amended): `geometry` and `geography` keep the hexadecimal EWKB that PostGIS writes, as MySQL's geometry keeps its hexadecimal (section 2.11 of `docs/roadmaps/V1.md`: no function of Prisme reads them yet); a view in WKT is a function of the interface, common to the engines, for later. The types of an extension are known by their name and schema, their OIDs changing from one database to the next.
42. **Encodings** (decision 26 completed, `docs/reference/SQL-COMPARISON.md`, section 8, "Encodings"): with `client_encoding = UTF8`, the server converts a database in `LATIN1` and refuses what it cannot send in UTF-8 (22P05, 22021, the bytes of a database in `SQL_ASCII` that are not UTF-8): errors of the engine, shown as they are. Bytes that are not UTF-8 reach Prisme only after a `SET client_encoding` of the user; the connector reads each value as bytes and writes such a value in hexadecimal, as DuckDB's. `tokio-postgres` fails on them ("error deserializing column 0"), one more reason for the way (c) of decision 3.
43. **PgBouncer in transaction mode** (`docs/reference/SQL-COMPARISON.md`, section 8, "PgBouncer in transaction mode"): the way (c), statements without a name, works whatever `max_prepared_statements`, where the way (a) fails on a change of server process when it is 0 (26000); the transaction state, the notices and the cancellation go through. A session there is not a session of the server: a `SET` outside a transaction and a temporary table stay on a process that other clients get, and the next statement may run on another process. Prisme supports it as it is and says so in its documentation; what the session sets itself (`search_path` of `switch_namespace`, `TimeZone`, read-only) is an open point of step 5.
44. **Types and origins of the columns** (step 4, 2026-12-15): all of `pg_type` is read when a session opens (its name by `format_type`, `typtype`, `typcategory`); a type created later and the relations of the origins (`RowDescription`) are read through a connection of the session's own, opened on the first need, the connection of the session streaming the rows of the statement; the relations read are forgotten after a statement whose tag is `ALTER`, `DROP`, `COMMIT` or `ROLLBACK`. A column of a domain is described by its base type, as `RowDescription` gives it (decision 35).
45. **A statement without rows** (step 4, 2026-12-15) is read to its end by `execute`, so that its error is that of `execute`, as for the other engines (contract suite, read-only session). `COPY ... FROM STDIN` is refused by the connector (`CopyFail`): the data of a `COPY` come from a file of the server only.
46. **Built-in extension** (step 4, 2026-12-15): PL/pgSQL, which the server creates in every database (`initdb` puts it in `template1`); every other extension is in the files of the server.
47. **CTE of a result** (step 4, 2026-12-15): not written for PostgreSQL until its literals are measured (step 6), `X'…'` being a bit string there: `FlavorSpec.cte` is `null` for it, and the menus offer the dialects whose CTE the interface writes. Measured at step 6 (2026-12-16, `docs/reference/SQL-COMPARISON.md`, section 8, "CTE of a result"): each value of a PostgreSQL result is cast from its text to the type of its column (`'12.50'::numeric(10,2)`), bytes from their hexadecimal text (`'\x616263'::bytea`), which gives back the same values and types on 12.0 and 19.0; a result of another engine casts its floats, temporals, JSON, bytes and bits to the type of their family. The name of a type is cast to in the dialect of its own engine only (`LiteralOptions.source`).
48. **Schemes of the connection URLs** (validated on 2026-12-15): `postgresql://` alone for PostgreSQL, the full name of the engine; the short `postgres://`, which libpq reads too, is refused as a scheme of no engine. `mysql://` and `mariadb://` for MySQL and MariaDB.
49. **Underline of an error** (2026-12-16): when the answer of the engine gives a position (`EngineAnswer::position`), the editor underlines the word that starts there; without a position, nothing is underlined.
50. **Kinds of objects of the v1** (2026-12-16, decision 18): the roles and tablespaces of the server; the extensions and event triggers of a database; in a schema, the tables (partitioned, foreign), their partitions under their table alone (the folder "Tables" counts the tables of the first level), the views (materialized), the functions (aggregates, window functions), the procedures, the sequences and the types. The folders of a level come after its children (databases, schemas), as "Fichiers" for DuckDB. An event trigger shows for the engines that have them. The other kinds wait for a later version (`docs/ideas/QUESTIONS.md`, section 3).
51. **Failed transaction** (2026-12-16): a transaction where a statement failed (PostgreSQL, DuckDB) shows a red badge "Transaction en échec" in place of "Transaction ouverte", until its end. MySQL and MariaDB have no such state: InnoDB rolls back the failed statement, or the whole transaction on a deadlock (https://dev.mysql.com/doc/refman/8.4/en/innodb-error-handling.html).
52. **Text of an answer of PostgreSQL** (2026-12-16): the quote of the message holds what `psql` writes after it: the line of the statement where the error is with its caret (`LINE 1: …` then `^`, from `position`), then `DETAIL:` and `HINT:` when the engine gives them, so that it reads as the carets of DuckDB in `UiMessage`.
53. **Object of another database** (validated on 2026-12-16): showing a table, or writing the operations on an index, of another database than the current one of the session first makes that database the current one, as "Utiliser cette base" does (the session opened again on it, refused while a transaction is open: nothing runs then, the refusal shown), then names the object without its database, which PostgreSQL refuses in a name (`cross-database references are not implemented`).

Out of scope, listed in `docs/ideas/QUESTIONS.md`: `LISTEN` / `NOTIFY` received live, `COPY` in a stream for the exports, the settings of `pg_settings` (`docs/ideas/SETTINGS.md`), the management of row security, replication, SSH tunnels, Kerberos / GSSAPI.

## Contracts

What PostgreSQL changes in the contracts shared by the engines:

- **Target of a server**: `ServerTarget` carries the whole namespace asked (decision 8); TLS settings in the family `server` (decision 11), MySQL included.
- **Capabilities**: the levels of the namespaces a session switches without opening again (decision 8), the catalog levels of the server and of a database (decision 18).
- **Errors**: `position`, `detail`, `hint` of `FailureCause::Engine` (decision 13), for every engine that gives them.
- **Values**: `TypeFamily::Range`, `TypeFamily::Network` (decision 16).
- **Catalog**: new `ObjectKind` variants, `ObjectInfo::parent` and `subkind`, objects of an extension marked, objects of a database and of the server (decision 18); new fields of `IndexInfo` and `TableDetails` (decision 19).
- **Identity of the client**: `application_name` and `program_name` (decision 7).
- **Internal database**: rows of `engines` and `flavors`; TLS columns of `connection_servers`.

## 0. Measures

Validated on 2026-12-13. Through `bench/postgresql/` (the crates of the connector at their versions, as `bench/duckdb`) and `bench/sql/cases.mjs`, on the containers `prisme-probe-postgresql-<version>` of 12, 13, 14, 15 and 18 (and 19 once released), recorded in `docs/reference/SQL-COMPARISON.md`, new section "PostgreSQL through Prisme", with their date.

- ✅ Text of every type: simple protocol against the extended protocol with results as text
- ✅ Protocol of the connector (validated on 2026-12-13): `prepare` then the simple protocol, against a layer of Prisme over `postgres-protocol` (extended protocol, one round trip, results as text but `money` in binary, transaction state of `ReadyForQuery`), prototyped in `bench/postgresql` and compared on the time of a statement and on the values; decides decision 3
- ✅ Type and origin of each column of a result
- ✅ Transaction state: `ReadyForQuery`, failed transaction, what `tokio-postgres` exposes
- ✅ Cancellation over TLS and without, through the prototype; `pg_terminate_backend`
- ✅ Outcome of a write: command tags
- ✅ Notices received asynchronously, `RAISE NOTICE`
- ✅ Position, detail and hint of the errors
- ✅ `PostgreSqlDialect` of `sqlparser` 0.64 on a corpus of PostgreSQL statements; `pg_get_keywords()`
- ✅ Catalog: differences from 12 to 19; every kind of object, one query per kind, on a demo database that holds them all, PostGIS included
- ✅ Read-only: `SET SESSION CHARACTERISTICS`, `set_config`, temporary tables
- ✅ Encodings other than UTF-8; authentication methods (with the connections)
- ✅ PgBouncer in transaction mode (a container of its own): what works through it, prepared statements and session settings
- ✅ Oldest supported version decided (decision 1): 12.0

## 1. Common contracts, MySQL alone

Nothing visible changes; the contract suite stays green.

- ✅ Namespace given to `ServerTarget`; levels switched without opening again
- ✅ Neutral fields of the errors: `position`, `detail`, `hint`
- ✅ `application_name` / `program_name`
- ✅ Objects of the server and of a database; `ObjectInfo::parent` and `subkind`; objects of an extension marked
- ✅ New fields of `IndexInfo` and `TableDetails`
- ✅ Checks and MySQL / MariaDB walk-through on screen

## 2. TLS of the family `server`

- ✅ Migration of `connection_servers`: mode and certificate of authority
- ✅ TLS of MySQL and MariaDB through rustls
- ✅ Validation, form of the server family
- ✅ Checked on the servers of `compose.yaml`, with and without TLS

## 3. PostgreSQL dialect

- ✅ `Dialect::Postgresql`, `DialectSpec`, `LexicalRules`
- ✅ `postgresql/statements.rs`: the statements `sqlparser` does not read, and `postgresql/tokens.rs` for the syntax it misses inside a statement; the corpus of step 0 and a form or more of every command that psql lists parsed whole (`tests/fixtures/postgresql/corpus.sql`, `commands.sql`)
- ✅ Default limit
- ✅ Classification and verbs (`postgresql/classify.rs`)
- ✅ `keywords/postgresql.yaml`, tested against `pg_get_keywords()`

## 4. PostgreSQL connector

- ✅ `Engine::Postgresql`, `Flavor::Postgresql`, registry; the `ObjectKind` variants of PostgreSQL (decision 18), `TypeFamily::Range` and `Network` (decision 16)
- ✅ `src/postgresql/`: `driver`, `session`, `statement`, `values`, `outcome`, `catalog`, `failure`, `extensions`, over Prisme's client of the protocol (`wire`, `tls`, `sqlstate`); the progress moves to step 7 (decision 24), `execution_progress` false until then
- ✅ `compose.yaml`: `postgresql-oldest` (port 5431) and `postgresql-latest` (5433), demo database `servers/postgresql.sql`, account `reader` (`servers/postgresql-reader.sql`); `src/test_servers.rs`
- ✅ `Fixture` PostgreSQL in the contract suite, and the tests of the connector on the demo database (`postgresql/tests.rs`); `docs/reference/CAPABILITIES.md` generated again
- ✅ Done ahead, as the compiler and the tests ask for them: the migration of `engines` and `flavors` (step 5), the entries of the interface's registries (step 6) with values to complete there: the folders of the kinds of PostgreSQL the navigator shows already, the badge, the icons of `Range` and `Network`, `FALLBACK_DIALECTS`, the operations on an index, `CTE_HINTS` (decision 47); PostgreSQL stays "à venir" in the choice of the type of a connection

## 5. Server, PostgreSQL part

- ✅ Migration of `engines` and `flavors` (with step 4)
- ✅ `dialect_of`: `Flavor::dialect` gives `Dialect::Postgresql` (with step 4)
- ✅ Validation: port 5432 by default, an empty database meaning that of the account (the driver opens it on the database of the account, with step 4). Each engine of a server gives its rules (`Capabilities::server`, `ServerRules`): its default port, which the form takes at step 6, and the bytes at most of the names of a database and of an account, 63 for PostgreSQL, which cuts a longer name without an error (`ProcessStartupPacket`, `src/backend/tcop/backend_startup.c`): a longer one is refused (`name_bytes`)
- ✅ Session opened again on a change of database: a `use` request that changes a level the engine binds to its connection (`reopened_levels`) opens a new connection on the namespace asked, then closes the old one, its temporary tables with it; refused while a transaction is open (`database_change_in_transaction`), the old connection kept when the new one fails
- ✅ Connections of the catalog per database: `?database=` of `GET /api/connections/{id}/catalog` and `/namespaces` opens the connection of the navigator on another database of the server, for the time of the read; the catalog sends the objects of the outer levels first (`Capabilities::object_depths`): those of the server under the empty namespace, those of the database under its name, which the navigator shows at step 6
- ✅ Connection URL pasted: `POST /api/connections/url` reads it with the rules of each engine (`ServerRules::url_schemes`, `url_tls_parameters`, `url_tls_values`; `crates/connectors/src/connection_url.rs`) and gives back the fields of the form, which fills them at step 6; the parameters the settings cannot hold (`sslmode=allow`, `connect_timeout`...) come back by their name alone, for the form to report them

## 6. PostgreSQL interface

Coded with the `frontend-design` skill, in Prisme's theme and rules, checked in both modes at a real 150 % scale. Mockups of the structure first, published as an artifact and validated before the code: form with TLS and URL, navigator of databases then schemas, partitions, error underlined.

- ✅ `FLAVORS`, badge of PostgreSQL
- ✅ Form of the server family with TLS (step 2), the connection URL pasted at the head of "Accès", read by `POST /api/connections/url`, its parameters not held named in a small banner
- ✅ Navigator of several databases: the databases the server lists (objects of the server), each one other than that of the connection read when its line opens (`?database=`) and again with the catalog of its connection; the roles and tablespaces after the databases, the extensions and event triggers of a database after its schemas, the partitions under their table only
- ✅ Icons of the new `ObjectKind` variants of the v1 (decision 50) and of the `TypeFamily` variants
- ✅ Position of an error in the editor (decision 49): the word where the engine places it underlined as a syntax error, with the message of the engine, as long as the text of its query stays as it ran; the answer quotes its line with a caret, then `DETAIL:` and `HINT:` (decision 52)
- ✅ `UiMessage` and `UiAlert`, which overlap, reviewed together before the error banners change: one component, `UiMessage`, with a tone for a banner, and a message that keeps the answer of the server apart, shown preformatted
- ✅ State of a failed transaction (decision 51): `TransactionState` (none, open, failed) in the contract of the sessions and in the `transaction` and `ready` messages, failed for PostgreSQL (`ReadyForQuery` `E`) and DuckDB (aborted transaction); the red badge "Transaction en échec"
- ✅ `CTE_HINTS`, `FALLBACK_DIALECTS`, operations on an index; the CTE of a result written for PostgreSQL (decision 47)
- ✅ `WRITE_KIND_STATEMENTS`, `WRITE_KIND_GROUPS`; the notes of the switches name the statements of PostgreSQL each one covers, and `RENAME TABLE`, which PostgreSQL does not know, leaves its kinds

## 7. Possibilities of PostgreSQL

Each one proposed and validated on its own before it starts.

- ✅ Progress (`pg_stat_progress_*` and the waits of `pg_stat_activity`, decision 24), moved from step 4: measured by `bench/sql/progress-postgresql.mjs`, read by `crates/connectors/src/postgresql/progress.rs`
Left for later on 2026-12-17, the facts gathered here recorded with the ideas:

- Extensions: read by the connector since step 4 (decision 25) and shown as objects of a database in the navigator; their display common to the engines waits (`docs/ideas/EXTENSIONS.md`, questions 5 and 6).
- `EXPLAIN (ANALYZE, FORMAT JSON)`: a plan stays a result of the grid; the readable view common to the engines waits (`docs/ideas/EXPLAIN.md`).

## 8. Documentation

- ✅ `docs/guides/engines/POSTGRESQL.md`; `docs/guides/DEVELOPER.md`: development servers
- ✅ `docs/roadmaps/V1.md` (sections 2.4, 2.5, 2.10; section 3.2 sends to `docs/reference/DEPENDENCIES.md`, where `postgres-protocol` replaced `tokio-postgres`, decision 3), `README.md` (section "PostgreSQL databases"), `docs/ideas/QUESTIONS.md` (out of scope)
- ✅ CI (`.github/workflows/ci.yaml`): the PostgreSQL servers of `compose.yaml` start with the others, their tests run (with step 4)

## What PostgreSQL offers, by step

| Possibility | Steps |
|---|---|
| Databases and schemas, `search_path` | 0, 1, 4, 5, 6 |
| TLS, connection URL | 2, 5, 6 |
| Arrays, ranges, network addresses, composites, domains, `jsonb`, PostGIS | 0, 4, 6 |
| Materialized views, partitions, foreign tables, sequences, types, routines, and every other kind of object | 0, 1, 4, 6 |
| Errors with SQLSTATE, position, detail and hint; notices | 0, 1, 4, 6 |
| Transactions (failed transaction), cancellation, progress | 0, 4, 7 |
| `VACUUM`, `ANALYZE`, `REFRESH MATERIALIZED VIEW`, `COPY`, `DO`, `MERGE` | 3 |
| Extensions | 4, then `docs/ideas/EXTENSIONS.md` |
| Plans of a query (`EXPLAIN`) | `docs/ideas/EXPLAIN.md` |

## Open points, settled at their step

- Simple or extended protocol: settled at step 0 (decision 3), a layer of Prisme over `postgres-protocol`, validated on 2026-12-13 (step 0, "Protocol of the connector").
- Transaction state, change upstream or query: settled at step 0 with the protocol (decision 4), the state read from `ReadyForQuery`; the query of decision 34 is no longer needed.
- Oldest supported version: settled at step 0 (decision 1), 12.0, validated on 2026-12-13.
- Settings of a session behind a pooler in transaction mode (`search_path`, `TimeZone`, read-only): set again in each transaction, or a setting of the connection that names the pooler (step 5, decision 43). Not settled: moved to `docs/ideas/QUESTIONS.md`, question 37, on 2026-12-17.

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-13 | Roadmap created; work started the same day, with the measures of step 0; protocol of the connector and oldest version settled (decisions 1 and 3) |
| 2026-12-14 | Common contracts, TLS of MySQL and MariaDB |
| 2026-12-15 | Dialect, connector, server |
| 2026-12-16 | Mockup of the interface settled, then the interface |
| 2026-12-17 | Progress of a statement, documentation. Finished |
| 2026-12-18 | Released in v0.20.0 |

**Delivered**: steps 0 to 8: PostgreSQL is the fourth engine of Prisme, from its version 12.0. What the connector is and does is described in `docs/guides/engines/POSTGRESQL.md`, and for the user in the README, section "PostgreSQL databases".

**Changed on the way**: the plan started from `tokio-postgres`; the measures of step 0 led to a client of Prisme over `postgres-protocol` (decision 3), which also reads the state of the transaction without a query (decision 4).

**Left**:

- The display of the extensions (`docs/ideas/EXTENSIONS.md`) and the plans of a query (`docs/ideas/EXPLAIN.md`), as features common to the engines.
- The settings of a session behind a pooler: `docs/ideas/QUESTIONS.md`, question 37.
