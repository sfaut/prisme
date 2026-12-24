# PostgreSQL engine

PostgreSQL is the second engine reached over the network, after MySQL and MariaDB, in the family `server`. Its connector is `crates/connectors/src/postgresql/`, over Prisme's own client of its protocol (`wire.rs`, on the crate `postgres-protocol`, TLS by `rustls` in `tls.rs`); its dialect is the `Dialect::Postgresql` of `crates/dialects`. Each behaviour of the server that a rule below relies on is measured by `bench/postgresql` or `bench/sql` and recorded in `docs/reference/SQL-COMPARISON.md`, sections 3.19 and 8; the decisions are in `docs/roadmaps/POSTGRESQL.md`, decision 3 for the choice of a client of its own over `tokio-postgres`.

## Version

From 12.0 (`docs/roadmaps/POSTGRESQL.md`, decision 1), tested on the development servers `postgresql-oldest` (12.0) and `postgresql-latest` (see `docs/guides/DEVELOPER.md`, section "Development servers"). One flavor, `postgresql`; a hosted PostgreSQL is a PostgreSQL, the products derived from it are not supported. The catalog branches on the major version for the columns a later version adds (15, 18) and for `reltuples` before 14; the progress reads the views a version has (`pg_stat_progress_analyze` from 13, `_copy` from 14).

## Opening a session

`crates/connectors/src/postgresql/driver.rs`, `wire.rs`:

1. A connection, within `CONNECT_TIMEOUT`, on the database of the namespace, else that of the account: TLS as its mode asks (`crate::tls`), then the authentication the server asks (`trust`, password in clear, md5, SCRAM bound to the TLS channel when the server offers it), with `application_name = Prisme` and `client_encoding = UTF8`. Each refusal has its `ConnectFailure`, which says what to check (`failure.rs`).
2. Its statements, in order: those of **À la connexion**, the schema of the namespace (`SET search_path TO "s", public`), the time zone of the user (`SET TimeZone`, unless the timestamps are asked in UTC), then `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY` for a read-only session.
3. The identity of the server (`server_version`, `version()`), the digits of its currency (`money`), and all of `pg_type`, which names the types of the columns (`values::TYPES_QUERY`).

## Sessions and connections

- **One connection per session**, bound to its database: the namespace has two levels, the database then the schema (`NamespaceLevel::Database`, `Schema`). The schema changes in place (`switch_namespace`, `SET search_path`); a `SET search_path` written in SQL changes the namespace of the editor too. The database does not: **Utiliser cette base** opens the session again on it (`Capabilities::reopened_levels`), refused while a transaction is open.
- **Connections beside it**, opened on their first need, each through `ServerTarget::bare` (without the initialisation statements nor the read-only mode), and given up after a failure (`server::SideConnection`): the lookups of the types and relations a result names that the session does not know yet (`statement.rs`, `Lookup`), as the connection of the session is busy sending the rows; the readings of the progress; the cancel requests and the end of the process.
- The statements have no name: a session works through PgBouncer in transaction mode, whatever its `max_prepared_statements`, though its `SET`s and temporary tables then stay on a process other clients get (decision 43).

## Values and types

`crates/connectors/src/postgresql/values.rs`. Every value is asked as text (`Bind`), and written as PostgreSQL writes it (`docs/roadmaps/V1.md`, section 2.11), but for the families Prisme writes the same for every engine: `bytea` in hexadecimal (`columns::hex`), a floating-point number in plain decimal (`number_text`), `money` in plain decimal (decision 32), and bytes that are not UTF-8 in hexadecimal (`columns::text_or_hex`). Booleans stay `t` and `f`, the geometries of PostGIS their hexadecimal EWKB.

