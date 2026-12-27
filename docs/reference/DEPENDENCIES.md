# Dependencies

This document lists the dependencies of Prisme: those of the crates of the workspace (`crates/*/Cargo.toml`), those of the interface (`web/package.json`) and those of its charting library, Abscisse (`packages/abscisse/package.json`). Each dependency has its entry, with its role in Prisme and, as far as they apply, its features, the options it was chosen over, its constraint of version and what to check on an upgrade. A dependency that enters a manifest gets its entry in the same change; a dependency that leaves the manifests moves to `docs/reference/DROPPED-DEPENDENCIES.md`, in the same change.

The benchmarks (`bench/*`) have manifests of their own, outside this inventory: each one is described in `docs/guides/DEVELOPER.md`, section "Benchmarks".

Related records, in `docs/guides/DEVELOPER.md`: the dependencies kept at an older version after a failed upgrade ("Held-back dependencies"), the security advisories that no update fixes ("Known advisories"), and the code that makes up for a bug or a missing capability of a dependency ("Workarounds", "Lengths in pixels").

## Form of an entry

An entry is a heading of the third level that names the dependency, or the dependencies that go together (`tracing`, `tracing-subscriber`). Its first line gives the link to its official repository, then, for a crate, the stage of `docs/roadmaps/V1.md` where it entered (section 4). Its text says what Prisme does with it, then, in a list, as far as they apply:

- **Features**: the features turned on or off, and why;
- **Chosen over**: the options set aside, with the decision or the measure that set them aside;
- **Version**: why its version is constrained (see "Pinned versions"), and what an upgrade checks.

`crates/server/tests/integration/dependencies.rs` checks this inventory against the manifests: a dependency without its entry, an entry without its dependency, or a constraint fixed on purpose that differs from the table "Pinned versions" fails `cargo test`.

The versions themselves are those of the manifests and of the lock files (`Cargo.lock`, `web/package-lock.json`, `packages/abscisse/package-lock.json`): an entry only names a version when it is constrained.

## Pinned versions

Most dependencies accept any compatible version (`^` in a `package.json`, the default in `Cargo.toml`). The ones below are fixed on purpose, to an exact version or to a minor version (`~`). They are not left behind: the update of the dependencies before each release moves them too, deliberately, under all the checks (see `docs/guides/DEVELOPER.md`, section "Held-back dependencies").

