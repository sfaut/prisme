# ClickHouse engine

ClickHouse is the third engine reached over the network, in the family `server`. Its connector is `crates/connectors/src/clickhouse/`, over its HTTP interface (`http.rs`, on `reqwest`); its dialect is the `Dialect::Clickhouse` of `crates/dialects`. Its behaviours are measured in `docs/reference/SQL-COMPARISON.md`, section 9; the decisions are in `docs/roadmaps/CLICKHOUSE.md`.

- **Version**: from 25.3 (decision 17), one flavor. No query of the connector depends on the version; only the count of an `INSERT` does (26.3).
- **Session** (`link.rs`, `session.rs`): a `session_id` drawn at random, asked by every request with `session_check=1`, so that a lost session is told and never created again without its temporary tables. A request every quarter of its delay keeps it; `close_session=1` ends it. A session opens on its database, then runs its initialisation statements, its time zone (`session_timezone`) and `SET readonly = 2` when it is read-only. An account in `readonly=1` gets no setting.
- **Rows** (`statement.rs`): `TabSeparatedWithNamesAndTypes`, read line by line as it arrives. The line `__exception__`, or the empty line before it, holds the lines that follow until the end of the body, which tells a failure from a row of that text. The totals and the extremes are ordinary rows.
- **Values** (`values.rs`): the text of the server, its escapes undone; floating-point numbers in plain decimal, states of aggregates in hexadecimal, a `String` too when it is not UTF-8.
- **Stop**: `KILL QUERY` by a request beside the session. A result left is received while its statement is stopped (decision 28).
- **Outcome** (`outcome.rs`): the header `X-ClickHouse-Summary`; `prisme_dialects::clickhouse::mutation` tells the statements that go on after their answer. What a statement reads is not told (decision 30).
- **Progress** (`progress.rs`): the share read, from `system.processes`, by the identifier of the statement; nothing for an account that may not read it.
- **Catalog** (`catalog.rs`): the database `system`; the engine, the TTL and the constraints of a table are read in the text of its definition (`server_text.rs`).
- **Errors** (`failure.rs`, `http.rs`): the code of ClickHouse and its name (`60 UNKNOWN_TABLE`), read in the header, else in the text of the exception. Only a syntax error gives a position, counted in bytes in its message, which Prisme turns into that of the editor.
- **TLS**: a port of its own (`ServerRules::tls_port`), hence no `prefer` mode; the default port of the form follows the mode. The URL `clickhouse://` reads `secure` and `s` (decision 33).

Dialect (`crates/dialects/src/clickhouse/`):

- **Lexical rules**: comments by `--`, `#`, `#!` and `//`, block comments that nest, backslash escapes in the strings; a name without quotes holds ASCII letters only (`LexicalRules::unicode_names`, false for ClickHouse alone).
- **Reading**: Prisme reads every statement itself (`statements.rs`, `query.rs`), `sqlparser` serving its tokens and the beautifier only (decision 23), so a syntax error inside a query is told by the server when it runs. The forms of the statements are in `tests/fixtures/clickhouse/commands.sql`, the keywords of the servers in `keywords.tsv`.
- **Default limit**: before `SETTINGS`, apart from `LIMIT BY`; none for a set operation, whose reading stops after the extra row (decision 24).
- **Writes** (`classify.rs`): decisions 11 and 25. `FORMAT`, `INTO OUTFILE` and `FROM INFILE` are refused (`Need::Output`, decision 22).

Interface, besides the capabilities (`web/src/api/flavors.ts`, `FLAVORS.clickhouse`):

- **What ClickHouse lacks or adds** goes through neutral capabilities: `transactions`, `foreign_keys` and `triggers` false, `server_kinds` (the functions, shown on the server), `case_sensitive_types` (the types shown as the engine writes them). The folders of the projections and of the storage show when the details of a table hold them.
- **CTE of a result** (`web/src/components/result/cte.ts`): `SELECT * FROM VALUES (...)`, as 25.3 reads no `VALUES` statement in a CTE; each value cast from its text to the type of its column, those of another engine to types that are not `Nullable`, which would turn a value out of range into NULL without an error (`docs/reference/SQL-COMPARISON.md`, section 9, "CTE of a result").
- **Operations on an index** (`indexOperations.ts`): `ALTER TABLE ... ADD INDEX`, `MATERIALIZE INDEX` and `DROP INDEX`.
- **Badge**: yellow on black (`--badge-clickhouse`, `--badge-clickhouse-bg`).

ClickHouse Cloud is not tested: the development servers and the CI run ClickHouse in Docker only.