- **Type of a column**: its OID, named by the types of the database and its modifier written as `format_type` writes it (`varchar(20)`, `numeric(10,2)`); its family from its category (`typcategory`), its OID and its name: arrays in `List`, composites in `Struct`, ranges and multiranges in `Range`, `inet`, `cidr` and `macaddr` in `Network`, `hstore` in `Map`, the text types of the extensions in `Text`, a domain in the family of its base type ([reference/TYPE-FAMILIES.md](../../reference/TYPE-FAMILIES.md)). The types of an extension are known by their name and schema, their OIDs changing from one database to the next.
- **Origin of a column**: `table_oid` and `column_id` of `RowDescription`, resolved into its schema, table and column (`RELATIONS_QUERY`); the relations read are forgotten after a statement whose tag is `ALTER`, `DROP`, `COMMIT` or `ROLLBACK`.
- **Reading**: each statement in one round trip (`Parse`, `Bind`, `Describe`, `Execute`, `Sync`); its columns, then its rows as they come from the socket, then its tag and the transaction state. A statement without rows is read to its end by `execute`. A reading given up (`discard`) cancels the statement, then drains its messages.

## Outcome of a write

`crates/connectors/src/postgresql/outcome.rs`: the tag of `CommandComplete` gives the count of rows (`INSERT 0 5`, `UPDATE 3`, `MERGE 2`, `COPY 10`). No identifier of the row inserted (`RETURNING` gives it). The notices (`NOTICE`, `WARNING`, `RAISE NOTICE`) come with the statement and are read by `Session::notices`.

## Transactions