| Dependency | Constraint | Reason |
|---|---|---|
| Rust (`rust-toolchain.toml`) | `1.100.1` | Every machine and the CI build with the same compiler, `clippy` and `rustfmt`: each Rust version brings new `clippy` lints, which would otherwise break the "no warning" rule on one machine and not on another. |
| `sqlparser` | `=0.64.0` | `crates/dialects/src/mysql/parser.rs` takes over methods of `MySqlDialect` written for this version, to parse the compound time units of MySQL and MariaDB (`YEAR_MONTH`...). An upgrade compares them first (see its module comment and the entry of `sqlparser`). |
| `duckdb-neo` | `=0.20001.0` | In beta: its interface can change with any version. Its version follows that of DuckDB (0.20001.0 ships DuckDB 2.0.1), which Prisme reviews as a whole, its behaviours measured again (`docs/reference/SQL-COMPARISON.md`, section 7). At each new version, check whether `ON DELETE CASCADE` is supported, which the move of the internal database waits for (`docs/ideas/INTERNAL-DATABASE.md`, section 6). |
| `prettier` | `3.10.3` | Exact version, as Prettier recommends: a new version, even a patch, can format differently, and the CI checks the formatting. |
| `typescript` | `~6.0.0` | TypeScript does not follow semantic versioning: a minor version can add type errors. `typescript-eslint` also requires a version below 6.1. |
| `oxlint`, `eslint-plugin-oxlint` | `~1.99.0` | Both are released together and must keep the same version: the plugin turns off in ESLint the rules that Oxlint checks. A minor version adds rules. |
| `eslint-plugin-vue` | `~10.14.0` | A minor version can report more errors (new rules, rule fixes, as ESLint's versioning policy allows). |
| `@types/node` | `^24` | The types follow Node 24, the version of the TypeScript configuration (`@tsconfig/node24`) and of `engines` (`web/package.json`): the types of Node 26 would offer APIs that Node 24 lacks. |

The constraints with `~` and the exact Prettier version come from the Vue project template (`create-vue`).

## Rust: web server

### `tokio`

[Repository](https://github.com/tokio-rs/tokio) · stage 1

Asynchronous runtime: runs thousands of tasks (HTTP requests, notebook sessions, streaming reads) on a few threads. Everything else relies on it.

- **Features**: `fs` and `io-util`, the files of the exports, and the copies of the web files in the cache of the locations, written and read without blocking a thread of the runtime; `net`, the sockets of the PostgreSQL connector.

### `axum`

[Repository](https://github.com/tokio-rs/axum) · stage 1

Web framework: routes, parameter extraction, JSON responses, WebSocket. Maintained by the `tokio` team. In the tests of `prisme-connectors`, the local web server of the web files (`ETag`, redirects, missing file).

- **Features**: `ws`, the WebSockets of the query sessions.

### `axum-extra`

[Repository](https://github.com/tokio-rs/axum/tree/main/axum-extra) · stage 2

Extractors that `axum` leaves out. Its `Query` reads a repeated key into a list (`?action=run&action=run_all`), which the `Query` of `axum` refuses. Every route that reads a query string uses it. Maintained by the `axum` team.

- **Features**: `query` only.

### `serde`

[Repository](https://github.com/serde-rs/serde) · stage 1

Serialisation: automatic conversion between Rust structures and JSON, through `#[derive(Serialize, Deserialize)]`.

### `serde_json`

[Repository](https://github.com/serde-rs/json) · stage 1

JSON format of `serde`: messages of the API and of the WebSocket, results of the editors and details of the errors kept as JSON in the internal database, and, in the tests of `prisme-connectors`, the reference files of the exports (`tests/fixtures/export/`). In the connectors, the records of the copies of the web files in the cache (`crates/connectors/src/location/http.rs`).

### `yaml_serde`

[Repository](https://github.com/yaml/yaml-serde) · stage 3

Reading YAML files with `serde`: the keywords of each dialect (`crates/dialects/keywords/*.yaml`), embedded in the executable.

- **Chosen over**: `serde_yaml`, abandoned; `yaml_serde` is its continuation, maintained by the YAML Organization.

### `futures-util`

[Repository](https://github.com/rust-lang/futures-rs) · stage 2

Tools for asynchronous streams: builds the streamed response of the navigator's catalog (one JSON line sent as soon as it is ready), and reads WebSockets in the tests. In the connectors, the boxed futures of the contracts (`crates/connectors/src/api.rs`), behind `dyn`.

### `tokio-util`

[Repository](https://github.com/tokio-rs/tokio/tree/master/tokio-util) · stage 4

Tools of the `tokio` team. `ReaderStream` sends a file in the body of a response as it is read, without loading it in memory (download of an export, `exports.rs`). Also provides `CancellationToken`, a shared signal that cleanly stops a task.

- **Features**: `io`, for `ReaderStream`.

### `rust-embed`

[Repository](https://pyrossh.dev/repos/rust-embed) · stage 2

Embeds `web/dist` (HTML, JS, CSS compiled by Vite) in the executable, to deliver a single file (`web_assets.rs`). In development, it reads the files from disk, without recompiling.

- **Features**: `mime-guess`, the type of each file from its extension.

### `ts-rs`

[Repository](https://github.com/Aleph-Alpha/ts-rs) · stage 2

Generates the TypeScript types from the Rust structures exchanged with the interface, through `#[derive(TS)]`. A field renamed on the Rust side becomes a `vue-tsc` error on the Vue side.

- **Features**: `format` in the tests only (`dev-dependencies`), which write the files: they are indented by `dprint-plugin-typescript`, a TypeScript formatter written in Rust, absent from the executable. `no-serde-warnings` in `prisme-server`: an `alias` of `serde`, which reads a former saved form, changes no generated type.

### `clap`

[Repository](https://github.com/clap-rs/clap) · stage 1

Command-line arguments (`prisme --listen 127.0.0.1:10000 --data-dir ...`), with generated help.

- **Features**: `derive`; `wrap_help`, the help wrapped to the terminal, 120 columns at most.

### `dirs`

[Repository](https://codeberg.org/dirs/dirs-rs) · stage 1

Gives the user's data folder depending on the system (`%APPDATA%` on Windows, `~/.local/share` on Linux).

## Rust: database access

### `mysql_async`

[Repository](https://github.com/blackbeam/mysql_async) · stage 1

MySQL and MariaDB driver, asynchronous, row-by-row reads. TLS by rustls, with the authorities of `webpki-roots` or those of the connection: nothing to install on the system. Two defects measured over TLS: the attributes of the connection do not reach the server, and `verify-ca` checks the name too (`docs/upstream/`).

- **Features**: no default feature but `default-rustls`, with the provider `aws-lc-rs` that `reqwest` builds already.

### `postgres-protocol`

[Repository](https://github.com/rust-postgres/rust-postgres/tree/master/postgres-protocol) · stage 5

Messages of the protocol of PostgreSQL, written and read, and its authentications (md5, SCRAM-SHA-256 with its channel binding), under the client of Prisme (`crates/connectors/src/postgresql/wire.rs`): each statement in one round trip of the extended protocol, its values as the text of the server, the types and origins of its columns, the transaction state of each `ReadyForQuery` (`docs/roadmaps/POSTGRESQL.md`, decision 3).

- **Chosen over**: `tokio-postgres`, which fails on the bytes that are not UTF-8 and does not tell the transaction state (measured at step 0 of `docs/roadmaps/POSTGRESQL.md`, `docs/reference/SQL-COMPARISON.md`, section 8).

### `fallible-iterator`

[Repository](https://github.com/sfackler/rust-fallible-iterator) · stage 5

Iterators of the fields of the messages of `postgres-protocol`.

- **Version**: the one `postgres-protocol` uses, whose iterators it implements.

### `bytes`

[Repository](https://github.com/tokio-rs/bytes) · stage 5

Buffers of the messages of the protocol of PostgreSQL, the type `postgres-protocol` writes and reads.

### `tokio-rustls`

[Repository](https://github.com/rustls/tokio-rustls) · stage 5

TLS of rustls over the sockets of `tokio`, for the connections to PostgreSQL (`postgresql/tls.rs`).

- **Features**: no default feature: the provider is that of `rustls`.

### `webpki-roots`

[Repository](https://github.com/rustls/webpki-roots) · stage 5

Certificates of authority known to Prisme (those of Mozilla), for a PostgreSQL connection that gives none, the same as `mysql_async`.

### `rusqlite`

[Repository](https://github.com/rusqlite/rusqlite) · stage 1

SQLite driver, synchronous, run in dedicated blocking tasks. Serves Prisme's internal database and SQLite as a source (`crates/connectors`, each connection on a thread of its own). In the beautifier's tests, checks that a beautified query returns the same rows as the original.

- **Features**: `bundled`, the library compiled in. In `prisme-connectors`: `column_decltype` and `column_metadata`, the declared types and the origins of the columns of a result; `backup`, the copy of a database into a file; `vtab`, the module `csv` of the connector, which reads CSV files; `hooks`, the authorizer that checks the files a connection with allowed folders attaches.
- **Version**: one version for every crate, as they share a single `libsqlite3-sys` (see `docs/guides/DEVELOPER.md`, section "Held-back dependencies").

### `csv`

[Repository](https://github.com/BurntSushi/rust-csv) · stage 1

Reader of the CSV files of the module `csv` of SQLite (`crates/connectors/src/sqlite/csv_table.rs`, adapted from the module `csvtab` of `rusqlite`): quotes, delimiters, a UTF-8 BOM skipped.

### `rusqlite_migration`

[Repository](https://github.com/cljoly/rusqlite_migration) · stage 1

Versioned migrations of the internal database.

### `duckdb-neo`

[Repository](https://github.com/duckdb/duckdb-rs/tree/main/crates/duckdb-neo) · stage 6

DuckDB driver, synchronous, embedded engine, through the C interface v2 of DuckDB 2.0: results read as data chunks, statements run step by step, errors typed by their code (`crates/connectors`). Behind the Cargo feature `duckdb`, on by default, as it compiles the whole of DuckDB (about half an hour the first time): `--no-default-features` builds without it.

- **Features**: no default feature, with `bundled-json`, `bundled-parquet` and `bundled-icu`.
- **Chosen over**: `duckdb`, whose public interface reaches neither the data chunks nor the steps (`docs/roadmaps/DUCKDB.md`, decision 38, `docs/reference/DROPPED-DEPENDENCIES.md`).
- **Version**: pinned, in beta (see "Pinned versions").

### `reqwest`

[Repository](https://github.com/seanmonstar/reqwest) · stage 5

HTTP client of the web locations (`http`, `https`) of the databases held in files: the state of a remote file (`HEAD`), its download into the cache, revalidated by `If-None-Match` / `If-Modified-Since`, with the timeouts, the largest size and the redirects of the preferences (`crates/connectors/src/location/http.rs`).

It also reads the releases of Prisme on the API of GitHub, for the update from the interface (`crates/server/src/updater/github.rs`, `docs/roadmaps/UPDATE.md`), and will download the new executable.

The ClickHouse connector sends its statements with it, over HTTP or HTTPS, the TLS set by the mode of the connection (`crates/connectors/src/clickhouse/http.rs`, `tls_backend_preconfigured`).

- **Features**: no default feature but `rustls`: TLS in Rust, certificates checked against the store of the system (`rustls-platform-verifier`), nothing to install for the single executable.

### `markdown`

[Repository](https://github.com/wooorm/markdown-rs) · update of Prisme

Renders as HTML the release notes of an update and the changelog embedded in the executable (`crates/server/src/updater/notes.rs`, `docs/roadmaps/UPDATE.md`, decision 9): CommonMark, on the server, so that the interface receives HTML ready to show in one place, the component `ReleaseNotes.vue`.

- **Features**: none (`json`, `log` and `serde` are for tooling). Options by default, which are the safe ones: the raw HTML of a text is escaped (`allow_dangerous_html` off) and a link of a dangerous protocol, `javascript:`, loses its target (`allow_dangerous_protocol` off). Tests check a `<script>`, an `<img onerror>` and a `javascript:` link.
- **Chosen over**: `pulldown-cmark`, which lets raw HTML through and would need `ammonia` to clean it; `comrak`, heavier, for the extensions of GitHub Flavored Markdown that the changelog does not use; `micromark` and a converter of the interface, which would have put the rendering on the page's side, outside `cargo test`.

### `sha2`

[Repository](https://github.com/RustCrypto/hashes) · update of Prisme

SHA-256 of the executable downloaded for an update, computed as the file arrives and compared with the digest the release lists in `SHA256SUMS` (`crates/server/src/updater/download.rs`, `docs/roadmaps/UPDATE.md`, decision 4).

- **Features**: the default ones.
- **Chosen over**: `ring` and `aws-lc-rs`, already built for TLS but without a hash of a stream that reads as a plain function; `sha2` is of the RustCrypto family that `aes-gcm` and `argon2` belong to.

### `percent-encoding`

[Repository](https://github.com/servo/rust-url/tree/main/percent_encoding) · stage 5

Decodes the parts of a connection URL (`%40` in a password, `%C3%B4` in the name of a database), which `url` keeps encoded (`crates/connectors/src/connection_url.rs`). Of the repository of `url`, which builds it already.

### `url`

[Repository](https://github.com/servo/rust-url) · stage 5

Reads the URLs of the locations typed (`file:///D:/data/v.db`, `https://...`): their protocol, their host, an account to refuse, the path of a `file:` URL on the system (`crates/connectors/src/location.rs`); and the connection URLs of the servers (`postgresql://`, `mysql://`, `crates/connectors/src/connection_url.rs`).

### `sha2`

[Repository](https://github.com/RustCrypto/hashes) · stage 5

SHA-256 digest of the URL of a web location, which names its copy in the cache, the same from one version of Prisme to the next; and the hash of the certificate of a PostgreSQL server for the channel binding of SCRAM (SHA-256, 384 or 512, after its signature).

### `httpdate`

[Repository](https://github.com/pyfisch/httpdate) · stage 5

Reads the dates of the web servers (`Last-Modified`, RFC 9110 format), shown in ISO 8601 by the check of a location.

### `sqlparser`

[Repository](https://github.com/apache/datafusion-sqlparser-rs) (`sqlparser-rs`) · stage 1

Multi-dialect SQL parser: text to AST, visitor, AST to text. Basis of the default limit, the write switches, the beautifier and the translation. The MySQL and MariaDB statements that `sqlparser` does not parse at all (stored routines, events, operations of `ALTER TABLE` on an existing index) are parsed by Prisme with the primitives of `sqlparser` (`crates/dialects/src/mysql/statements.rs`), so that the write switches can tell them apart; every gap of `sqlparser` is listed in `docs/guides/DEVELOPER.md`, section "Workarounds".

- **Features**: `visitor`, the walk of the whole AST (subqueries included), used by the beautifier to find aliases and by the analysis of queries to find the position of each identifier.
- **Version**: pinned (see "Pinned versions"). `sqlparser` does not know the compound time units of MySQL and MariaDB (`YEAR_MONTH`, `DAY_HOUR`...), so Prisme parses with its own dialect (`crates/dialects/src/mysql/parser.rs`). It wraps `MySqlDialect`, delegates the methods it overrides, and parses `EXTRACT` and `INTERVAL` with these units. On an upgrade, compare these methods, or drop the dialect if `sqlparser` knows the units (reported in [issue 2693](https://github.com/apache/datafusion-sqlparser-rs/issues/2693)).

## Rust: security

### `aes-gcm`

[Repository](https://github.com/RustCrypto/AEADs) · stage 1

Reversible, authenticated encryption of connection secrets (AES-256-GCM).

### `rustls`

[Repository](https://github.com/rustls/rustls) · stage 5

TLS in Rust, already built for `reqwest` and `mysql_async`. The connectors read with it the certificates of authority of a server connection (PEM text) and tell a certificate refused from another failure of the network (`crates/connectors/src/tls.rs`); the PostgreSQL and ClickHouse connectors make their TLS with the configuration of the same module. ClickHouse draws the identifiers of its sessions from its provider.

- **Features**: no default feature, with `aws_lc_rs` (the provider of `reqwest`), `std` and `tls12`.

### `secrecy`

[Repository](https://github.com/iqlusioninc/crates/tree/main/secrecy) · stage 1

Wraps secrets in memory: they never appear in a `Debug` nor in a log, and are wiped from memory at the end of their use (through `zeroize`). Applies the "no credentials in clear" rule.

- **Features**: `serde` in `prisme-server`: the password of a connection read from the body of a request.

### `base64`

[Repository](https://github.com/marshallpierce/rust-base64) · stage 1

Text encoding of the master key in its file.

## Rust: logs and errors

### `tracing`, `tracing-subscriber`

[Repository](https://github.com/tokio-rs/tracing) · stage 1

Structured logs, with context (session, query). The connectors trace each statement they send (`sql_log`); the server gathers these events for the history of the queries of the console (`console.rs`).

- **Features**: `env-filter` of `tracing-subscriber`, the level of the logs read from `RUST_LOG`.

### `thiserror`

[Repository](https://github.com/dtolnay/thiserror) · stage 1

Typed, named errors in the workspace crates (`ConnectionError::AuthFailed`, etc.).

### `anyhow`

[Repository](https://github.com/dtolnay/anyhow) · stage 1

Generic errors in the executable (`server`), where errors are only passed up and displayed.

## Rust: Pivoteur

### `hashbrown`

[Repository](https://github.com/rust-lang/hashbrown) · stage Pivoteur

Hash table under the one of the standard library, used for its `HashTable`: a table of codes whose keys stay elsewhere, compared through the codes. The dictionaries of the store keep the index of their texts from one block of rows to the next without copying a text (`crates/store/src/dictionary.rs`).

- **Features**: no default feature.

## Rust: tests

### `tempfile`

[Repository](https://github.com/Stebalien/tempfile) · stage 1

Temporary folders and files for the tests, deleted automatically at the end.

### `indoc`

[Repository](https://github.com/dtolnay/indoc) · stage 5

Multi-line texts of the tests indented with their code, their common indentation removed at compilation: the head of the inventory of the types (`crates/connectors/tests/integration/type_families.rs`).

### `tower`

[Repository](https://github.com/tower-rs/tower) · stage 1

Sends HTTP requests to the in-memory `axum` application in the tests (`oneshot`), without opening a port.

- **Features**: `util`, for `oneshot`.

### `tokio-tungstenite`

[Repository](https://github.com/snapview/tokio-tungstenite) · stage 1

WebSocket client for the query session tests: connection, sending and reading messages.

### `toml`

[Repository](https://github.com/toml-rs/toml) · tests

Reads the manifests (`Cargo.toml`, `rust-toolchain.toml`) in the test that checks this inventory against them (`crates/server/tests/integration/dependencies.rs`).

- **Features**: no default feature but `parse`, `serde` (its `Table`) and `std`: the test only reads.

## npm: interface

These packages reach the page: Vite bundles them into `web/dist`, embedded in the executable. The choices of the components and of the search of the data explorer are explained in `docs/roadmaps/V1.md`, section 3.1.

### `vue`

[Repository](https://github.com/vuejs/core)

Framework of the interface: components in `.vue` files with `<script setup lang="ts">`, reactivity, templates.

### `pinia`

[Repository](https://github.com/vuejs/pinia)

Stores of the state shared by the components (`web/src/stores/`): connections, catalog, console, editors.

### `reka-ui`

[Repository](https://github.com/unovue/reka-ui)

Behaviour of the components, without any style: keyboard, focus, positioning of menus and tooltips, accessibility of menus, dialogs, select lists, tabs, toasts and the tree. The rendering is that of the components of Prisme (`web/src/components/ui/`), in Tailwind classes. Its documentation is read from <https://reka-ui.com/llms.txt> first.

- **Chosen over**: PrimeVue, Naive UI and Nuxt UI (`docs/roadmaps/V1.md`, section 3.1, `docs/reference/DROPPED-DEPENDENCIES.md`); its Splitter, replaced by the splitter of Prisme (`docs/ideas/QUESTIONS.md`, idea 34).

### `tailwindcss`, `@tailwindcss/vite`

[Repository](https://github.com/tailwindlabs/tailwindcss)

Utility classes of the components, drawn from the theme (`web/src/assets/main.css`, rule 10 of `CLAUDE.md`), and the plugin that compiles them in the build of Vite.

### `@lucide/vue`

[Repository](https://github.com/lucide-icons/lucide)

Icons of the interface, as Vue components: only the imported icons reach the bundle.

- **Chosen over**: `lucide-vue-next`, the same package under its former name, which stopped at 1.0.0 (`docs/reference/DROPPED-DEPENDENCIES.md`).

### `json-p3`

[Repository](https://github.com/jg-rp/json-p3)

JSONPath of the search of the data explorer (`web/src/components/explorer/dataSearch.ts`), after RFC 9535, in its strict mode: its filters are an expression language, never JavaScript run.

- **Chosen over**: `jsonpath-plus`, which follows an informal syntax and evaluates its filters as JavaScript (`docs/roadmaps/V1.md`, section 3.1).

### `markdown-it`

[Repository](https://github.com/markdown-it/markdown-it)

HTML of the Markdown cells of a notebook (`cellRendering.ts`): CommonMark, with tables and links written as they are; its extensions, below, add the syntax of GitHub (`docs/roadmaps/NOTEBOOK.md`, decision 44).

- **Chosen over**: `marked`, when the HTML written in Markdown was to be shown as text, the default of `markdown-it`.

### `@mdit/plugin-alert`, `@mdit/plugin-tasklist`, `@mdit/plugin-footnote`

[Repository](https://github.com/mdit-plugins/mdit-plugins)

Alerts (`> [!NOTE]`), task lists and footnotes of the Markdown cells (`markdown.ts`).

- **Chosen over**: `markdown-it-task-lists`, not updated since 2022, `markdown-it-github-alerts` and `markdown-it-footnote`, to take the three from one project, written for the present version of `markdown-it`.

### `markdown-it-emoji`

[Repository](https://github.com/markdown-it/markdown-it-emoji)

Emojis of the Markdown cells by their name (`:rocket:`), without the shortcuts (`:)`), which GitHub leaves as they are. The package has no types: `web/env.d.ts` declares what Prisme uses.

### `markdown-it-anchor`

[Repository](https://github.com/valeriangalliat/markdown-it-anchor)

Anchors of the headings of the Markdown cells, by which a link goes to a part of the cell; `markdown.ts` names them by the rules of GitHub.

### `dompurify`

[Repository](https://github.com/cure53/DOMPurify)

Removes the scripts, the event handlers and the forms of the HTML of the text cells of a notebook (`cellRendering.ts`). Dual license, MPL-2.0 or Apache-2.0: Prisme takes the second.

- **Chosen over**: [`Element.setHTML()`](https://developer.mozilla.org/en-US/docs/Web/API/Element/setHTML), the sanitizer of the browsers, which not all of them have yet; an upgrade checks whether it can take its place.

### `vue-i18n`

[Repository](https://github.com/intlify/vue-i18n)

Translation of the interface (`web/src/i18n/`, `docs/roadmaps/I18N.md`): the messages of each language, their parameters and plurals, the language shown. It ships without its message compiler: the messages are compiled at build.

- **Features**: composition API only, no legacy API (`compositionOnly`).
- **Weight**: about 20 kB gzip, and 8 kB gzip a language of 1,100 texts, loaded on demand (`docs/reference/PERFORMANCES.md`, section 21).

## npm: editor

CodeMirror 6, in its packages: the SQL editor of the cells (`web/src/components/editor/`) and the viewers of the data explorer (`web/src/components/explorer/`).

### `codemirror`

[Repository](https://github.com/codemirror/basic-setup)

The editor and its `basicSetup`, which `sqlSetup.ts` copies without its fold gutter (`docs/guides/DEVELOPER.md`, section "Workarounds").

### `@codemirror/state`, `@codemirror/view`

[Repository](https://github.com/codemirror/view)

State of a document (`EditorState`, transactions, fields such as the statements of `currentStatement.ts`) and its view (`EditorView`, decorations, theme of `editorTheme.ts`).

### `@codemirror/language`, `@lezer/highlight`

[Repository](https://github.com/codemirror/language)

Syntax tree, indentation and highlighting of a language; the tags of `@lezer/highlight` give the colors of the theme to each kind of token.

### `@codemirror/lang-sql`

[Repository](https://github.com/codemirror/lang-sql)

SQL language of the editor, in the dialect of the source (`sqlDialect.ts`), with the completion of the names of the catalog (`sqlCompletion.ts`).

### `@codemirror/lang-json`, `@codemirror/lang-xml`

[Repository](https://github.com/codemirror/lang-json)

JSON and XML of the viewers of the data explorer.

### `@codemirror/lang-markdown`, `@codemirror/lang-html`

[Repository](https://github.com/codemirror/lang-markdown)

Markdown and HTML of the text cells of a notebook (`NotebookTextEditor.vue`).

### `@codemirror/autocomplete`

[Repository](https://github.com/codemirror/autocomplete)

List of completions of the editor, and the closing of the brackets.

### `@codemirror/commands`

[Repository](https://github.com/codemirror/commands)

Default key bindings of the editor and its history (undo, redo).

### `@codemirror/search`

[Repository](https://github.com/codemirror/search)

Search in the editor, and the highlight of the other occurrences of the selection.

### `@codemirror/lint`

[Repository](https://github.com/codemirror/lint)

Marks of the syntax errors that the analysis of the server finds in the text of the editor (`SqlEditor.vue`).

## npm: build

### `vite`, `@vitejs/plugin-vue`

[Repository](https://github.com/vitejs/vite)

Development server of the interface, which forwards the API to `cargo run`, and build of `web/dist`; the plugin compiles the `.vue` files.

### `@intlify/unplugin-vue-i18n`

[Repository](https://github.com/intlify/bundle-tools)

Vite plugin that compiles the messages of `web/src/locales/<language>/<area>.yaml` to functions at build, so that the page needs neither the compiler of `vue-i18n` nor `eval`.

- **Features**: `runtimeOnly`, `compositionOnly`, `fullInstall: false`; `include` limited to the YAML files of the languages.

### `vite-plugin-vue-devtools`

[Repository](https://github.com/vuejs/devtools)

Vue DevTools in the page of the development server.

### `typescript`, `vue-tsc`

[Repository](https://github.com/microsoft/TypeScript)

Type checking of the interface, templates of the `.vue` files included (`npm run type-check`).

- **Version**: `typescript` pinned to a minor version (see "Pinned versions"), held back at 6.0 (`docs/guides/DEVELOPER.md`, section "Held-back dependencies").

### `@vue/tsconfig`, `@tsconfig/node24`, `@types/node`

[Repository](https://github.com/vuejs/tsconfig)

Base configurations of TypeScript: for the page (`tsconfig.app.json`) and for the files run by Node (`tsconfig.node.json`: the configuration of Vite, Vitest and ESLint), with the types of Node.

- **Version**: `@types/node` held to the major version of Node (see "Pinned versions").

### `npm-run-all2`

[Repository](https://github.com/bcomnes/npm-run-all2)

`run-p` and `run-s` of the scripts of `web/package.json`: the build checks the types while Vite builds, and `npm run lint` runs Oxlint then ESLint.

## npm: tests

### `vitest`

[Repository](https://github.com/vitest-dev/vitest)

Tests of the interface (`npm run test:unit`), configured by `web/vitest.config.ts`.

### `@vue/test-utils`

[Repository](https://github.com/vuejs/test-utils)

Mounting of the components in the tests, with their events and their slots.

### `yaml`

[Repository](https://github.com/eemeli/yaml)

Reading of the files of the languages as the contributors write them, in the tests of `web/src/i18n/__tests__/`: completeness of the languages, same parameters, keys used by the code.

### `jsdom`, `@types/jsdom`

[Repository](https://github.com/jsdom/jsdom)

The page of the tests: a DOM in Node, with the measures of text that CodeMirror needs added by `web/src/testSetup.ts`.

## npm: lint and formatting

### `eslint`

[Repository](https://github.com/eslint/eslint)

Lint of the interface (`npm run lint`), configured by `web/eslint.config.ts`.

### `@intlify/eslint-plugin-vue-i18n`

[Repository](https://github.com/intlify/eslint-plugin-vue-i18n)

Rule `no-raw-text`: a text written in a template or an attribute of a file whose texts are extracted is refused (`EXTRACTED_FILES` in `web/eslint.config.ts`, `docs/roadmaps/I18N.md`, decision 15).

### `jiti`

[Repository](https://github.com/unjs/jiti)

Loads the configuration of ESLint, written in TypeScript (`eslint.config.ts`).

### `@vue/eslint-config-typescript`

[Repository](https://github.com/vuejs/eslint-config-typescript)

Rules of `typescript-eslint` for the `.vue` and `.ts` files.

### `eslint-plugin-vue`, `vue-eslint-parser`

[Repository](https://github.com/vuejs/eslint-plugin-vue)

Rules of the `.vue` files, read by their parser.

- **Version**: `eslint-plugin-vue` pinned to a minor version (see "Pinned versions").

### `@vitest/eslint-plugin`

[Repository](https://github.com/vitest-dev/eslint-plugin-vitest)

Rules of the tests (`src/**/__tests__/*`).

### `oxlint`, `eslint-plugin-oxlint`

[Repository](https://github.com/oxc-project/oxc)

Lint written in Rust, run before ESLint (`.oxlintrc.json`); the plugin turns off in ESLint the rules that Oxlint checks.

- **Version**: both pinned to the same minor version (see "Pinned versions").

### `prettier`, `eslint-config-prettier`

[Repository](https://github.com/prettier/prettier)

Formatting of `web/src`, `bench` and `design/capture`, and of `packages/abscisse` (`npm run format` in each of the two folders, `.prettierrc.json` at the root); the configuration turns off the rules of ESLint that Prettier makes needless.

- **Version**: `prettier` pinned to an exact version (see "Pinned versions").

## npm: Abscisse

The interface compiles the charting library (`packages/abscisse`) from its sources, under the alias `abscisse` (`web/vite.config.ts`): it has no entry in `web/package.json`, and its dependencies come from its own `node_modules`. The library also uses, for its development alone, `vue` (its component and the tests of it), `vite`, `vitest`, `jsdom`, `typescript`, `@types/node`, `eslint`, `eslint-config-prettier`, `jiti` and `prettier`, whose entries are above.

### `ajv`

[Site](https://ajv.js.org/)

Validator of JSON Schema, for the tests alone: `packages/abscisse/tests/schema.test.ts` compares `schema.json` with the check of the settings, key by key, on the same values. The library itself checks without it.

### `d3-scale`, `@types/d3-scale`

[Repository](https://github.com/d3/d3-scale)

Scales of the axes: position of a value, bounds and steps on round values.

- **Chosen over**: the whole of `d3`, whose modules that write in the page would end the layout tested without a browser and the export as a text (`docs/roadmaps/ABSCISSE.md`, decision 6).

### `d3-sankey`, `@types/d3-sankey`

[Repository](https://github.com/d3/d3-sankey)

Places of the nodes and of the flows of a Sankey; Abscisse draws them itself, with an elbow and a gap that the module does not have (`packages/abscisse/src/scene/sankey/`).

### `d3-shape`, `@types/d3-shape`

[Repository](https://github.com/d3/d3-shape)

Paths of the lines, cut where a value is missing, and of the slices of a pie.

### `typescript-eslint`

[Repository](https://github.com/typescript-eslint/typescript-eslint)

Rules of the TypeScript files of Abscisse, among them the ones that refuse an import of Prisme, of a module of D3 that draws, or of a wrapper in the core (`packages/abscisse/eslint.config.ts`). The interface takes the same rules through `@vue/eslint-config-typescript`.

## Planned

The crates decided for a later stage, listed until they enter a `Cargo.toml`, where they get their entry.

| Crate | Role | Stage |
|---|---|---|
| [`argon2`](https://github.com/RustCrypto/password-hashes) | Irreversible hashing of users' passwords (server mode). | server |

## Tools shipped with Rust

| Tool | Role |
|---|---|
| [`cargo`](https://github.com/rust-lang/cargo) | Dependency management, build, run, tests. |
| `cargo test` | Unit tests (in each file) and integration tests (`tests/` folder). |
| [`cargo clippy`](https://github.com/rust-lang/rust-clippy) | Static analysis, detects errors and dubious constructs. |
| [`cargo fmt`](https://github.com/rust-lang/rustfmt) | Automatic code formatting. |
