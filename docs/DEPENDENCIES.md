# Dependencies

This document lists the dependencies of Prisme: those of the crates of the workspace (`crates/*/Cargo.toml`) and those of the interface (`web/package.json`). Each dependency has its entry, with its role in Prisme and, as far as they apply, its features, the options it was chosen over, its constraint of version and what to check on an upgrade. A dependency that enters a manifest gets its entry in the same change; a dependency that leaves the manifests moves to `docs/DROPPED-DEPENDENCIES.md`, in the same change.

The benchmarks (`bench/*`) have manifests of their own, outside this inventory: each one is described in `docs/DEVELOPER.md`, section "Benchmarks".

Related records, in `docs/DEVELOPER.md`: the dependencies kept at an older version after a failed upgrade ("Held-back dependencies"), the security advisories that no update fixes ("Known advisories"), and the code that makes up for a bug or a missing capability of a dependency ("Workarounds", "Lengths in pixels").

## Form of an entry

An entry is a heading of the third level that names the dependency, or the dependencies that go together (`tracing`, `tracing-subscriber`). Its first line gives the link to its official repository, then, for a crate, the stage of `docs/V1.md` where it entered (section 4) and its closest equivalent in the PHP world. Its text says what Prisme does with it, then, in a list, as far as they apply:

- **Features**: the features turned on or off, and why;
- **Chosen over**: the options set aside, with the decision or the measure that set them aside;
- **Version**: why its version is constrained (see "Pinned versions"), and what an upgrade checks.

The versions themselves are those of the manifests and of the lock files (`Cargo.lock`, `web/package-lock.json`): an entry only names a version when it is constrained.

## Pinned versions

Most dependencies accept any compatible version (`^` in `web/package.json`, the default in `Cargo.toml`). The ones below are fixed on purpose, to an exact version or to a minor version (`~`). They are not left behind: the update of the dependencies before each release moves them too, deliberately, under all the checks (see `docs/DEVELOPER.md`, section "Held-back dependencies").