- Statements: `BEGIN` / `START TRANSACTION`, `COMMIT` / `END`, `ROLLBACK` / `ABORT`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`. Prepared transactions (`PREPARE TRANSACTION`) are refused, as the XA transactions of MySQL.
- State: from each `ReadyForQuery` (`I`, `T`, `E`), without a statement. `E` is a failed transaction (`TransactionState::Failed`): every statement is refused until its `ROLLBACK`, shown by the red badge **Transaction en échec** (decision 51).
- The DDL is transactional. A read-only session refuses `CREATE TEMPORARY TABLE` and `nextval()` too; the classification refuses what would lift the mode (`BEGIN READ WRITE`, `SET default_transaction_read_only`, `set_config(...)`, decision 23).

## Cancellation

`session.rs`, `PostgresqlCanceller`: `interrupt` sends a cancel request through a connection of its own, with the key of the session (`BackendKeyData`): the statement fails with 57014, the session goes on. `terminate` runs `pg_terminate_backend(pid)` from another connection, which ends the process of the session whether a statement runs or not.

## Progress

`crates/connectors/src/postgresql/progress.rs`, through a second connection of the account, opened at the first reading and kept out of the history of the queries: the line of `pg_stat_activity` of the process of the session, joined to the view `pg_stat_progress_*` that has it (`CREATE INDEX`, `VACUUM`, `CLUSTER` and `VACUUM FULL`, `ANALYZE`, `COPY`). The stage is the phase of the view, else what the statement waits for (`Lock: relation`, `IO: DataFileRead`); the share is that of the phase, from the counters of its work, none for a phase that counts nothing. No view tells the share of a read (`docs/reference/SQL-COMPARISON.md`, section 3.19, decision 24).

## Errors

An answer of the server is an answer of the engine (`FailureCause::Engine`, `failure.rs`): its SQLSTATE code, named by `sqlstate.rs` (generated from `errcodes.txt`), its message, and `EngineAnswer` with its `position`, `detail` and `hint`. The interface writes "PostgreSQL a répondu (23505 unique_violation)", then the line of the statement with its caret, `DETAIL:` and `HINT:`, as `psql` does (decision 52); the editor underlines the word at the position (decision 49).

## Catalog

`crates/connectors/src/postgresql/catalog.rs`, read in `pg_catalog`, one query per level and part, valid from 12 (decisions 18, 19, 39, 40 and 50):

- the server (the empty namespace): its databases (`pg_database`, without the templates and those that refuse connections), roles and tablespaces;
- a database: its schemas, extensions and event triggers; a database other than the session's is read through a connection of the catalog opened on it;
- a schema: tables (partitioned, foreign; a partition under its partitioned table), views (materialized), functions, aggregates, window functions, procedures, sequences and types (by sort, `ObjectSubkind`), the objects of an extension marked by its name (`ObjectInfo::extension`); rows estimated by `reltuples`;
- a table: its columns (identity, generated, collation, default), keys and indexes (method, predicate, `INCLUDE`, expressions, `NULLS NOT DISTINCT`), `CHECK` and `EXCLUDE` constraints, foreign keys with their deferral, triggers, rules, row security and its policies, the key of a partitioned table and the bound of a partition. A `NOT NULL` constraint of 18 is the nullability of its column.

The schemas of the system: `pg_catalog`, `information_schema`, `pg_toast`, `pg_temp_*`. The extensions: `pg_extension` (created, `Loaded`) and `pg_available_extensions` (`Installed`, `extensions.rs`).

## Dialect

- **Lexical rules**: block comments nest; strings in dollars (`$tag$...$tag$`), `E''` (the backslash escapes there, and in every string when `standard_conforming_strings` is off), `U&''`, `B''`, `X''`; `::` casts; names in double quotes.
- **Keywords**: `crates/dialects/keywords/postgresql.yaml`, tested against `pg_get_keywords()` of the servers (`tests/fixtures/postgresql/`).
- **Parser**: the `PostgreSqlDialect` of `sqlparser`, with the statements Prisme parses itself (`crates/dialects/src/postgresql/statements.rs`: `TABLE`, `DO`, `MOVE`, `CLUSTER`, `REINDEX`, `CHECKPOINT`, `VACUUM (...)`, `CREATE EVENT TRIGGER`, `CREATE PUBLICATION`, `CREATE STATISTICS`, `ALTER SYSTEM`...) and the syntax it misses inside a statement, rewritten on the tokens (`postgresql/tokens.rs`); every command of `tests/fixtures/postgresql/commands.sql` is parsed. A statement left unparsed is refused, a command of `psql` (`\d`) by a message that names it.
- **Default limit**: `LIMIT ALL` and `FETCH FIRST` are written limits; `TABLE t` and `VALUES` get one; `SHOW`, `EXPLAIN` and `FETCH` are read with a capped reading.

## Writes

The classification (`crates/dialects/src/postgresql/classify.rs`) puts each command under the switches of its nearest kind (decision 22): `TRUNCATE` under **TRUNCATE TABLE**; `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX`, `CHECKPOINT` under **Maintenance**; `DO` under **CALL**; `CREATE` and `DROP EXTENSION` under **Extensions**; `COPY ... FROM` under **INSERT**, `COPY ... TO 'file'` under **Écriture de fichiers**, `COPY ... TO STDOUT` refused and `COPY ... FROM STDIN` refused by the connector (`CopyFail`); `MERGE` by its actions; sequences, types, domains and the other objects of a schema as tables, aggregates and operators as functions; roles and rights, triggers, foreign servers, replication, tablespaces under their switches, `ALTER SYSTEM` under **GLOBAL**. `LISTEN`, `NOTIFY`, `LOCK`, `DISCARD`, `PREPARE`, `DECLARE CURSOR` are free. Each statement under a switch has its entry in `crates/dialects/write_kinds.yaml`.

## Interface

What the interface knows of PostgreSQL (`web/src/api/flavors.ts`, `FLAVORS.postgresql`), besides its capabilities:

- **Editor**: operators `+-*/<>=~!@#%^&|`?`, parameters `$1`.
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`): rows in `VALUES (...)`, each value cast from its text to the type of its column (`'12.50'::numeric(10,2)`), bytes from their hexadecimal text (`'\x616263'::bytea`, decision 47).
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX new_index_name ON "s"."t" (...)`, then, but for the primary key, `REINDEX INDEX`, `ALTER INDEX ... RENAME TO` and `DROP INDEX`, named by their schema; an object of another database first makes it the current one (decision 53).
- **Badge**: sky blue (`--badge-postgresql`, `--badge-postgresql-bg`, `web/src/assets/main.css`).
- **Connections manager**: the form of the servers (`ConnectionFormServer.vue`), with the **URL de connexion** (`postgresql://`, its `sslmode`, decision 48) and TLS.
- **Navigator**: databases then schemas, **Utiliser cette base** and **Utiliser ce schéma**, the folders of the server (roles, tablespaces) and of a database (extensions, event triggers) after their children.
