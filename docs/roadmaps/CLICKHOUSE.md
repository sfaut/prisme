# ClickHouse: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-22 | 2026-12-22 | 2026-12-23 | — | v0.22.0 (2026-12-23) |

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on ClickHouse as a source, the fifth engine after MySQL / MariaDB, SQLite, DuckDB and PostgreSQL, and the third one reached over the network. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. Each step is worked on a local branch of its own (`clickhouse-measures` for step 0), merged into `master` once the maintainer validates it: a session that resumes the work switches to the branch of the step under way, if there is one (`git branch --list 'clickhouse-*'`), reads this file and starts again from its first box ⬜. The state of the work lives in the repository only (boxes, dated decisions, measures in `docs/reference/SQL-COMPARISON.md`, one commit per reason), never in a conversation.

The target is the ClickHouse server (validated on 2026-12-22). chDB, ClickHouse embedded as a library, is left for later: `libchdb` has no build for Windows (<https://github.com/chdb-io/chdb-core/issues/378>, read on 2026-12-22).

ClickHouse brings notions Prisme has not met yet: two protocols to choose from, HTTP, without a lasting connection, and native TCP, which keeps a state; no transaction offered, the first engine with `Capabilities::transactions` false; TLS on a port of its own (HTTP 8123 and 8443, native 9000 and 9440), so that a connection cannot prefer TLS and fall back in clear; `UPDATE` and `DELETE` as mutations, which may go on after their statement; types that wrap others (`Nullable`, `LowCardinality`, `Array`, `Tuple`, `Map`, `Variant`, `Dynamic`).

ClickHouse supports its last three versions and its last two LTS versions (<https://github.com/ClickHouse/ClickHouse/blob/master/SECURITY.md>). On 2026-12-22: 26.12, 26.11, 26.10, 26.8 (LTS) and 26.3 (LTS).

## Decisions

Proposed on 2026-12-22. Each one is validated with the maintainer at the step that needs it, and dated then. "(measured)" marks those that the measures of step 0 settle or amend.

Version, product and protocol:

1. **Oldest supported version** (measured): 26.3, the oldest version its vendor still supports. 25.8 and 25.3 are measured, and kept if they only cost branches on the version in a few queries of the catalog (rule of `docs/guides/DEVELOPER.md`, section "Adding an engine").
2. **One flavor, `clickhouse`**: `Engine::Clickhouse`, `Flavor::Clickhouse`, `Dialect::Clickhouse`, family `server`. ClickHouse Cloud is a ClickHouse.
3. **Protocol** (measured): two prototypes compared on the values, the time and the code to maintain.
    - (a) **HTTP**, the favorite: the server writes the text of the values, and `reqwest` is there already; the session, the cancellation and the progress take requests of their own.
    - (b) **Native TCP**: the connection carries the session, the progress, the errors and the cancellation, but Prisme decodes the binary form of each type.

    The emulations of MySQL and PostgreSQL, gRPC and Arrow Flight are set aside: the server must enable them. The official crate `clickhouse` reads rows whose type is known at compile time, where Prisme discovers the columns of a result. Decisions 4 to 8 describe the way (a), and are written again if the way (b) wins.

Session, over HTTP:

4. **Format of the results** (measured): `TabSeparatedWithNamesAndTypes`, whose `\N` differs from any text and which keeps the bytes; compared with `RowBinaryWithNamesAndTypes`.
5. **Session** (measured): one `session_id` per session of Prisme (temporary tables, `SET`), kept alive before it expires (60 s by default); an expired session is reported, never opened again silently. The current database goes by the parameter `database`.
6. **Cancellation** (measured): one `query_id` per statement, `KILL QUERY` by a request beside it, as closing the HTTP connection does not stop the statement.
7. **Error after the first rows** (measured): the status stays 200, and the block of the exception is recognized by the header `X-ClickHouse-Exception-Tag`. A result cut short is never given as complete.
8. **Read-only** (measured): `readonly=2` on each statement. An account whose profile is `readonly=1` refuses any setting sent.
9. **TLS**: `ServerRules` gains the modes an engine offers; ClickHouse offers `disable`, `require`, `verify-ca` and `verify-full`, and its default port follows the mode.

Dialect and classification, without any new layer of protection:

10. **Default limit**: `LIMIT N+1` goes before `SETTINGS` and `FORMAT`, and differs from `LIMIT BY`. A `FORMAT` clause written by the user is refused by a message that names it, as the grid reads a format of its own. So are `INTO OUTFILE` and `FROM INFILE`, which belong to the client: over HTTP the server writes and reads no file (amended by decision 22).
11. **Classification**: `ALTER TABLE ... UPDATE` and `ALTER TABLE ... DELETE` under **UPDATE** and **DELETE**; `OPTIMIZE` and the `SYSTEM` statements that destroy nothing under **Maintenance**; `INSERT INTO FUNCTION` and `BACKUP` under the writing of files (`INTO OUTFILE`: decision 22).

Values, catalog and contracts:

12. **Types**: `Nullable` and `LowCardinality` take the family of their inner type; `Array` goes to `List`, `Tuple` and `Nested` to `Struct`, `Map` to `Map`, `Variant` and `Dynamic` to `Variant`, `IPv4` and `IPv6` to `Network`. Integers up to 256 bits, in plain decimal.
13. **Catalog**: databases, tables, views, materialized views, dictionaries (new `ObjectKind::Dictionary`), functions of the user, roles. Details of a table: engine, sorting key, primary key, partition, TTL, skipping indexes, projections.
14. **Progress** (measured): `system.processes`, read through a request beside the statement.
15. **Additions to the contracts**, neutral, and empty for the engines without them:
    - `ColumnInfo`: `DEFAULT`, `MATERIALIZED` or `ALIAS` expression, codec, TTL; `IndexInfo`: granularity;
    - `ExecutionProgress`: memory;
    - `StatementOutcome`: a mutation started and not finished, never told as done;
    - cost of the reading of a result, rows and bytes read, shown with it (validated on 2026-12-22, then dropped by decision 30);
    - the row of `WITH TOTALS` is an ordinary last row of the result, as those of `ROLLUP` and `CUBE` on every engine (validated on 2026-12-22): no contract, no display of its own. The user who writes the clause answers for the use of its result.

Out of scope, for `docs/ideas/QUESTIONS.md`: chDB, experimental transactions, translation between dialects (paused), administration of the clusters.

Models among the engines already served: MySQL and MariaDB for a database that holds its tables without a schema, `USE` in place, `KILL QUERY` and the names between backticks; PostgreSQL for TLS by `rustls` and the split of the connector into files; DuckDB for the nested types.

Amendments proposed by the measures of step 0 (2026-12-22, `docs/reference/SQL-COMPARISON.md`, section 9), to validate:

16. **Protocol and format** (validated on 2026-12-22): HTTP and `TabSeparatedWithNamesAndTypes` (settles decisions 3 and 4). ClickHouse writes the text of each type, where the native protocol asks Prisme for a decoder of each one, to follow at each version of the server; tests, times and reasons in `docs/reference/PERFORMANCES.md`, section 22.
17. **Oldest supported version** (validated on 2026-12-22): 25.3, although its vendor no longer supports it (settles decision 1). The queries of the catalog, the values, the sessions and the cancellation answer alike from 25.3 to 26.12. The end of a result cut short is recognized the same way on all of them, by the broken connection and the last `__exception__` of the body; the tag of 26.3 (decision 7) only frames the message.
18. **Read-only**: `readonly=2` lets `INSERT INTO FUNCTION file(...)` write a file on the server until 26.8: the classification refuses it in a read-only session (completes decision 8). For an account in `readonly=1`, read by `getSetting('readonly')`, the connector sends none of the settings it refuses.
19. **Mutations**: `ALTER TABLE ... UPDATE` answers before its mutation runs, and a mutation that fails is only told by `system.mutations`. The outcome says that the mutation is started, without a count, which the server does not give (completes decision 15).
20. **Position of an error**: read in the message of a syntax error, which alone tells it.
21. **Dialect**: `sqlparser` misses 64 of the 155 statements of the corpus that ClickHouse 26.3 reads: step 2 reads them itself, as `postgresql/statements.rs` does (completed by decision 23).
22. **Clauses of the client** (2026-12-22): `INTO OUTFILE` is refused as `FORMAT`, and no longer put under the writing of files. Measured over HTTP: 25.3 refuses it, 26.12 answers the rows and writes no file, so that a user would believe in a file that does not exist.
23. **Reading of the statements** (2026-12-22): Prisme reads every statement of ClickHouse itself, queries included, `sqlparser` serving its tokens and the beautifier only. A statement read by the one or by the other according to its syntax would have two classifications. The counterpart: a syntax error inside a query (a missing comma) is told by the server when it runs, not underlined before.
24. **Set operations** (2026-12-22): the last `LIMIT` of a `UNION` is that of its last `SELECT` alone, so none is added for the whole: the reading stops by itself after the extra row.
25. **Objects without a switch of their own** (2026-12-22): `DETACH` as `DROP`, `ATTACH` and `UNDROP` as `CREATE`; dictionaries as tables; quotas, settings profiles and tokens as roles; named collections as servers; workloads, resources and handlers as settings of the server; `TRUNCATE DATABASE`, which drops the tables, as `DROP TABLE` and `DROP VIEW`; a command of `SYSTEM` that Prisme does not know as the control of the server. `SET readonly` and `SET allow_ddl` are refused in a read-only session.
26. **Case of the names** (2026-12-22): the names of ClickHouse are case-sensitive, functions and types included: the beautifier puts the keywords alone in capitals, and only the reserved words in a query that `sqlparser` does not read.
27. **Rows of a result** (2026-12-22): asked with the line break `\r\n` (`output_format_tsv_crlf_end_of_line`), so that the empty line before the totals is told from an empty text. An account in `readonly=1` refuses the setting: only a result of one column of texts then shows an empty row before its totals.
28. **Stop of a result left** (2026-12-22): `KILL QUERY` while its answer is still received, as the server answers the stop only once it can write its rows (up to 30 s otherwise). An account that may not read `system.processes` can stop nothing: **Annuler** tells the right it lacks, and a result left closes its connection.
29. **Counts of a write** (2026-12-22): an `INSERT` tells the rows inserted from 26.3; before, the server also counts those its materialized views write, so Prisme tells them as rows written only. A mutation tells that it is started, unless the statement or the session waits for it (`mutations_sync`).
30. **No reading cost** (2026-12-22): Prisme tells neither the rows nor the bytes ClickHouse reads to answer, during the statement or after it; the count shown is that of the rows of the grid. This replaces what decision 15 had validated: a figure that is right for a `GROUP BY`, partial for a `SELECT *`, and that changes from one run to the next, would mislead. The cases are measured in `docs/reference/SQL-COMPARISON.md`, section 9, "Rows read by a statement". Solutions examined:

    | Solution | What it gives | Why it is set aside |
    |---|---|---|
    | Header `X-ClickHouse-Summary`, as it comes | the count when the answer leaves | partial when the rows leave during the reading: 0.5 to 2 million told for 3 million read |
    | The same, shown only when it reaches the total expected | nothing in most of the partial cases | shown or not without a visible reason; the total is sometimes 0 or absent, and a partial count then passes for a whole one |
    | `system.processes`, read during the statement | the count of the moment | the statement leaves it as it ends: its last value is not the total |
    | `wait_end_of_query=1` | the exact count, always | the server keeps the whole result before the first row: no progressive display, against the reading in streaming |
    | `system.query_log`, read afterwards | the exact count, always | written up to 7 s later; asks for a right that ordinary accounts may lack; can be off on the server; one more request per statement |
    | `SYSTEM FLUSH LOGS`, then `system.query_log` | the same at once | asks for a right of administration, refused in a read-only session, and makes the server write all its logs for each statement |
    | Native protocol | the count sent along with the rows; its exactness at the end is not measured | no crate gives both the types and this count (below), and Prisme would still write the text of each value: too much for one figure |

    Rust crates that speak the native protocol, read in their published source on 2026-12-23, none run:

    | Crate | Rows read | Types | State |
    |---|---|---|---|
    | `klickhouse` 0.17.0 | given (`subscribe_progress`) | without `Variant`, `Dynamic`, `JSON`, `Time` | active, version of 2026-12-02 |
    | `clickhouse-arrow` 0.2.1 | given (events) | `JSON` alone among these | last version of 2025-12-14 |
    | `clickhouse-native-rs` 2.25.1 | received, then dropped: not in its API | all of these | first published on 2026-11-27, 39 versions, one maintainer; not tested by it on 25.3 |

    `clickhouse-native-client` 0.1.0 was not read. The official crate `clickhouse` 0.15.3 goes over HTTP; its README announces the native protocol over TCP as a plan. Whatever the crate, it returns Rust values: Prisme would write their text itself, where ClickHouse writes it over HTTP.

    The native protocol is to be looked at again if the need shows (`docs/ideas/QUESTIONS.md`, point 38), where a driver of Prisme's own is under consideration for later. The share of the progress, common to the engines, stays: it says that the statement goes on, not what it cost.
31. **Compression** (2026-12-22): none (`docs/reference/PERFORMANCES.md`, section 22.6).
32. **Development servers** (2026-12-22): 25.3.1.2703, the first 25.3, 26.8.72.6 and 26.12.4.14, on the ports 8121, 8122 and 8124, and 8441, 8442 and 8444 over TLS, with a certificate for `localhost` made on their first start: no key goes into the repository.
33. **Settings of a connection** (2026-12-23, measured in `docs/reference/SQL-COMPARISON.md`, section 9, "Connections: TLS and accounts"):
    - the names of account and of database take 255 characters, on every server engine, in place of 80 and 64, the limits of MariaDB and MySQL: ClickHouse takes more. A server that takes less refuses the name by itself;
    - the URL `clickhouse://` reads TLS from `secure` or `s`, written alone as `clickhouse-client` does, or with a value (`true`, `1`, `false`, `0`) as other clients do; TLS then checks the certificate, as they do. Without a port, that of HTTP goes with the mode: 8123 or 8443. A port written is kept: that of the native protocol (9000) is refused by the server, whose message names the port to use.
34. **Interface** (2026-12-23, mockups validated before the code):
    - badge in the colors of ClickHouse, yellow on black, apart from the amber of MariaDB; the form is that of the other servers;
    - navigator: the types as the engine writes them, a column with its expression, its codec and its expiry on its line, the columns of the sparse primary key in bold without the icon of a unique key, a folder for the projections, one for the storage, one for the dictionaries, the functions at the level of the server; no folder for the foreign keys, the references and the triggers;
    - these differences are neutral capabilities (`server_kinds`, `foreign_keys`, `triggers`, `case_sensitive_types`) and a lexical rule (`unicode_names`), read by the components;
    - the CTE casts each value from its text, as that of PostgreSQL, its rows read by the table function `VALUES`, which 25.3 reads too;
    - the memory of a running statement (`ExecutionProgress::memory`) is not shown: the grid tells the number of rows alone.

## 0. Measures

Validated on 2026-12-22. Through `bench/clickhouse/` and `bench/sql/cases.mjs`, on the containers `prisme-probe-clickhouse-<version>` of 25.3, 25.8, 26.3, 26.8 and 26.12, recorded in `docs/reference/SQL-COMPARISON.md` with their date.

- ✅ Protocol of the connector: prototypes over HTTP and native TCP (decision 3)
- ✅ Text of every type; format of the results
- ✅ Session: temporary tables, settings, expiry, current database
- ✅ Errors: code, name, position; error after the first rows
- ✅ Cancellation
- ✅ Read-only, with an account in `readonly=1`
- ✅ Outcome of a write; mutations
- ✅ Progress
- ✅ TLS and authentication
- ✅ `ClickHouseDialect` of `sqlparser` 0.64 on a corpus of statements; keywords
- ✅ Catalog: differences between the versions
- ✅ `bench/sql/cases.mjs`: ClickHouse measured rather than quoted
- ✅ Oldest supported version decided (decision 1)

## 1. Common contracts

Nothing visible changes for the other engines; the contract suite stays green.

- ✅ TLS modes and port by mode in `ServerRules` (decision 9)
- ✅ Interface checked with `Capabilities::transactions` false: nothing to change, as the badge follows the state of the session (`none`) and the interface sends no `BEGIN` of its own
- ✅ Fields of the catalog (decision 13): `ColumnInfo::expression`, `codec` and `ttl`, `IndexInfo::granularity`, `TableDetails::storage`, `sorting_key`, `sparse_primary_key`, `ttl` and `projections`, `ObjectKind::Dictionary` (its folder in the navigator comes with step 5)
- ✅ Additions of decision 15: `ExecutionProgress::memory`, `StatementOutcome::started_only`, shown since step 5; the memory is not shown (decision 34)

## 2. ClickHouse dialect

- ✅ `Dialect::Clickhouse`, `DialectSpec`, `LexicalRules`
- ✅ Statements `sqlparser` does not read (decision 23)
- ✅ Default limit; clauses `FORMAT`, `INTO OUTFILE` and `FROM INFILE` refused by name
- ✅ Classification and verbs, `write_kinds.yaml`
- ✅ `keywords/clickhouse.yaml`
- ✅ Beautifier: names in their case, clauses that `sqlparser` takes for aliases

## 3. ClickHouse connector

- ✅ `src/clickhouse/`: client of the protocol chosen, `driver`, `session`, `statement`, `values`, `outcome`, `catalog`, `failure`, `progress`
- ✅ `compose.yaml`: `clickhouse-oldest`, `clickhouse-lts`, `clickhouse-latest`, demo database `servers/clickhouse/demo.sql`, account `reader`; CI
- ✅ `Fixture` in the contract suite; `docs/reference/CAPABILITIES.md` and `docs/reference/TYPE-FAMILIES.md` generated again

## 4. Server

- ✅ Migration of `engines` and `flavors` (with step 3, whose tests compare the tables with the engines)
- ✅ Validation of the settings; connection URL `clickhouse://` (decision 33)
- ✅ Sessions and catalog through the server, on the three development servers

## 5. Interface

Mockups of the structure first, validated before the code: form with TLS and port, details of a table, dictionaries.

- ✅ `FLAVORS`, badge, icons, form
- ✅ Navigator and details of a table
- ✅ CTE of a result
- ✅ Outcome of a mutation that goes on after its answer (`StatementOutcome::started_only`)
- ✅ Texts in the five languages
- ✅ ClickHouse ready in the choice of the type of a connection

## 6. Documentation

- ✅ `docs/guides/engines/CLICKHOUSE.md`, `docs/guides/DEVELOPER.md` (development servers), `README.md`, `docs/roadmaps/V1.md`, `docs/reference/DEPENDENCIES.md`, `docs/ideas/QUESTIONS.md`

ClickHouse Cloud is not tested: the development servers and the CI run ClickHouse in Docker only.

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-22 | Roadmap created; work started the same evening, with the measures of step 0 |
| 2026-12-22 | Decisions 3 and 4 settled by the measures (decision 16); steps 1 and 2, contracts and dialect |
| 2026-12-23 | Steps 3 to 6: connector, server, interface, documentation. Finished |
| 2026-12-23 | Released in v0.22.0 |
| 2026-12-24 | Guide of the engine moved to `docs/guides/engines/CLICKHOUSE.md` |

**Delivered**: the seven steps, every box ticked: ClickHouse is the fifth engine of Prisme.

**Changed on the way**: two protocols were possible; the measures of step 0 chose HTTP, as ClickHouse then writes the text of each type itself (decision 16).

**Left**: ClickHouse Cloud is not tested, and chDB waits for a build for Windows.