| Dependency | Constraint | Reason |
|---|---|---|
| Rust (`rust-toolchain.toml`) | `1.99.1` | Every machine and the CI build with the same compiler, `clippy` and `rustfmt`: each Rust version brings new `clippy` lints, which would otherwise break the "no warning" rule on one machine and not on another. |
| `sqlparser` | `=0.64.0` | `crates/dialects/src/mysql/parser.rs` takes over methods of `MySqlDialect` written for this version, to parse the compound time units of MySQL and MariaDB (`YEAR_MONTH`...). An upgrade compares them first (see its module comment and the entry of `sqlparser`). |
| `postgres-protocol` | `=0.6.13` | Pinned with the plan of the connector (`docs/ROADMAP-POSTGRESQL.md`, decision 3), reviewed with each version: the client of Prisme writes and reads every message of the protocol through it, and computes the authentications with it. An upgrade runs the tests of the connector and the contract suite on `postgresql-oldest` and `postgresql-latest`. |
| `duckdb-neo` | `=0.20001.0` | In beta: its interface can change with any version. Its version follows that of DuckDB (0.20001.0 ships DuckDB 2.0.1), which Prisme reviews as a whole, its behaviours measured again (`docs/SQL-COMPARISON.md`, section 7). |
| `prettier` | `3.10.2` | Exact version, as Prettier recommends: a new version, even a patch, can format differently, and the CI checks the formatting. |
| `typescript` | `~6.0.0` | TypeScript does not follow semantic versioning: a minor version can add type errors. `typescript-eslint` also requires a version below 6.1. |
| `oxlint`, `eslint-plugin-oxlint` | `~1.97.0` | Both are released together and must keep the same version: the plugin turns off in ESLint the rules that Oxlint checks. A minor version adds rules. |
| `eslint-plugin-vue` | `~10.13.0` | A minor version can report more errors (new rules, rule fixes, as ESLint's versioning policy allows). |
| `@types/node` | `^24` | The types follow Node 24, the version of the TypeScript configuration (`@tsconfig/node24`) and of `engines` (`web/package.json`): the types of Node 26 would offer APIs that Node 24 lacks. |

The constraints with `~` and the exact Prettier version come from the Vue project template (`create-vue`).

## Rust: web server

### `tokio`

[Repository](https://github.com/tokio-rs/tokio) · stage 1 · PHP: ReactPHP or Swoole event loop

Asynchronous runtime: runs thousands of tasks (HTTP requests, notebook sessions, streaming reads) on a few threads. Everything else relies on it.

- **Features**: `fs` and `io-util`, the files of the exports, and the copies of the web files in the cache of the locations, written and read without blocking a thread of the runtime; `net`, the sockets of the PostgreSQL connector.

### `axum`

[Repository](https://github.com/tokio-rs/axum) · stage 1 · PHP: Laravel router and controllers

Web framework: routes, parameter extraction, JSON responses, WebSocket. Maintained by the `tokio` team. In the tests of `prisme-connectors`, the local web server of the web files (`ETag`, redirects, missing file).

- **Features**: `ws`, the WebSockets of the query sessions.

### `axum-extra`

[Repository](https://github.com/tokio-rs/axum/tree/main/axum-extra) · stage 2 · PHP: `$request->query('action')` on `?action[]=run&action[]=run_all`

Extractors that `axum` leaves out. Its `Query` reads a repeated key into a list (`?action=run&action=run_all`), which the `Query` of `axum` refuses. Every route that reads a query string uses it. Maintained by the `axum` team.

- **Features**: `query` only.

### `serde`

[Repository](https://github.com/serde-rs/serde) · stage 1 · PHP: `json_encode()`, Laravel API Resources

Serialisation: automatic conversion between Rust structures and JSON, through `#[derive(Serialize, Deserialize)]`.

### `serde_json`

[Repository](https://github.com/serde-rs/json) · stage 1 · PHP: `json_encode()`, `json_decode()`

JSON format of `serde`: messages of the API and of the WebSocket, results of the editors and details of the errors kept as JSON in the internal database, and, in the tests of `prisme-connectors`, the reference files of the exports (`tests/fixtures/export/`). In the connectors, the records of the copies of the web files in the cache (`crates/connectors/src/location/http.rs`).

### `yaml_serde`

[Repository](https://github.com/yaml/yaml-serde) · stage 3 · PHP: `Symfony\Component\Yaml`

Reading YAML files with `serde`: the keywords of each dialect (`crates/dialects/keywords/*.yaml`), embedded in the executable.

- **Chosen over**: `serde_yaml`, abandoned; `yaml_serde` is its continuation, maintained by the YAML Organization.

### `futures-util`

[Repository](https://github.com/rust-lang/futures-rs) · stage 2 · PHP: generators (`yield`) and streamed responses (Symfony `StreamedResponse`)

Tools for asynchronous streams: builds the streamed response of the navigator's catalog (one JSON line sent as soon as it is ready), and reads WebSockets in the tests. In the connectors, the boxed futures of the contracts (`crates/connectors/src/api.rs`), behind `dyn`.

### `tokio-util`

[Repository](https://github.com/tokio-rs/tokio/tree/master/tokio-util) · stage 4 · PHP: `fpassthru()`, `readfile()`

Tools of the `tokio` team. `ReaderStream` sends a file in the body of a response as it is read, without loading it in memory (download of an export, `exports.rs`). Also provides `CancellationToken`, a shared signal that cleanly stops a task.

- **Features**: `io`, for `ReaderStream`.

### `rust-embed`

[Repository](https://pyrossh.dev/repos/rust-embed) · stage 2 · PHP: `public/` folder served by Apache or nginx, but inside the program

Embeds `web/dist` (HTML, JS, CSS compiled by Vite) in the executable, to deliver a single file (`web_assets.rs`). In development, it reads the files from disk, without recompiling.

- **Features**: `mime-guess`, the type of each file from its extension.

### `ts-rs`

[Repository](https://github.com/Aleph-Alpha/ts-rs) · stage 2 · PHP: shared DTOs, checked at compile time

Generates the TypeScript types from the Rust structures exchanged with the interface, through `#[derive(TS)]`. A field renamed on the Rust side becomes a `vue-tsc` error on the Vue side.

- **Features**: `format` in the tests only (`dev-dependencies`), which write the files: they are indented by `dprint-plugin-typescript`, a TypeScript formatter written in Rust, absent from the executable. `no-serde-warnings` in `prisme-server`: an `alias` of `serde`, which reads a former saved form, changes no generated type.

### `clap`

[Repository](https://github.com/clap-rs/clap) · stage 1 · PHP: Symfony Console

Command-line arguments (`prisme --listen 127.0.0.1:10000 --data-dir ...`), with generated help.

- **Features**: `derive`; `wrap_help`, the help wrapped to the terminal, 120 columns at most.

### `dirs`

[Repository](https://codeberg.org/dirs/dirs-rs) · stage 1 · PHP: `getenv('APPDATA')`

Gives the user's data folder depending on the system (`%APPDATA%` on Windows, `~/.local/share` on Linux).

## Rust: database access

### `mysql_async`

[Repository](https://github.com/blackbeam/mysql_async) · stage 1 · PHP: `mysqli` in unbuffered mode

MySQL and MariaDB driver, asynchronous, row-by-row reads. TLS by rustls, with the authorities of `webpki-roots` or those of the connection: nothing to install on the system. Two defects measured over TLS: the attributes of the connection do not reach the server, and `verify-ca` checks the name too (`docs/upstream/`).

- **Features**: no default feature but `default-rustls`, with the provider `aws-lc-rs` that `reqwest` builds already.

### `postgres-protocol`

[Repository](https://github.com/rust-postgres/rust-postgres/tree/master/postgres-protocol) · stage 5 · PHP: `pgsql`

Messages of the protocol of PostgreSQL, written and read, and its authentications (md5, SCRAM-SHA-256 with its channel binding), under the client of Prisme (`crates/connectors/src/postgresql/wire.rs`): each statement in one round trip of the extended protocol, its values as the text of the server, the types and origins of its columns, the transaction state of each `ReadyForQuery` (`docs/ROADMAP-POSTGRESQL.md`, decision 3).

- **Chosen over**: `tokio-postgres`, which fails on the bytes that are not UTF-8 and does not tell the transaction state (measured at step 0 of `docs/ROADMAP-POSTGRESQL.md`, `docs/SQL-COMPARISON.md`, section 8).
- **Version**: pinned (see "Pinned versions").

### `fallible-iterator`

[Repository](https://github.com/sfackler/rust-fallible-iterator) · stage 5 · PHP: iterators

Iterators of the fields of the messages of `postgres-protocol`.

- **Version**: the one `postgres-protocol` uses, whose iterators it implements.

### `bytes`

[Repository](https://github.com/tokio-rs/bytes) · stage 5 · PHP: strings of bytes

Buffers of the messages of the protocol of PostgreSQL, the type `postgres-protocol` writes and reads.

### `tokio-rustls`

[Repository](https://github.com/rustls/tokio-rustls) · stage 5 · PHP: `stream_socket_enable_crypto()`

TLS of rustls over the sockets of `tokio`, for the connections to PostgreSQL (`postgresql/tls.rs`).

- **Features**: no default feature: the provider is that of `rustls`.

### `webpki-roots`

[Repository](https://github.com/rustls/webpki-roots) · stage 5 · PHP: `openssl.cafile`

Certificates of authority known to Prisme (those of Mozilla), for a PostgreSQL connection that gives none, the same as `mysql_async`.

### `rusqlite`

[Repository](https://github.com/rusqlite/rusqlite) · stage 1 · PHP: `SQLite3`, `pdo_sqlite`

SQLite driver, synchronous, run in dedicated blocking tasks. Serves Prisme's internal database and SQLite as a source (`crates/connectors`, each connection on a thread of its own). In the beautifier's tests, checks that a beautified query returns the same rows as the original.

- **Features**: `bundled`, the library compiled in. In `prisme-connectors`: `column_decltype` and `column_metadata`, the declared types and the origins of the columns of a result; `backup`, the copy of a database into a file; `vtab`, the module `csv` of the connector, which reads CSV files; `hooks`, the authorizer that checks the files a connection with allowed folders attaches.
- **Version**: one version for every crate, as they share a single `libsqlite3-sys` (see `docs/DEVELOPER.md`, section "Held-back dependencies").

### `csv`

[Repository](https://github.com/BurntSushi/rust-csv) · stage 1 · PHP: `fgetcsv()`

Reader of the CSV files of the module `csv` of SQLite (`crates/connectors/src/sqlite/csv_table.rs`, adapted from the module `csvtab` of `rusqlite`): quotes, delimiters, a UTF-8 BOM skipped.

### `rusqlite_migration`

[Repository](https://github.com/cljoly/rusqlite_migration) · stage 1 · PHP: Laravel migrations

Versioned migrations of the internal database.

### `duckdb-neo`

[Repository](https://github.com/duckdb/duckdb-rs/tree/main/crates/duckdb-neo) · stage 6 · PHP: DuckDB extension

DuckDB driver, synchronous, embedded engine, through the C interface v2 of DuckDB 2.0: results read as data chunks, statements run step by step, errors typed by their code (`crates/connectors`). Behind the Cargo feature `duckdb`, on by default, as it compiles the whole of DuckDB (about half an hour the first time): `--no-default-features` builds without it.

- **Features**: no default feature, with `bundled-json`, `bundled-parquet` and `bundled-icu`.
- **Chosen over**: `duckdb`, whose public interface reaches neither the data chunks nor the steps (`docs/ROADMAP-DUCKDB.md`, decision 38, `docs/DROPPED-DEPENDENCIES.md`).
- **Version**: pinned, in beta (see "Pinned versions").

### `reqwest`

[Repository](https://github.com/seanmonstar/reqwest) · stage 5 · PHP: Guzzle, `file_get_contents()` on a URL

HTTP client of the web locations (`http`, `https`) of the databases held in files: the state of a remote file (`HEAD`), its download into the cache, revalidated by `If-None-Match` / `If-Modified-Since`, with the timeouts, the largest size and the redirects of the preferences (`crates/connectors/src/location/http.rs`).

- **Features**: no default feature but `rustls`: TLS in Rust, certificates checked against the store of the system (`rustls-platform-verifier`), nothing to install for the single executable.

### `url`

[Repository](https://github.com/servo/rust-url) · stage 5 · PHP: `parse_url()`

Reads the URLs of the locations typed (`file:///D:/data/v.db`, `https://...`): their protocol, their host, an account to refuse, the path of a `file:` URL on the system (`crates/connectors/src/location.rs`).

### `sha2`

[Repository](https://github.com/RustCrypto/hashes) · stage 5 · PHP: `hash('sha256', $url)`

SHA-256 digest of the URL of a web location, which names its copy in the cache, the same from one version of Prisme to the next; and the hash of the certificate of a PostgreSQL server for the channel binding of SCRAM (SHA-256, 384 or 512, after its signature).

### `httpdate`

[Repository](https://github.com/pyfisch/httpdate) · stage 5 · PHP: `strtotime()` on an HTTP date

Reads the dates of the web servers (`Last-Modified`, RFC 9110 format), shown in ISO 8601 by the check of a location.

### `sqlparser`

[Repository](https://github.com/apache/datafusion-sqlparser-rs) (`sqlparser-rs`) · stage 1 · PHP: no common equivalent (`phpmyadmin/sql-parser` partly)

Multi-dialect SQL parser: text to AST, visitor, AST to text. Basis of the default limit, the write switches, the beautifier and the translation. The MySQL and MariaDB statements that `sqlparser` does not parse at all (stored routines, events, operations of `ALTER TABLE` on an existing index) are parsed by Prisme with the primitives of `sqlparser` (`crates/dialects/src/mysql/statements.rs`), so that the write switches can tell them apart; every gap of `sqlparser` is listed in `docs/DEVELOPER.md`, section "Workarounds".

- **Features**: `visitor`, the walk of the whole AST (subqueries included), used by the beautifier to find aliases and by the analysis of queries to find the position of each identifier.
- **Version**: pinned (see "Pinned versions"). `sqlparser` does not know the compound time units of MySQL and MariaDB (`YEAR_MONTH`, `DAY_HOUR`...), so Prisme parses with its own dialect (`crates/dialects/src/mysql/parser.rs`). It wraps `MySqlDialect`, delegates the methods it overrides, and parses `EXTRACT` and `INTERVAL` with these units. On an upgrade, compare these methods, or drop the dialect if `sqlparser` knows the units (reported in [issue 2693](https://github.com/apache/datafusion-sqlparser-rs/issues/2693)).

## Rust: security

### `aes-gcm`

[Repository](https://github.com/RustCrypto/AEADs) · stage 1 · PHP: `openssl_encrypt()`, Laravel `Crypt`

Reversible, authenticated encryption of connection secrets (AES-256-GCM).

### `rustls`

[Repository](https://github.com/rustls/rustls) · stage 5 · PHP: `openssl_x509_read()`

TLS in Rust, already built for `reqwest` and `mysql_async`. The connectors read with it the certificates of authority of a server connection (PEM text) and tell a certificate refused from another failure of the network (`crates/connectors/src/tls.rs`); the PostgreSQL connector makes its TLS with it (`postgresql/tls.rs`).

- **Features**: no default feature, with `aws_lc_rs` (the provider of `reqwest`), `std` and `tls12`.

### `secrecy`

[Repository](https://github.com/iqlusioninc/crates/tree/main/secrecy) · stage 1 · PHP: `#[\SensitiveParameter]`

Wraps secrets in memory: they never appear in a `Debug` nor in a log, and are wiped from memory at the end of their use (through `zeroize`). Applies the "no credentials in clear" rule.

- **Features**: `serde` in `prisme-server`: the password of a connection read from the body of a request.

### `base64`

[Repository](https://github.com/marshallpierce/rust-base64) · stage 1 · PHP: `base64_encode()`

Text encoding of the master key in its file.

## Rust: logs and errors

### `tracing`, `tracing-subscriber`

[Repository](https://github.com/tokio-rs/tracing) · stage 1 · PHP: Monolog

Structured logs, with context (session, query). The connectors trace each statement they send (`sql_log`); the server gathers these events for the history of the queries of the console (`console.rs`).

- **Features**: `env-filter` of `tracing-subscriber`, the level of the logs read from `RUST_LOG`.

### `thiserror`

[Repository](https://github.com/dtolnay/thiserror) · stage 1 · PHP: exception classes

Typed, named errors in the workspace crates (`ConnectionError::AuthFailed`, etc.).

### `anyhow`

[Repository](https://github.com/dtolnay/anyhow) · stage 1 · PHP: generic `\Exception`

Generic errors in the executable (`server`), where errors are only passed up and displayed.

## Rust: Pivoteur

### `hashbrown`

[Repository](https://github.com/rust-lang/hashbrown) · stage Pivoteur · PHP: no equivalent, a PHP array keeps its keys

Hash table under the one of the standard library, used for its `HashTable`: a table of codes whose keys stay elsewhere, compared through the codes. The dictionaries of the store keep the index of their texts from one block of rows to the next without copying a text (`crates/store/src/dictionary.rs`).

- **Features**: no default feature.

## Rust: tests

### `tempfile`

[Repository](https://github.com/Stebalien/tempfile) · stage 1 · PHP: `sys_get_temp_dir()`, `tempnam()`

Temporary folders and files for the tests, deleted automatically at the end.

### `tower`

[Repository](https://github.com/tower-rs/tower) · stage 1 · PHP: Laravel HTTP tests (`$this->postJson()`)

Sends HTTP requests to the in-memory `axum` application in the tests (`oneshot`), without opening a port.

- **Features**: `util`, for `oneshot`.

### `tokio-tungstenite`

[Repository](https://github.com/snapview/tokio-tungstenite) · stage 1 · PHP: Ratchet / Pawl WebSocket client

WebSocket client for the query session tests: connection, sending and reading messages.

## Planned

The crates decided for a later stage, listed until they enter a `Cargo.toml`, where they get their entry.

| Crate | Role | PHP equivalent | Stage |
|---|---|---|---|
| [`argon2`](https://github.com/RustCrypto/password-hashes) | Irreversible hashing of users' passwords (server mode). | `password_hash()` with `PASSWORD_ARGON2ID` | server |

## Tools shipped with Rust

| Tool | Role | PHP equivalent |
|---|---|---|
| [`cargo`](https://github.com/rust-lang/cargo) | Dependency management, build, run, tests. | Composer + `php artisan` |
| `cargo test` | Unit tests (in each file) and integration tests (`tests/` folder). | PHPUnit / Pest |
| [`cargo clippy`](https://github.com/rust-lang/rust-clippy) | Static analysis, detects errors and dubious constructs. | PHPStan |
| [`cargo fmt`](https://github.com/rust-lang/rustfmt) | Automatic code formatting. | PHP-CS-Fixer / Pint |
