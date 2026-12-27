# Changelog

Changelogs of the published versions of Prisme, most recent first. Each entry is also the notes of its GitHub release. From v1.0.0 on, the features and the labels are named as in the English interface; the earlier entries quote the French labels, with a translation.

## v1.0.0 (2026-12-27)

### 🚀 Launch

We are proud to announce Prisme v1.0.0, the first complete version. Notebooks join the editors: SQL on several databases, texts and charts in one page, where a cell can query the results of the others, whatever their engines. Any result can now be drawn as a chart, among fifteen kinds. Prisme also has its logo.

### ✨ New features

- Notebooks: **New** › **Notebook** opens a page of SQL, Markdown, HTML and chart cells. Each SQL cell runs on its own connection, results are kept with the notebook, and cells can be named, folded, resized and moved. The user guide has a section "Notebooks".
- Notebooks across databases: with **This notebook** as its source, a cell queries the results of the others by their names, in the SQL of DuckDB, and so joins MySQL with ClickHouse, for example. Prisme shows which cells read which, marks a result **Out of date** when what it read has changed, and **Run all** follows that order.
- Notebook texts: Markdown takes the syntax of GitHub, with tables, alerts, task lists, footnotes and emojis. The scripts of an HTML cell never run.
- Charts: **Chart** draws a result in place of its grid, in the editors and in the notebooks, and follows the rows as they arrive. Fifteen kinds: lines, bars, pie, donut, histogram, Sankey, ranking, radar, funnel, gauge, radial bars, units, waffle, heatmap and calendar.
- Chart settings: data, colors, axes, fixed lines, texts and tooltip are set beside the chart and saved with it. The preferences hold the defaults, and palettes of your own.
- Pivoter: dates are also grouped by half-year, decade, century, slices of a length of your choice, or part of a date (month, day of the week...). Numbers are grouped by classes. Periods and classes without a row can be shown.
- Results: the status bar shows the memory a result takes in the page.
- Logo: Prisme has its own, in the top bar and in the tab of the browser.

### 🐞 Bug fixes

- Updates: the window of a new version is wide enough for its notes and its buttons ([#65](https://github.com/sfaut/prisme/issues/65)).
- DuckDB: a database in memory could not be opened in a read-only session, the default mode.
- DuckDB: the navigator, the exports and the test of a connection failed beside an open session of the same file in another mode.
- Connections: deleting one that an editor used left that editor without a connection, without a word. It is now refused, with the names of the documents that use it.
- Editor: the detail of the selected completion is readable.
- Languages: the Pivoter bears its translated name everywhere.

### 🔒 Security

- DuckDB: in a read-only session, `ATTACH ... (READ_WRITE)` opened a file for writing, and created it if it was missing. It is now refused.

### ⚙️ Internal improvements

- Loading: the page loads 1.7 MB at once instead of 2.6: one language and its fallback, and each window or panel with its first opening.
- Preferences: the settings are grouped by purpose. The sizes count by 1,000 everywhere: the largest remote database is set in megabytes, and the longest `GROUP_CONCAT` of the Pivoter is 1,000,000 bytes.
- Tabs: an icon tells an editor from a notebook.
- Abscisse, the charting library written for Prisme, joins the repository, with `d3-scale` 4.0.2, `d3-shape` 3.2.0 and `d3-sankey` 0.12.3.
- Added for the text cells: `@codemirror/lang-html` 6.4.12, `@codemirror/lang-markdown` 6.5.3, `markdown-it` 15.2.2, `markdown-it-anchor` 10.1.1, `markdown-it-emoji` 3.1.1, `@mdit/plugin-alert` 2.2.0, `@mdit/plugin-footnote` 1.3.0, `@mdit/plugin-tasklist` 1.3.1 and `dompurify` 3.5.2.
- Updated: `reka-ui` 2.12.0 to 2.13.1, `vue-i18n` 11.5.3 to 11.7.0, `@codemirror/view` 6.44.4 to 6.44.5, `vite` 8.4.5 to 8.4.6, `vue-tsc` 3.4.4 to 3.4.5, `@vitest/eslint-plugin` 1.6.28 to 1.6.29.

### 📝 Documentation

- The user guide has sections on notebooks and charts, and a page on the Markdown of the notebooks.
- The documents of `docs/` are sorted by use, with an index.

## v0.22.0 (2026-12-23)

### 🚀 Launch

We are proud to announce Prisme v0.22.0. ClickHouse joins MySQL, MariaDB, PostgreSQL, SQLite and DuckDB: its servers from 25.3, their databases, tables and dictionaries in the navigator, sessions that keep their settings and temporary tables, and changes that go on after the answer of the server told as such. Prisme also announces a new version only once its files can be downloaded.

### ✨ New features

- ClickHouse: **ClickHouse** is offered among the kinds of source, over its HTTP interface, on port 8123, or 8443 with TLS, for servers from 25.3 (an older one works with a warning; ClickHouse Cloud has not been tested). An editor keeps one session on the server, with its `SET`s, its current database and its temporary tables; if the server loses it, the editor says so and never replaces it silently. ClickHouse has no transactions here: each statement takes effect by itself. The user guide has a section "ClickHouse databases".
- ClickHouse in the navigator: databases, tables, views, materialized views, **Dictionnaires** (Dictionaries) and functions of the users. A table shows its columns with their default expression, codec and expiry, its skipping indexes, its **Projections** and its **Stockage** (Storage): engine, partitioning, keys and expiry.
- ClickHouse values: each one is shown as the server writes it, arrays, tuples and maps included, integers up to 256 bits with every digit, numbers in plain decimal. The CTE of a result can be written for ClickHouse, each value cast to the type of its column.
- ClickHouse writes: its statements are classified under the write switches, and a read-only session asks the server to refuse them too. `ALTER TABLE ... UPDATE` and `DELETE` answer before the rows have changed: the result then says **Modification lancée, encore en cours sur le serveur** (Change started, still running on the server).
- ClickHouse in the editor: keywords, comments opened by `//`, default limit, **Enjoliver** (Beautify), errors with their number and name, the place of a syntax error underlined, progress by the share of the rows read, and **Annuler** (Cancel), which stops the statement on the server. `FORMAT`, `INTO OUTFILE` and `FROM INFILE`, which belong to `clickhouse-client`, are refused by a message that names them.
- Connection URL: `clickhouse://` URLs fill the fields of the form, TLS included.

### 🐞 Bug fixes

- Updates: a version was announced as soon as it was published, without its size nor **Télécharger** (Download) until its executables were attached, and stayed so until the next daily check. A version is now published as a pre-release, which Prisme ignores, v0.21.0 included, and becomes a release once all its files are attached; Prisme also leaves out a release that lacks its digests.
- Versions: in the preferences, the nodes of the timeline are aligned with their version and its date ([#64](https://github.com/sfaut/prisme/issues/64)).
- Preferences: **Fuseau horaire des sessions** (Time zone of the sessions) names every engine it applies to, PostgreSQL included, where it named DuckDB alone.

### ⚙️ Internal improvements

- Connections: longer names of account and of database are accepted, as ClickHouse takes databases of more than 200 characters.
- Engines: each one chooses the TLS modes it offers and its port over TLS, and the clients written by Prisme share their TLS configuration.
- Development: three ClickHouse servers join those of `compose.yaml`, and the contract suite of the engines runs on them, in the CI too.
- Dependencies: `axum-extra` 0.12.6 → 0.12.7, `thiserror` 2.0.21 → 2.0.24, `@lucide/vue` 1.95.0 → 1.96.0.

### 📝 Documentation

- The developer guide describes the ClickHouse engine; `docs/SQL-COMPARISON.md` and `docs/PERFORMANCES.md` hold its measures, and the roadmap of ClickHouse is closed. Ideas for a SQL parser of Prisme's own are gathered in `docs/IDEAS-PARSER.md`.

## v0.21.0 (2026-12-22)

### 🚀 Launch

We are proud to announce Prisme v0.21.0. Prisme now updates itself from its interface: it tells you when a newer version is published, downloads it, installs it and restarts, and goes back to the previous one if the new one does not start. The interface also speaks five languages, French, English, Spanish, German and Italian, and result tabs can be refreshed again for the queries that only read.

### ✨ New features

- Updates: Prisme looks for a newer version on GitHub when it starts, then once a day, and shows a pill in the top bar. The pill opens the notes of the release, its size and the breaking changes of the versions skipped; **Download** then **Install and restart** update Prisme, which waits for the running statements, transactions and exports, unless told to install anyway. The download is checked against the `SHA256SUMS` of the release, the database and the previous executable are kept, and the previous version comes back by itself if the new one does not start. In a container, or in a folder Prisme cannot write, it only warns.
- Update settings: the preferences have a section **Updates** (warn only, download and offer, or install by itself when nothing runs; ignored versions; back to the previous version) and a section **Versions** (installed version and platform, history of the versions on a timeline). `--no-update-check` turns the search off for a launch.
- Languages: the interface is available in French, English, Spanish, German and Italian, messages of the server, phrases of the SQL editor, numbers, dates and units included. It follows the language of the browser, else English, or the one chosen in the preferences under **Language**.
- Result tabs: the refresh comes back for a query that only reads and gives one result; the current result stays until the new one arrives, and stays if the query fails. For any other query, the button is disabled and its tooltip says why.

### ⚙️ Internal improvements

- Releases: each release now carries the digests of its executables, in `SHA256SUMS`.
- Dependencies: for the translation, `vue-i18n` 11.5.3 added, with `@intlify/unplugin-vue-i18n` 11.2.10, `@intlify/eslint-plugin-vue-i18n` 4.5.1 and `yaml` 2.9.1 for the build, the lint and the tests; for the update, `markdown` 1.0.0 added to render the release notes, and `reqwest` and `sha2` become direct dependencies of the server; `tokio` 1.54.2 → 1.55.0, `@codemirror/view` 6.44.3 → 6.44.4, `@lucide/vue` 1.94.0 → 1.95.0, `vite` 8.4.4 → 8.4.5, `vue-tsc` 3.4.3 → 3.4.4, `oxlint` and `eslint-plugin-oxlint` 1.98.0 → 1.99.0, `eslint-plugin-vue` 10.13.0 → 10.14.0.
- Rust 1.99.1 → 1.100.1.

### 📝 Documentation

- The user guide describes the updates and the translation of Prisme, with a call for contributions; `docs/TRANSLATING.md` explains how to correct or add a language. Ideas for installing Prisme and running it as a service are recorded in `docs/IDEAS-INSTALL.md`.

## v0.20.0 (2026-12-18)

### 🚀 Launch

We are proud to announce Prisme v0.20.0. PostgreSQL joins MySQL, MariaDB, SQLite and DuckDB: its servers from 12.0, their databases and schemas in the navigator, its errors quoted as `psql` writes them, its failed transactions and the progress of its long statements. Server connections choose their encryption, and read a pasted connection URL. Every result of a statement now has a tab of its own, so a MariaDB block or a `CALL` shows all of its results, and the data explorer shows the selected rows as text. The refresh of a result tab goes: running the query again from the editor replaces it.

### ✨ New features

- PostgreSQL: **PostgreSQL** is offered among the kinds of source, on port 5432, for servers from 12.0 (an older one works with a warning). Prisme speaks the protocol itself, with SCRAM authentication and the cancellation of a statement. The navigator shows the databases of the server, then their schemas, tables (partitioned and foreign, partitions under their table, in a **Partitions** folder), materialized views, functions, procedures, sequences and types, the extensions and event triggers of a database, the roles and tablespaces of the server. **Utiliser ce schéma** (Use this schema) sets the `search_path`, **Utiliser cette base** (Use this database) opens the session again on another database, as showing one of its tables does. Values are shown as PostgreSQL writes them, numbers in plain decimal, `money` without its currency, `bytea` in hexadecimal; the CTE of a result is written for PostgreSQL, each value cast to the type of its column. The user guide has a section "PostgreSQL databases".
- Engine errors: an error that the engine places in the statement quotes its line with a caret under the character, then its `DETAIL` and `HINT`, as `psql` writes them, and the editor underlines the word while the text of the query stays as it ran. The answer of a server shows apart from Prisme's own text, preformatted.
- Failed transactions: on PostgreSQL and DuckDB, a query that fails inside a transaction turns the badge into a red **Transaction en échec** (Transaction failed), until the `ROLLBACK`.
- Progress of PostgreSQL: while a statement runs, its tab shows the phase of `CREATE INDEX`, `VACUUM`, `CLUSTER`, `ANALYZE` and `COPY` with the share done, and for any statement what it waits for (`Lock: relation` for a table locked by another session).
- Encryption: a server connection has a **Chiffrement** (Encryption) section, with the TLS modes of `libpq` (disable, prefer, require, verify-ca, verify-full) and the certificates of the authorities that check the server. MySQL and MariaDB connect over TLS too; a saved connection keeps `prefer`, which stays in clear when the server offers no TLS.
- Connection URL: a URL pasted at the head of **Accès** (Access) fills the fields of the server form and its TLS mode; a banner names the parameters the settings cannot hold. Choosing a kind of server sets its default port.
- Several results per statement: a `CALL` of a procedure or a compound statement of MariaDB (`BEGIN NOT ATOMIC ... END`) gives one result tab for each `SELECT` it runs, where only the first one showed, and a query that fails after the first result gets a tab with its error ([#63](https://github.com/sfaut/prisme/issues/63)).
- Data explorer: a selection over several columns, or in a column that holds neither JSON nor XML, shows its rows as text, each one under its number, in a gutter as in the grid, then each cell under the name of its column, its line breaks kept. A value longer than six lines folds with **Voir plus** / **Voir moins** (See more / See less), and the copy button copies the rows, each under a separator `******** Ligne No N ********` ([#61](https://github.com/sfaut/prisme/issues/61)).
- Write switches: every command of MySQL, MariaDB and PostgreSQL is now parsed and classified. Triggers, accounts and privileges, remote servers, replication and tablespaces get switches of their own, and `KILL` and `SHUTDOWN` too, where they were refused; `SET GLOBAL`, `SET PERSIST` and `ALTER SYSTEM` need **GLOBAL**, `LOAD DATA` and `LOAD XML` need **INSERT**, `SELECT ... INTO OUTFILE` needs **Écriture de fichiers** (Writing files). The tooltip of each switch lists the statements it covers, for each engine.
- MySQL vectors: a `VECTOR(n)` column reads as a list of floats in plain decimal, `[1, 2.5, -3.1]`, where it showed hexadecimal bytes.
- SQLite types: a column declared `BOOLEAN`, `UUID`, `JSONB`, `ENUM`, `INTERVAL`, `BIT` or a geometry takes the family its type names, for its CTE, its CSV, the Pivoteur and its icon, where it took that of its affinity.

### 🗑️ Removed features

- Refresh of the result tabs: since a statement can give several results, a refresh no longer matched one tab. Running the query again from the editor does the same work, and its new tab takes the Pivoteur and the display of the grid (filter, sort, widths) of the tab it replaces. Lost: a newer result in place for a pinned tab, or for a tab whose text is no longer in the editor ([#63](https://github.com/sfaut/prisme/issues/63)).

### 🐞 Bug fixes

- Synchronisation indicator: changes waiting for the delay of **Enregistrement du texte** (Saving the text) show as **Modifications en attente d'enregistrement** (Changes waiting to be saved), and the save only while it runs, where every key typed showed a save; the display of an editor (cursor, panels) is saved with the same delay as its text, where it was saved 300 ms after each key ([#62](https://github.com/sfaut/prisme/issues/62)).
- Result tabs: a new run that replaces its tabs shows its first tab, where it could show the second or the last one ([#63](https://github.com/sfaut/prisme/issues/63)).
- SQLite: a boolean held as 1 or 0 is written bare in a CTE, where it gave back a text.

### ⚙️ Internal improvements

- Engines: the drivers of the server engines share their opening, their timeout, their connection beside the session (progress, stop of a statement) and the comparison of their versions; the dialects share the rewriting of tokens. A catalog of the statements under each write switch is checked by a test, and an inventory of the types of every engine and of their families is written to `docs/TYPE-FAMILIES.md`.
- Dependencies: `postgres-protocol` 0.6.13 added, for Prisme's own PostgreSQL client, with `bytes` 1.12.2, `fallible-iterator` 0.2.0, `tokio-rustls` 0.26.6 and `webpki-roots` 1.0.12; `rustls` 0.23.49 and `percent-encoding` 2.3.2 become direct dependencies; `mysql_async` 0.37.1 now does TLS through `rustls`; `indoc` 2.0.9 and `toml` 1.2.3 added for the tests; `tracing` 0.1.44 → 0.1.45, `tracing-subscriber` 0.3.23 → 0.3.24, `httpdate` 1.0.3 → 1.0.4, `vue` 3.5.47 → 3.5.48, `pinia` 4.1.0 → 4.1.1, `@lucide/vue` 1.91.0 → 1.94.0, `vite` 8.4.2 → 8.4.4, `@vitejs/plugin-vue` 6.1.1 → 6.1.2, `vue-tsc` 3.4.1 → 3.4.3, `oxlint` and `eslint-plugin-oxlint` 1.97.0 → 1.98.0, `prettier` 3.10.2 → 3.10.3.

### 📝 Documentation

- The dependencies have a document of their own, `docs/DEPENDENCIES.md`, checked against the manifests by `cargo test`. The developer guide describes the PostgreSQL engine, and the roadmap of PostgreSQL is closed.

## v0.19.0 (2026-12-13)

### 🚀 Launch

We are proud to announce Prisme v0.19.0. An editor now holds a text of up to 50 MB, its limit set in the preferences, and a refused save tells why. Result tabs are numbered **Résultat No N** (Result No N), an editor closes with **Ctrl-K then W**, and bytes and bits read the same on every engine: bytes in hexadecimal, bits in binary digits.

### ✨ New features

- Larger editors: **Taille du texte** (Size of the text), in the **Éditeur SQL** (SQL editor) section of the preferences, sets the largest text an editor saves, from 1 to 50 MB, 10 MB by default, where a text of about 2 MB was refused. A text of up to 64 MB can be run, where a run over 16 MiB closed the session ([#60](https://github.com/sfaut/prisme/issues/60)).
- Refused saves: the tooltip of the synchronisation icon gives the cause of a refused save, and an error toast names it once per series of failures: a text over the limit tells its size and the limit, a request too large for the server says so. A text over 64 MB is refused before its run, with **Texte trop volumineux pour être exécuté** (Text too large to be run) ([#60](https://github.com/sfaut/prisme/issues/60)).
- Result tabs: a tab without a name is labelled **Résultat No N** (Result No N), where it showed the number of its query and the start of its text. Successive runs count up from the largest number of the open tabs, pinned ones included, and the count starts again at 1 once every tab is closed. The number is kept by a refresh, and the downloaded and exported files take the same label ([#58](https://github.com/sfaut/prisme/issues/58)).
- Editors: **Ctrl-K then W** closes the active editor, as the cross of its tab does, with the same confirmation while a transaction is open; the tooltip of the cross gives the shortcut ([#59](https://github.com/sfaut/prisme/issues/59)).
- Bytes and bits: a byte string is always shown in hexadecimal and a `BIT(n)` in n binary digits, on MySQL, MariaDB and DuckDB as on the other engines, where MySQL showed bytes that read as text as invisible characters, and DuckDB its blobs as `\xFF\x00A`. The CTE of a result writes them back as the same bytes and bits.

### 🐞 Bug fixes

- Editors library: the button that saves a draft reads **Enregistrer** (Save), where a long folder path in its label widened the card until a horizontal scroll bar showed ([#57](https://github.com/sfaut/prisme/issues/57)).
- Saves: the save of a text of more than 64 KiB, made as the page is hidden or closed, no longer fails as **Serveur Prisme injoignable** (Prisme server unreachable) ([#60](https://github.com/sfaut/prisme/issues/60)).
- Tab bars: their scrollbar is set apart from the tabs, its thumb rounded at both ends.
- DuckDB: closing an editor now releases its database file before it returns, so that an editor opened at once on the same file in the other mode (read-only or not) no longer fails with "Unique file handle conflict".

### ⚙️ Internal improvements

- Engines: each connector writes the reading of a file of its allowed folders, and `cargo test` generates the matrix of the capabilities of the engines, `docs/CAPABILITIES.md`, kept up to date by the CI. The guards of the theme now read its stylesheet, and the badge of each kind of connection is checked.
- Dependencies: `tokio` 1.54.1 → 1.54.2, `@codemirror/view` 6.44.2 → 6.44.3, `@lucide/vue` 1.89.0 → 1.91.0, `json-p3` 3.0.3 → 3.1.0, `eslint` 10.16.0 → 10.17.0, `jsdom` 31.0.1 → 31.3.0, `@types/node` 24.19.4 → 24.19.5.

### 📝 Documentation

- The plans of the work become `ROADMAP` files, and the guide to add an engine splits its connector step into items.

## v0.18.0 (2026-12-10)

### 🚀 Launch

We are proud to announce Prisme v0.18.0. The editors you want to keep now have a library: save an editor with a name, a description and badges, file it in folders, and find it again by searching, in one window. A new editor can also open straight on the connection and the database of your choice, from the **Nouveau** (New) button.

### ✨ New features

- Editors library: **Bibliothèque des éditeurs** (Editors library), in the account menu or by **Ctrl-K then O**, shows in one window the folders under **Mes éditeurs** (My editors), the drafts and the badges, the editors of the folder shown, and the card of the editor selected. The search finds an editor in every folder by its name, description, badges or connection, case and accents ignored. The card changes the name, the description and the badges in place; **Ouvrir** (Open) brings the editor back, and editors and folders move by drag and drop. The library replaces the **Rouvrir** (Reopen) menu.
- Saving an editor: the disk icon of the tab bar, or **Ctrl-K then S**, opens the library on the card of the active editor, to choose its folder, name, description and badges. A saved editor is never purged; a new editor stays a draft, purged after its closing as before.
- Badges: typed in their field, a badge is added by Enter, a comma, a semicolon or by leaving the field, or picked among those of your other editors; its cross or Backspace takes it off. Each new badge takes the next color.
- New editor on a connection: **Nouveau ▸ Éditeur** (New ▸ Editor) lists the connections; one opens an editor on it, its session on the database of the connection. Pointing at a MySQL or MariaDB connection lists its databases, a DuckDB one its schemas under their catalog; one opens the editor on it, as a `USE` would. The system databases show only if the connection shows them in its navigator; a SQLite session always opens on its main database, so its connections have no such list.

### ⚙️ Internal improvements

- Connectors: each engine is reached through its driver only, its attachments, dialect and errors behind contracts shared by every engine, tested by the contract suite; the guide to add an engine follows them.
- Code: the query session, the saved connections, the run of a query and the configuration of the Pivoteur are split by concern, and the items no other crate reaches are kept private by a lint.
- Builds: DuckDB is compiled as in release in every profile, SQLite without its memory statistics, and the dependencies without debug information: incremental builds are about twice as fast and the target folder a third smaller. The CI caches the compiler, and builds the two macOS architectures in parallel.
- Dependencies: `serde` 1.0.229 → 1.0.230, `serde_json` 1.0.154 → 1.0.157, `@lucide/vue` 1.88.0 → 1.89.0, `eslint-config-prettier` 10.1.9 → 10.2.0, `oxlint` and `eslint-plugin-oxlint` 1.96.0 → 1.97.0, `vite` 8.4.1 → 8.4.2, `vue-tsc` 3.4.0 → 3.4.1.

### 📝 Documentation

- The developer guide, the v1 document and the project overview match the code and the repository again.

## v0.17.0 (2026-12-06)

### 🚀 Launch

We are proud to announce Prisme v0.17.0. Prisme now queries DuckDB 2.0.1, built in: a connection gathers a main database and attached databases, in files, on a web server or in memory, shares one DuckDB between its editors, and reads Parquet, CSV, JSON and Excel files from the folders it allows. The object navigator lists the files of these folders for DuckDB and SQLite, SQLite reads CSV files as tables, a remote database can be imported into a local file, and the progress bars follow the share of the work that the engine tells. One breaking change: SQLite connections now reach only their allowed folders, so that an `ATTACH` of another file is refused; please read it before upgrading.

### ✨ New features

- DuckDB sources: **Nouveau › Connexion › DuckDB** (New › Connection › DuckDB) creates a connection of a **Base principale** (Main database), an existing `.duckdb` file, a new file that DuckDB creates on saving, a database in memory, or a file on a web server, copied and read read-only, and of **Bases attachées** (Attached databases), each under a name of your choice. The main database takes the name DuckDB gives it, that of its file without its extension, shown by the **Vérification** (Check) step.
- DuckDB in the navigator: each catalog, with the protocol of its database, then its schemas, their tables, views, sequences, macros and types. `USE shop.main` changes the current catalog and schema of the editor, as do a Ctrl+click on a schema and **Utiliser ce catalogue** (Use this catalog).
- One DuckDB per connection: the editors of a DuckDB connection share one instance (one for the read-only sessions, one for the others), so that several editors work on the same file under one limit of memory and one set of threads. The databases in memory, the attachments, the global settings, the extensions and the secrets are those of the connection; the temporary tables and the current catalog stay those of each editor.
- DuckDB queries: its dialect (nested comments, `$$` strings, `E''` strings), the default limit, transactions, with the badge of an aborted transaction until its `ROLLBACK`, and cancellation. Each value is shown as DuckDB writes it (lists, structures, maps, intervals, `HUGEINT` and `DECIMAL` exact), its nested types with icons of their own in the grid; an error names its kind, **DuckDB a répondu (Catalog Error)** (DuckDB answered), its caret under the word it points at.
- DuckDB files, extensions and secrets: DuckDB reads files in SQL (`SELECT * FROM 'D:\data\sales.parquet'`, `read_csv`, `read_json`) within the **Dossiers autorisés** (Allowed folders) of the connection, a protection on by default; `COPY ... TO` and `EXPORT DATABASE` need the switch **Écriture de fichiers** (File writes). `json`, `parquet` and `icu` are built in; `INSTALL` needs the switch **Extensions** and keeps the extension in the data folder, those of the `community` repository and the unsigned ones being refused. `CREATE PERSISTENT SECRET` needs **Secrets enregistrés** (Saved secrets), and the history masks the secrets. **Réglages de sécurité** (Security settings), on by default, refuses the settings that would lift a protection.
- DuckDB writes: the switches **ATTACH**, **Maintenance** (`CHECKPOINT`, `VACUUM`, `ANALYZE`), **Écriture de fichiers**, **Extensions**, **Secrets enregistrés** and **Réglages de sécurité** join those of the other engines; a pragma does what its list says, an unknown one is refused. The README details each statement.
- Files in the navigator, for DuckDB and SQLite: the **Fichiers** (Files) folder lists the allowed folders of the source, their subfolders and the files its engine reads, with their sizes. A click opens a file on its columns; Ctrl+click, Enter or the eye writes its reading after the last query of the editor and runs it. A database file offers **Attacher une base…** (Attach a database), its path filled in.
- SQLite: CSV files read as tables, every value as text: `CREATE VIRTUAL TABLE temp.sales USING csv(filename = 'D:\data\sales.csv', header = yes)`, under the **CREATE TABLE** switch, within the allowed folders. A row of another width is read as the `csv` extension of SQLite does, or refused with `flexible = no`; a tab is written `'\t'`.
- Remote databases: **Importer…** (Import), beside a remote database of a saved connection, and **Importer dans un fichier…** (Import into a file), in its menu of the navigator, copy it into a new local file, which becomes its location.
- Progress: the bar of a query tab and that of a full export follow the share of the work that the engine tells while it runs (DuckDB, and MariaDB for an `ALTER TABLE` by copy or an index added), then the most advanced of that share and of the rows received. The stage named by MySQL and MariaDB follows the execution time.
- Preferences: **Fuseau horaire des sessions** (Time zone of the sessions) and **Horodatages avec fuseau** (Timestamps with time zone), in **Requêtes** (Queries), set the time zone of the DuckDB sessions and the text of a `TIMESTAMPTZ`, in that zone or in UTC.
- Preferences: the read-only sessions, the database name required and the writes allowed move to a section of their own, **Protections**; a refusal names the section and the setting to change.
- Write switches: `CALL`, refused until now, has its own switch. The schemas get one switch per verb, `CREATE`, `ALTER` and `DROP`, and the databases of MySQL and MariaDB, refused until now, come under them; a user who allowed the schemas keeps the three switches. The labels of the switches no longer name engines: the tooltip of each switch does.
- Editor: **Enregistrement du texte** (Save of the text), in the **Éditeur SQL** (SQL editor) section of the preferences, sets the delay between the last change of the text and its save, from 0.1 to 10 seconds, 1 second by default, where it was a fixed 0.5 second ([#55](https://github.com/sfaut/prisme/issues/55)).
- Navigator: the primary key and the unique indexes are in bold, as the indexed columns; their note (`PRIMARY KEY`, `UNIQUE`) stays in regular weight ([#54](https://github.com/sfaut/prisme/issues/54)).
- Editors: an editor closed with a blank text is deleted at once, and never appears in the **Rouvrir** (Reopen) menu.
- Layout: a panel that a drag folds or unfolds slides into place, raising the Pivoteur shrinks the editor and the results together, the panels of an editor's view go down to two grid rows, and the side panels share one default and smallest width. A panel's title ends in an ellipsis when its header lacks room.
- Messages: the text that an engine quotes in its message is shown in monospace, its spaces kept, in the banners, the toasts, the exports and the **Vérification** step.

### 💥 Breaking changes

- SQLite connections: **Dossiers autorisés** (Allowed folders), in **Accès aux fichiers** (Access to files), is on for every connection, existing ones included. An `ATTACH` written in SQL, or asked from the navigator, reaches only the files of the allowed folders and those of the connection; SQLite answers "not authorized" for another file. A connection without folders reaches only its own files: add the folders it uses, or turn the switch off.

### 🐞 Bug fixes

- Layout: opening the data explorer showed a horizontal scrollbar for a frame, which made the navigator, the editors and the explorer jump; opening the console did the same with a vertical scrollbar ([#56](https://github.com/sfaut/prisme/issues/56)).
- Running: **Exécuter tout** (Run all) ran a `USE` in parallel with the other reads, so that the queries after it did not follow it. A text with a query that can change the current database now runs in order, on the session's connection.
- SQLite: `CREATE VIRTUAL TABLE` with module arguments other than names (`fts5(a, tokenize = 'porter')`) was refused as a query Prisme cannot parse.
- Badges: the texts of the MySQL, MariaDB and SQLite badges reach the contrast of WCAG AA in light mode, and every badge is centered on the capitals beside it, the same in the navigator and in the connections manager.
- Write switches: `CALL` stays on the row of the procedures.

### 🔒 Security

- MariaDB: `CREATE OR REPLACE TABLE` needs the **DROP TABLE** switch besides **CREATE TABLE**, as it drops the table it replaces with its data: a session without **DROP TABLE** could empty a table.

### ⚙️ Internal improvements

- DuckDB: `duckdb-neo` 0.20001.0 (DuckDB 2.0.1) is added, chosen over `duckdb`, whose public interface reaches neither the data chunks of a result nor the steps of a statement. It sits behind the Cargo feature `duckdb`, on by default, and the continuous integration checks the build without it.
- SQLite: `csv` 1.4.0 is added, for the `csv` module; `rusqlite` gains its features `hooks` and `vtab`.
- Connectors: each concern of an engine stands behind its own contract, the same for every engine, and the contract suite checks each capability an engine declares.
- Dependencies: `@lucide/vue` 1.84.0 → 1.88.0, `@vitejs/plugin-vue` 6.0.11 → 6.1.1, `prettier` 3.10.1 → 3.10.2, `vite` 8.4.0 → 8.4.1, `vue` 3.5.46 → 3.5.47, `vue-eslint-parser` 10.4.2 → 10.5.1, `vue-tsc` 3.3.14 → 3.4.0.

### 📝 Documentation

- README: the DuckDB engine, the files of the navigator and the CSV files of SQLite. The comparison of the SQL engines covers DuckDB 2.0.1, and new notes gather the ideas on the settings, the extensions, the secrets, the summary of a table, the export as Parquet and the logos of the engines.

## v0.16.0 (2026-12-01)

### 🚀 Launch

We are proud to announce Prisme v0.16.0. The object navigator now refreshes itself after a statement that changes the schema, and a `DROP` or a `TRUNCATE TABLE` must name the database of its object: such statements written without it, accepted until now, are refused by default, with a switch per statement in the preferences. Every editor has a name, closed editors stay reopenable for a delay of your choice, the result grid marks the line breaks of its values, and the tabs of the editors and of the results no longer jiggle during a run.

### ✨ New features

- Editor: a `DROP` of a table, an index, a view, a function, a procedure or an event, and a `TRUNCATE TABLE`, are refused when they name their object without its database (`my_db.my_table`), as the current database of the session would resolve it unseen. The refusal gives the reason and how to go around it. **Nom de base obligatoire** (Database name required), in the **Requêtes** (Queries) section of the preferences, has a switch per statement, all on by default; temporary tables are exempt ([#48](https://github.com/sfaut/prisme/issues/48)).
- Navigator: a statement that creates, alters, drops or renames an object makes the navigator read the catalog of the editor's source again, once the batch is over and no transaction is open. The new catalog replaces the old one at once, so the navigator no longer empties and fills again, with its refresh button too; the icon of the source spins meanwhile ([#51](https://github.com/sfaut/prisme/issues/51)).
- Editors: a new editor is named after its connection; a name emptied, or made of blanks only, goes back to it, and the blanks of a name are cleaned ([#49](https://github.com/sfaut/prisme/issues/49)).
- Closed editors: **Purge des éditeurs fermés** (Purge of the closed editors), in the **Éditeur SQL** (SQL editor) section of the preferences, sets how long a closed editor stays reopenable, 1 day by default. The **Rouvrir** (Reopen) menu shows each one on two lines: its name, then its creation, its closing (relative up to yesterday) and the time left before its purge, in the warning color when it is close ([#49](https://github.com/sfaut/prisme/issues/49)).
- Result grid: each line break of a value (`\r\n`, `\n` or `\r`) draws a ↵ marker, in the discreet style of `NULL`, where the cell showed the lines collapsed into spaces ([#50](https://github.com/sfaut/prisme/issues/50)).
- Exports: a downloaded or exported file is named `<tab> YYYYMMDD-HHMMSS.<ext>`, a tab without a name giving `Requête 1 20261201-101500.csv` ([#47](https://github.com/sfaut/prisme/issues/47)).
- Editors: the console of a new editor is closed by default; its state is still kept with each editor.

### 🐞 Bug fixes

- Result tabs: the tabs of the previous batch disappeared when a run was sent, until the server announced the new ones, which made the label of the results flicker. They now stay until the new tabs replace them at once, the pinned ones kept ([#52](https://github.com/sfaut/prisme/issues/52)).
- Editor tabs: the progress dot disappeared when a batch started before the server announced its queries, and the label of the tab moved. A new editor shows a grey, still dot until its first run, and the tab keeps its width ([#53](https://github.com/sfaut/prisme/issues/53)).
- Badges: their text is centered vertically.

### ⚙️ Internal improvements

- Dependencies: `sha2` 0.11.1 → 0.11.3, `@lucide/vue` 1.80.0 → 1.84.0, `reka-ui` 2.11.0 → 2.12.0, `@types/node` 24.19.3 → 24.19.4, `eslint` 10.15.0 → 10.16.0, `eslint-config-prettier` 10.1.8 → 10.1.9, `oxlint` and `eslint-plugin-oxlint` 1.95.0 → 1.96.0, `eslint-plugin-vue` 10.12.1 → 10.13.0, `vite` 8.3.8 → 8.4.0, `vitest` 5.1.1 → 5.1.2.

## v0.15.1 (2026-11-25)

### 🚀 Launch

We are proud to announce Prisme v0.15.1. The object navigator shows the comments of the objects, on demand, and the row counts of SQLite tables, which a connection can keep up to date at the opening of each session. The editor understands the `ANSI_QUOTES` and `NO_BACKSLASH_ESCAPES` modes and the table options of `ALTER TABLE`, and the layout fits in the window at every zoom, without the scrollbar of v0.15.0.

### ✨ New features

- Navigator: **Afficher les commentaires** (Show the comments), a button of its title, shows the comment of each database, table, view, column, index, routine, event and trigger after its line. Hidden by default, the choice is kept with the display of the editor. MySQL and MariaDB give their `COMMENT`s; SQLite, which has none, reads the `--` and `/* */` comments of the `CREATE` statements, where the README says to place them ([#46](https://github.com/sfaut/prisme/issues/46)).
- Navigator: each SQLite table shows its row count, as measured by its last `ANALYZE` ([#43](https://github.com/sfaut/prisme/issues/43)).
- SQLite connections: **Mettre à jour les statistiques** (Refresh the statistics), off by default, runs `PRAGMA optimize` on the files of the connection each time a session opens. The tables that need it are analyzed, which helps SQLite choose its indexes and keeps their row counts up to date. Only the statistics are written, even in read-only sessions; databases in memory and copies of remote databases are left out ([#43](https://github.com/sfaut/prisme/issues/43)).
- Editor: `COMMENT` is colored as a keyword in MySQL and MariaDB, and **Enjoliver** (Beautify) puts it in capitals ([#45](https://github.com/sfaut/prisme/issues/45)).

### 🐞 Bug fixes

- Editor: under the `ANSI_QUOTES` mode, `CREATE TABLE t ("col" INT)` was refused as a query Prisme cannot parse. Under `NO_BACKSLASH_ESCAPES`, `'C:\'` is now a whole string for the splitting, the default limit and the write switches too, as it already was for the highlighting ([#44](https://github.com/sfaut/prisme/issues/44)).
- Editor: `ALTER TABLE t COMMENT = '...'` and the other table options (`ENGINE`, `CHARACTER SET`, `ROW_FORMAT`...) were refused as queries Prisme cannot parse. Each engine has its own list, measured on MySQL and MariaDB ([#45](https://github.com/sfaut/prisme/issues/45)).
- **Enjoliver** (Beautify): in a statement it reads word by word, a keyword that is also the name of a table or a column keeps the case it was typed in ([#45](https://github.com/sfaut/prisme/issues/45)).
- Layout: a vertical scrollbar appeared from a 150% zoom, and a horizontal one with the data explorer open. The panels now always fit in the window, at every zoom, and nothing is clipped any more: a panel too small for its content scrolls it ([#42](https://github.com/sfaut/prisme/issues/42)).

### ⚙️ Internal improvements

- Dependencies: `anyhow` 1.0.104 → 1.0.105, `clap` 4.6.9 → 4.6.10, `rust-embed` 8.13.0 → 8.14.0, `hashbrown` 0.17.1 → 0.17.2, `url` 2.5.8 → 2.5.9, `@lucide/vue` 1.79.0 → 1.80.0, `@types/node` 24.19.2 → 24.19.3; the parser benchmark goes from `sqlparser` 0.63.0 to 0.64.0, the version Prisme pins.

## v0.15.0 (2026-11-24)

### 🚀 Launch

We are proud to announce Prisme v0.15.0. Prisme now queries SQLite: a connection gathers a main database and up to ten attached databases, read from a file, from a web address or kept in memory, with the protocol of each in sight. Connections move to a manager window of their own, the preferences to a single window, and every adjustment of the display is kept in Prisme's database, from the panels to the scroll of a result grid. A write tells what each of its rows became, numbers always show in plain decimal, and a closed session reopens by itself when a query runs.

### ✨ New features

- SQLite sources: **Nouveau › Connexion › SQLite** (New › Connection › SQLite) creates a connection of a **Base principale** (Main database) and of **Bases attachées** (Attached databases), each one an existing file, a new file created on saving, or a database in memory, empty at each session. A location is an absolute path, with `\` or `/`, a `file:///` URL, or the address of a file on a web server (`https://`, `http://`, without an account), which Prisme copies into its data folder, reads read-only and downloads again only when the server says it changed. Other protocols (`s3`, `ftp`...) are refused with a message that names them. The **Bases distantes** (Remote databases) section of the preferences sets the timeouts, the largest size and how long an unused copy is kept.
- SQLite: the **Vérification** (Check) step tests each database (size, journal, read-only; to create; in memory; missing or not a database, with **Le créer** (Create it) and **Retirer** (Remove)); a database that does not open does not prevent saving, and the editor says so in a banner. A database removed from a saved connection is struck through, with **Rétablir** (Restore), until the connection is saved; its file stays on the disk.
- SQLite in the navigator: the schemas of a source (`main`, the attached databases, `temp`), each with its protocol (`file`, `https`, `memdb`...). The **⋮** menu of the source attaches a database **Pour cette session** (For this session) or **Dans la connexion** (In the connection), without closing the session; that of an attached database detaches it for the session or removes it from the connection; that of a database in memory saves it into a new file.
- SQLite queries: the queries of an editor run in parallel and share its databases in memory and its attachments, as do the navigator and the exports. The editor follows the dialect of SQLite (comments, quotes, keywords), the default limit and `LIMIT -1`, transactions with the **Transaction ouverte** (Transaction open) badge, and cancellation. Errors name their SQLite code (**SQLITE_CONSTRAINT_UNIQUE, code 2067**). The CTE and the `IN` clause copied from a result, and the operations on an index of the navigator, are written for SQLite.
- Writes in SQLite: the switches of the preferences apply to SQLite, and the tooltip of each switch names the engines it concerns. Two switches join them, **ATTACH** (`ATTACH` and `DETACH`, allowed even in read-only sessions, the database attached being read-only too) and **VACUUM** (`VACUUM`, `REINDEX`, `ANALYZE` and the pragmas that write in the file). A read-only session opens its databases read-only; the pragmas that only read run freely, and the SQL run at connection accepts the settings of the connection that its field lists.
- Writes: the result tab of a statement without rows says what it did (**3 lignes insérées** (3 rows inserted), **2 lignes modifiées sur 3 trouvées** (2 rows changed out of 3 found), **1 ligne insérée, 1 modifiée, 1 inchangée** (1 row inserted, 1 changed, 1 unchanged), **Table vidée** (Table emptied)), with the id of the first row inserted and the warnings of MySQL and MariaDB, read at once and listed under the summary.
- Connections manager: a window lists the connections on the left, grouped by kind of source, with a filter, and shows on the right the card and the settings of one of them, with its test, its copy (saved password included) and its deletion; the date of the last successful connection is kept. A new connection goes in three steps, and can be saved after a failed test. **Nouveau** (New) gets a menu that creates an editor or a connection.
- Preferences: a single window, its sections listed on its left (profile, language, queries, SQL editor, Pivoteur, console, remote databases), each setting with its description in sight. The account menu opens on the user, then offers **Profil** (Profile) and **Préférences** (Preferences).
- Saved display: the panels of each editor and their sizes, its navigator (open nodes, scroll), the position in its SQL text, the result tab shown, the columns, sort, filter and scroll of each result grid, the theme and the console settings are kept in Prisme's database, and come back after a reload, a reopened editor or another browser. A button of the activity bar (Ctrl-K then 0) brings the display of an editor back to its defaults.
- Navigator: the connections are the roots of the tree, each with the icon of its kind of source, spinning while its catalog arrives. Each table shows the row count estimated by the server (1,3 k, 4,5 M), and the tables of a database sort by name or by row count.
- Pivoteur: the eye of an element of the rows, the columns, the measures or the filters hides it for a while, its settings kept ([#39](https://github.com/sfaut/prisme/issues/39)). The settings of a measure and of a filter move into its menu, with their current value and submenus of fields; the tab joins the usual separators of a `GROUP_CONCAT`.
- Sessions: running a query on a closed session opens a new one, then runs it, and a session reopens on the last current database of its editor ([#41](https://github.com/sfaut/prisme/issues/41)).
- Saved results: on opening, the result tabs show at once, the one in front read first, and their rows arrive in the background, the editor usable meanwhile.
- Tooltips: a title starting with a verb, the keyboard shortcut on its own line, then a subtle description; those that repeated the top bar are gone.

### 🗑️ Removed features

- The **Sources de données** (Data sources) and **Notebooks** roots of the navigator, its title menu and its add button: connections are added from **Nouveau** (New) or the account menu, in the connections manager.

### 🐞 Bug fixes

- Editor: `SHOW [EXTENDED] [FULL] {COLUMNS | FIELDS}` has every keyword colored; MariaDB, which refuses `EXTENDED`, gets `FULL` and `FIELDS` only ([#40](https://github.com/sfaut/prisme/issues/40)).
- Numbers: MySQL and MariaDB sent some `DOUBLE`s in scientific notation (`1e20`); every number now shows in plain decimal, whatever the engine.
- The top bar showed **Synchronisé** (Synchronised) while a change of the display was still waiting for its save.
- A menu removed while open, as **Retirer** (Remove) of a Pivoteur element does, left the next element's menu opening by itself.
- The focus ring of a field at the edge of a panel was clipped, and the text of the small fields touched it.

### ⚙️ Internal improvements

- Engine contracts: the server only knows the traits of a connector (driver, session, rows, catalog, cancellation) and its capabilities, given by a registry; MySQL and SQLite implement them, checked by a contract suite run on every engine. The locations of the databases held in files are read by a provider per protocol (`file`, `http`, `https`, `memory`), and the splitter and the editor read the lexical rules of each dialect.
- Internal database: migrations 0029 to 0042. The connections are stored by family of settings (`connection_servers`, `connection_files`, `connection_probes`), with reference tables of the engines, flavors, protocols and kinds of write; the outcome of a write, the warnings read, the display of the editors, of the users and of the result grids, and the last database of an editor are saved.
- API: `GET /api/engines` (engines, flavors and capabilities), `GET /api/dialects/{flavor}/syntax`, `POST /api/connections/{id}/copies`; connection settings tagged by their family (`server`, `files`).
- Interface: three radius roles in the theme (tab, control, overlay), checked by a test; the flavor and protocol pills share their dimensions and font.
- Dependencies:
  - added: `reqwest` 0.13.5 (web files, TLS by `rustls`), `url` 2.5.8, `httpdate` 1.0.3 and `sha2` 0.11.1, for the databases read from a web server;
  - `@lucide/vue` 1.77.0 → 1.79.0, `eslint-plugin-oxlint` 1.94.0 → 1.95.0, `npm-run-all2` 9.0.4 → 9.1.0, `oxlint` 1.94.0 → 1.95.0, `rusqlite` 0.41.1 → 0.43.0 (SQLite 3.54.1), `rusqlite_migration` 2.7.0 → 2.9.0;
  - `typescript` stays at 6.0: TypeScript 7.0.2 is still not supported by `vue-tsc` and `typescript-eslint`.

### 📝 Documentation

- README: SQLite databases, writes and transactions in SQLite, the cache of the remote databases.
- Developer guide: the SQLite engine, the connections in the internal database, adding an engine and adding a protocol, the saved display; the behaviours of SQLite measured in `docs/SQL-COMPARISON.md`.

## v0.14.1 (2026-11-20)

### 🚀 Launch

We are proud to announce Prisme v0.14.1. On a large result, the Pivoteur no longer blinks while its figures update: the table changes in place, without emptying between two computations, and the status bar no longer flashes at each update.

### 🐞 Bug fixes

- Pivoteur: on a large result, the table emptied for a moment at each update of its figures, during the reception of the rows as after a change of the configuration or a sort. Its new values now replace the previous ones at once.
- Pivoteur: the status bar showed **Calcul…** (Computing…) at each update, moving its other texts. It now shows it only once a computation has lasted half a second.

### ⚙️ Internal improvements

- Worker of the Pivoteur: a computation carries the area the table draws, and its answer gives the values of that area with the new table.
- Dependencies:
  - `@lucide/vue` 1.76.0 → 1.77.0, `clap` 4.6.8 → 4.6.9, `vue` 3.5.45 → 3.5.46;
  - `rusqlite` stays at 0.41.1: `rusqlite_migration` 2.7.0 does not accept 0.43.0 yet; `typescript` stays at 6.0: `typescript-eslint` still requires a version below 6.1.

## v0.14.0 (2026-11-20)

### 🚀 Launch

We are proud to announce Prisme v0.14.0. Each editor's tab now has an activity bar, which opens and closes its panels with a click or a Ctrl-K chord, and its own console, which shows only what this editor does. A single query stops from its result tab, keeping the rows already received, and the editor's tab shows the progress of its last run. Tabs, the top bar and the panels get a lighter look.

### ✨ New features

- Activity bar: on the left edge of each editor's tab, one button per panel, **Navigateur d’objets** (Object navigator), **Éditeur** (Editor), **Résultat** (Result), **Pivoteur**, **Explorateur de données** (Data explorer) and **Console**, opens or closes it; a closed panel takes no room. Ctrl-K (Cmd-K), then N, E, R, P, X or C, does the same from the keyboard. **Répartir les volets** (Share the panels), at the bottom of the bar or Ctrl-K then =, gives the open panels equal heights, and the side panels and the console their default size. The tooltips of the bar name the panel and give its shortcut, on the right of the button.
- Panels: the editor, the results and the Pivoteur each stand under a header with their title, like the other panels. They open and close with a short animation, unless reduced motion is asked. Dragging a line below the smallest size of its panel closes it.
- Console: each editor has its own console, at the bottom of its tab. It shows the queries of its session, of its object navigator and of its full exports, the messages written for it, and the notifications shown while it was on screen. **Tous les éditeurs** (All the editors) shows those of every editor, with the queries sent outside the editors (connection test). **Effacer** (Clear) clears what the console shows.
- Results: while a query runs or waits for its turn, its result tab shows a stop button. The query stops alone, and the other queries of the run go on. Stopped during the reception, the result keeps the rows received, marked **Résultat tronqué** (Truncated result), for the grid, the exports and the Pivoteur; stopped before its first row, the tab reads **Requête arrêtée.** (Query stopped.).
- Console: the history shows a query stopped by the user as **arrêtée par l’utilisateur** (stopped by the user), in the warning color, apart from the failures.
- Editors: the tab of an editor shows the progress of its last run, with a dot and a bar, as a result tab does: running, done, stopped or failed.
- A new editor starts its object navigator and its data explorer from their default sizes.
- Top bar: **Nouveau** (New), which opens an editor, moves to its right, in the primary color, and the theme is chosen with a switch of three icons: light, system and dark.
- Tabs: the editor, result and console tabs share one look, a lightly rounded pill, the active one on a light background, with a line between two inactive tabs. Renaming a tab keeps the size of its label, and the field follows the name typed.

### 🗑️ Removed features

- The fold buttons of the panels' headers, the rails of the closed panels and the double click on the lines between panels: the activity bar opens and closes the panels.

### 🐞 Bug fixes

- The focus ring of the field that renames a tab showed cut at the top and bottom, at a 100 % display scale.

### 🔒 Security

- Development tools: `typescript-eslint` 8.73.0 takes `minimatch` 11, patched for [GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249). The advisory remains for `js-beautify`, a dependency of the test tools that requires `minimatch` 10, as does [GHSA-3g3m-2fjr-6pw4](https://github.com/advisories/GHSA-3g3m-2fjr-6pw4) of `glob`; nothing reaches the executable.

### ⚙️ Internal improvements

- Internal database: each query of the history and each line of the debug log records its editor (migration 0028), and a query stopped by the user is marked as such (migration 0027, which also marks the stops already saved).
- API: the catalog of a connection (`?editor=`), a full export and a notification of the interface (`editor_id`) name the editor whose console receives them; the history and the debug log are read and cleared per editor (`?editor=`).
- Dependencies:
  - `@lucide/vue` 1.73.0 → 1.76.0, `clap` 4.6.7 → 4.6.8, `eslint-plugin-oxlint` 1.93.0 → 1.94.0, `oxlint` 1.93.0 → 1.94.0, `vitest` 5.1.0 → 5.1.1;
  - `rusqlite` stays at 0.41.1: `rusqlite_migration` 2.7.0 does not accept 0.43.0 yet; `typescript` stays at 6.0: `typescript-eslint` still requires a version below 6.1.

### 📝 Documentation

- README: the activity bar and its shortcuts, the console of each editor, the stop of a single query, the progress on the editor's tab, the new top bar.
- Developer guide: the layout of the view of an editor, the chords, the console per editor in the API, the tabs and the tooltips with a shortcut.

## v0.13.0 (2026-11-16)

### 🚀 Launch

We are proud to announce Prisme v0.13.0. The Pivoteur no longer waits for the end of the query: its table follows the rows as they arrive, at a pace you set. Each editor now has its own object navigator and data explorer, under tabs that span the whole width, with the console below them. The result grid copies its selection as an `IN` clause, and Alt+click on its corner inverts the selection.

### ✨ New features

- Pivoteur: the table is computed from the first rows received, then follows the reception, computed again at most once per delay, and a last time at the end of the query. Until then, its status bar reads `Calcul partiel : 334 894 lignes reçues` (Partial computation: rows received), and the list of the values of a filter says that it holds the values of the rows received when it opened. The zones stay editable during the reception, and a reception of 1 million rows takes as long with the Pivoteur open as folded.
- **Paramètres** (Settings): **Mise à jour du Pivoteur** (Update of the Pivoteur), the shortest delay between two computations of its table during the reception, from 0.2 to 60 seconds, 1 by default.
- Editors: each editor has its own object navigator and data explorer. The navigator keeps, for its editor, the rows you opened, its scroll, whether it is folded and its width; the explorer follows the grid of its editor, with its own search. A new editor starts from the last layout you gave. The source of the editor shows in bold in its navigator.
- Layout: the editors' tabs span the whole width, above the navigator, the editor and the explorer; the console sits under them, across the whole width, and its line goes without a grip.
- Result grid: Alt+click on the top left corner inverts the selection, selecting everything without a selection and nothing when everything is selected; a plain click still selects everything ([#37](https://github.com/sfaut/prisme/issues/37)).
- Result grid: the export menu offers **Sélection en clause IN** (Selection as an IN clause), copied or written at the editor's cursor. One column gives its values on one line, several columns one row constructor per line, as literals of the server's dialect; a repeated value is written once, and `NULL` is left out of a single column ([#38](https://github.com/sfaut/prisme/issues/38)).
- Results: while a query runs, the result space shows **Calcul en cours…** (Computing) with a spinner, its status bar kept at the bottom; the messages of the Pivoteur are centered in its space.

### 💥 Breaking changes

- Prisme no longer moves the display preferences saved by v0.11.0 and earlier: an installation updated from v0.11.0 or earlier straight to v0.13.0 starts from the default sizes, folds, filters and theme. An installation started once with v0.12.0 keeps its preferences.

### 🐞 Bug fixes

- Pivoteur: the precision **Année** (Year) takes the year of the date. It took the year of the ISO week: under year > month, part of December fell under the next year, and 2027-01-01 under 2026. The week keeps its ISO year (2026-S53 for 2027-01-01).
- Result grid: a column header shows as selected only when its whole column is, and a row number when its whole row is; a header used to show as selected as soon as its cell of the first row was.
- Folded results draw one line under their tab bar; two lines side by side showed as one line twice as thick.
- A number field emptied, or holding a number still being typed (`2.` on the way to `2.5`), keeps what is typed; it used to show `0` at once.

### 🔒 Security

- Development tools: `eslint` 10.15.0 takes `minimatch` 11.0.8, patched for [GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249). The advisory remains for the other development tools that require `minimatch` 10, as does [GHSA-3g3m-2fjr-6pw4](https://github.com/advisories/GHSA-3g3m-2fjr-6pw4) of `glob`; nothing reaches the executable.

### ⚙️ Internal improvements

- Engine of the Pivoteur: its store and its derived forms (dictionaries, exact numbers, date levels, ranks) grow with the rows appended, and the engine keeps the state of its last table, to which an update adds only the new rows. Exact numbers stay on 64 bits while they fit, and the codes of a dictionary on 1, 2 or 4 bytes: at 10 million rows, the peak of memory of the engine goes from 4.16 to 3.67 GB.
- Benchmark `bench/streaming`: the engine following the reception, its speed and its memory (`streaming-memory`).
- Dependencies:
  - `@codemirror/lint` 6.9.7 → 6.9.8, `@lucide/vue` 1.72.0 → 1.73.0, `@tsconfig/node24` 24.0.5 → 24.0.6, `@vitejs/plugin-vue` 6.0.10 → 6.0.11, `@vue/test-utils` 2.5.1 → 2.6.0, `eslint` 10.14.0 → 10.15.0, `jsdom` 31.0.0 → 31.0.1, `prettier` 3.9.10 → 3.10.1;
  - `rusqlite` stays at 0.41.1: `rusqlite_migration` 2.7.0 does not accept 0.43.0 yet; `typescript` stays at 6.0: `typescript-eslint` still requires a version below 6.1.

### 📝 Documentation

- README: the Pivoteur following the reception and its setting, the navigator and the explorer of each editor, the layout of the tabs and of the console, the inverted selection and the `IN` clause, the year of the precision **Année**.
- Developer guide: the stages of a table during the reception, the setting in the API, the measure of the memory of the engine.
- Performances: chapter 17, the streaming of the rows to the Pivoteur, with the measures of the engine and of a real reception.

## v0.12.0 (2026-11-11)

### 🚀 Launch

We are proud to announce Prisme v0.12.0. The Pivoteur shows a measure as a share of the total of its line or of its column, and the result grid unselects or toggles the cells you click or drag over. The panels now stand in Prisme's own splitters, whose lines stay sharp at every display scale. A new installation answers on <http://prisme.localhost:10000>.

### ✨ New features

- Pivoteur: `COUNT`, `SUM` and `AVG`, with or without `DISTINCT`, show each value as its percentage of the total of its line or of its column, with 0 to 6 decimals, written `12.5 %`. A total of 0 or `NULL` gives `NULL`; a sort follows the shares, a filter the values ([#35](https://github.com/sfaut/prisme/issues/35)).
- Result grid: a Ctrl+click or a drag started on a selected cell unselects the cells it covers; started on an unselected cell, it still adds them. Alt+click or drag toggles the cells. The frame, the copy, the export and the counts only keep the cells left selected ([#36](https://github.com/sfaut/prisme/issues/36)).
- Splitters: each line follows the pointer exactly and keeps the size where you leave it; the keyboard moves it too (arrows, Home, End, and Enter to fold or unfold), with the size read out by screen readers. In an editor, folded results go down against the Pivoteur and leave their room to the others.
- Prisme announces its interface at `http://prisme.localhost:<port>`, an address of its own in the browser, apart from the other tools served on `localhost`; `127.0.0.1` still answers.
- `prisme --help` fits the terminal, 120 columns at most; its lines used to run up to 205 columns.

### 💥 Breaking changes

- A new installation listens on port 10000, instead of 8484; an existing one keeps its port, which `prisme --setup` changes.
- The browser keeps the display preferences (sizes, folds, filters, theme) per address: opened at `prisme.localhost`, Prisme starts from the default ones. The sizes of the panels saved by v0.11.0 and earlier, in percent, are not read again: each panel starts once from its default size.

### 🐞 Bug fixes

- The lines between the panels stay one pixel thick at a display scale of 125 % or 150 %, at rest and while dragged; some positions drew them two pixels thick.

### ⚙️ Internal improvements

- The splitter of Reka UI makes way for Prisme's own (`web/src/components/split/`): its six workarounds and four upstream ticket drafts go away. Reka UI stays for its other components.
- The components of the interface are named and grouped by area (navigator, editor, result, Pivoteur, console, explorer, top bar); the stores and the keys of the local storage follow, as `prisme.<area>.<setting>`. The interface moves the keys of v0.11.0 and earlier once, as it starts.
- The guard of the requests accepts every name under `.localhost`, which browsers resolve to this machine.
- Releases: each executable job builds the interface it embeds; the run no longer uploads the interface as an artifact.
- Dependencies:
  - `rusqlite` 0.40.2 → 0.41.1, `rusqlite_migration` 2.6.0 → 2.7.0, `sqlparser` 0.63.0 → 0.64.0 (still pinned, every workaround kept), `clap` 4.6.7 gains its `wrap_help` feature;
  - `@lucide/vue` 1.70.0 → 1.72.0, `@tailwindcss/vite` and `tailwindcss` 4.3.4 → 4.3.5, `json-p3` 3.0.2 → 3.0.3, `vite` 8.3.6 → 8.3.8, `eslint-plugin-vue` 10.12.0 → 10.12.1, `vue-eslint-parser` 10.4.1 → 10.4.2, `oxlint` and `eslint-plugin-oxlint` 1.90 → 1.93;
  - `rusqlite` stays at 0.41.1: `rusqlite_migration` 2.7.0 does not accept 0.42.0 yet; `typescript` stays at 6.0: `typescript-eslint` still requires a version below 6.1.

### 📝 Documentation

- README: the shares of a total, the cells unselected or toggled, the keyboard on the lines between the panels, "editor" in place of "cell", the address `http://prisme.localhost:10000` and the port 10000.
- Developer guide: Prisme's splitters, the names and folders of the components, the keys of the local storage, the entry page and the public files of the interface, the development interface at `http://prisme.localhost:5173`.
- `docs/upstream/`: the four drafts about the splitter of Reka UI removed; the two `sqlparser` drafts checked again on 0.64.0.

## v0.11.0 (2026-11-06)

### 🚀 Launch

We are proud to announce Prisme v0.11.0. The Pivoteur joins the values of each group into one text with `GROUP_CONCAT`, with the settings of MariaDB and a length you set. Its list of columns and its zones take the width you give them, and its menus show the aggregate and the precision chosen.

### ✨ New features

- Pivoteur:
  - `GROUP_CONCAT(col)` joins the values of a measure into one text, on any column: it is the text aggregate of the group **Agrégat** (Aggregate) of the menu of a measure ([#34](https://github.com/sfaut/prisme/issues/34)). Its settings open in a panel beside the measure, and **Réglages…** (Settings) in its menu opens them again: **Valeurs distinctes** (`DISTINCT`), **Ordre** (`ORDER BY`) by keys on any column of the result, each one `ASC` or `DESC`, a separator, `, ` by default, `LIMIT` and `OFFSET`. The zones and the table write it in full: `GROUP_CONCAT(DISTINCT ville ORDER BY montant DESC SEPARATOR ' | ' LIMIT 5 OFFSET 1)`. A text longer than its limit is cut between whole values and ends with the number of values left out, `Lille, Nice, …(2)`; the limit, 1,000 bytes by default, is a new setting of **Paramètres** (Settings), from 100 to 1,048,576 bytes. Its dates take a precision, as those of `COUNT(DISTINCT)`, `MIN` and `MAX` do. It gives no filter for now;
  - the list of the columns and the zones each take the width set by the line on their right, the table taking the rest; a double click on the line gives back the default width, and each result tab keeps its widths ([#32](https://github.com/sfaut/prisme/issues/32));
  - the menu of an element highlights the aggregate and the precision chosen, which keep their icon, and screen readers announce them as checked ([#33](https://github.com/sfaut/prisme/issues/33)).

### 🐞 Bug fixes

- The lists of choices take the width written for them: the theme of the top bar, the row limit of a cell and the lists of **Paramètres** keep one width whatever the choice shown; they used to follow its length.

### ⚙️ Internal improvements

- Dependencies:
  - `@lucide/vue` 1.69.0 → 1.70.0, `vue` 3.5.44 → 3.5.45, `jsdom` 30.1.3 → 31.0.0;
  - `rusqlite` stays at 0.40.2: `rusqlite_migration` 2.6.0 does not accept 0.41.1 yet; `typescript` stays at 6.0: `vue-tsc` and `typescript-eslint` do not support TypeScript 7 yet; `oxlint` stays at 1.90: `eslint-plugin-oxlint`, released with it, has no 1.91 yet.
- The internal database keeps the longest text of a `GROUP_CONCAT` among the settings of a user (migration 0025).
- The engine of the Pivoteur joins the texts of a `GROUP_CONCAT` in one reading of the rows, its totals included, and stops growing a text once it is full.
- Releases: the executables are built as soon as the interface is built, without a Rust cache that no run read; the push of a version no longer runs the checks that its release runs; the locks of the benchmarks follow the version.

### 📝 Documentation

- README: `GROUP_CONCAT` and its settings, the widths of the sections of the Pivoteur, the choices highlighted in its menus.
- Developer guide: the settings of a `GROUP_CONCAT` in the request of the engine and in the settings API; the workaround of a splitter of Reka UI mounted hidden; the measured time of the build of a release.
- `docs/SQL-COMPARISON.md`: the edge cases of `GROUP_CONCAT`: a window beyond the values, `LIMIT 0`, `NULL` values and keys, the cut of MySQL in bytes.
- `docs/upstream/`: a ticket draft for Reka UI (a splitter mounted hidden).
- `docs/ROADMAP-PIVOTER.md`: `GROUP_CONCAT` brought forward from lot 3, as the text aggregate of the menu.

## v0.10.0 (2026-11-05)

### 🚀 Launch

We are proud to announce Prisme v0.10.0. The Pivoteur grows into a full pivot table: filters on the values of a column and on the groups of a measure, with the conditions of ANSI SQL, sorts by labels and by values, compact, outline and tabular layouts with their totals, columns that each take their width, and dates down to the microsecond. The object navigator lists the references of a table, a result of several million rows no longer stops Prisme, and a slow result shows its rows as they arrive.

### ✨ New features

- Object navigator: a **Références** folder (References), after the foreign keys of a table, lists the foreign keys of every database that point to it, one line per key: `id ← orders.customer_id`, `(country, code) ← address (country, region_code)` for a composite key, the database named when it is another one ([#29](https://github.com/sfaut/prisme/issues/29)).
- Pivoteur:
  - a zone **Filtres** (Filters): a column keeps the rows by its values, a measure keeps the groups of a level of either axis. The settings of a filter open beside it, with twelve conditions read as ANSI SQL reads them (**Dans la liste** `IN`, **Hors de la liste** `NOT IN`, `=`, `<>`, `<`, `<=`, `>`, `>=`, **Entre** `BETWEEN`, **N’est pas entre** `NOT BETWEEN`, **Est NULL**, **N’est pas NULL**), a list of the values with a search, and a precision for the dates. The table is computed from the rows that remain, so its totals add up;
  - sorts: the ▲▼ button of a level sorts its labels, the ⇅ button of a column header ranks the lines by its values, that of a line label ranks the columns by its own; the hierarchy stays, and a total stays last;
  - **Disposition** (Layout), in the header of the panel: lines in **Compact**, **Plan** (Outline) or **Tabulaire** (Tabular) form, **Répéter les libellés** (Repeat the labels), and for each axis its grand total and the subtotal of each level;
  - each column of the table takes its own width: a drag of the right edge of its header, a double click to fit it to its content, a second one to give back its default width. By default, a column of values takes the width of its longest text;
  - a column can be placed several times, in a zone and on both axes (`d (Année)` in the columns, `d (Mois)` in the lines);
  - **Retirer** (Remove) in the menu of each element;
  - a `datetime` column offers, right after **Date**, **Horodatage** (Timestamp, formerly **Date et heure**), then its time truncated to the hour, the minute, the second, the millisecond or the microsecond, as `DATE_TRUNC` does; a date written without a time falls at midnight;
  - `COUNT(DISTINCT)`, `MIN` and `MAX` of dates take a precision: `COUNT(DISTINCT vendue_le (Mois))` counts the months, `MIN(vendue_le (Mois))` gives the first one;
  - the sorts, the filters, the layout and the widths are saved with the tab.

### 💥 Breaking changes

- Pivoteur: an error of calculation, such as a sum that overflows, empties the table, and its message gives the value and its row; the table used to keep its last computation. Under a precision, a date outside of the calendar (`0000-00-00`, `2026-03-00`, a year outside of 0001 to 9999) stops the computation when a row taken into account holds it; it used to keep its year, its quarter and its month. The filter of the grid, or a filter of the Pivoteur, leaves its rows out.

### 🐞 Bug fixes

- A query of several million rows no longer stops Prisme with "memory allocation of 1073741824 bytes failed" ([#31](https://github.com/sfaut/prisme/issues/31)). The rows of a result are saved in chunks of 10,000 rows as they arrive, and read back chunk by chunk after a reload, with the progress of the reading. A result is kept whatever its size: at 10 million rows, the server peaks at 0.06 GB instead of 10.8 GB.
- A result that arrives slowly shows its rows as they arrive. A batch of rows leaves as soon as the database server pauses, once it weighs 1 MB, or after 20 ms for the first one and 100 ms for the next ones; it used to wait for 50, then 500 rows, and heavy rows made messages of 50 MB.
- Pivoteur: the cursor no longer blinks to "forbidden" while an element is dragged over the zones, and an element released between two zones no longer leaves its zone.
- The band and the grip of a splitter, and the band of a column resize handle, stay centered on their line at every display scale, during a drag too; the band lit under the pointer is narrower, and the width grabbed stays the same.
- The rails of the folded panels all have the same thickness, a whole number of screen pixels at 100, 125 and 150 %, and hovering near a splitter no longer darkens the rail beside it nor shows its tooltip.
- The Pivoteur lines up with the results: the same margin under its status bar, the same gap above it, and a single line on the left of its first column.

### ⚙️ Internal improvements

- Dependencies:
  - `@lucide/vue` 1.66.0 → 1.69.0, `tailwindcss` and `@tailwindcss/vite` 4.3.3 → 4.3.4, `vite` 8.3.5 → 8.3.6, `vitest` 5.0.5 → 5.1.0;
  - `rusqlite` stays at 0.40.2: `rusqlite_migration` 2.6.0 does not accept 0.41.1 yet; `typescript` stays at 6.0: `vue-tsc` and `typescript-eslint` do not support TypeScript 7 yet; `oxlint` stays at 1.90: `eslint-plugin-oxlint`, released with it, has no 1.91 yet.
- The internal database keeps the rows of a result in chunks (migration 0024), and a WebSocket that reattaches receives them a chunk at a time.
- The engine of the Pivoteur filters, sorts and lays out its table, and gives the lengths of its texts with each table: a sort, a layout or a width draws the table again without computing it.
- A test fails on any box drawn one line wide: every line of the interface is a border.
- New benchmarks: the default widths of the Pivoteur (`bench/widths`) and the batches of rows (`bench/batches`); that of the saved results reads the chunks.

### 📝 Documentation

- README: the **Références** folder; the filters, the sorts, the layout, the widths and the precisions of the time of the Pivoteur.
- Developer guide: the drawing of the lines at a display scale that is not whole, with the limit of the sticky header rows in Chrome; the workarounds of the splitter of Reka UI.
- `docs/PERFORMANCES.md`: the references of a table, the default widths of the Pivoteur, the batches of rows, the rows saved in chunks.
- `docs/SQL-COMPARISON.md`: `BETWEEN`, `NOT IN`, `HAVING` on a total and on `NULL`, the lengths of `CAST`, `DATE_ADD` and `STRING_AGG`.
- `docs/QUESTIONS.md`: a splitter of Prisme's own in place of Reka UI's, postponed.
- `docs/upstream/`: ticket drafts for Chromium (shifted lines of a sticky row) and Reka UI (size of a panel in pixels).
- `docs/ROADMAP-PIVOTER.md`: the decisions on the filters, and the review of the Pivoteur against ANSI SQL.

## v0.9.0 (2026-11-02)

### 🚀 Launch

We are proud to announce Prisme v0.9.0. This version brings the **Pivoteur**, a pivot table of the result shown, computed in the page without any query: rows, columns, nine aggregates with their subtotals and totals, names, precisions of the dates, and a configuration saved with its result tab. A result can also be exported as a CTE for MySQL or MariaDB, and a large result arrives about three times faster.

### ✨ New features

- **Pivoteur** (pivot table), a panel under the results of a cell, folded at first:
  - it works in the page, on the rows received and after the filter of the grid: no query goes to the server, and a folded panel computes nothing;
  - the panel shows the columns of the result, with a search by name, the zones **Lignes**, **Colonnes** and **Mesures** (Rows, Columns, Measures), and the table in compact form, with its subtotals and grand totals, which scrolls on both axes; a bar gives the rows taken into account, the groups and the duration of the computation;
  - a column enters a zone by a drag, or by the **+** button of its line; an element moves by a drag, framing in blue each zone it passes over, and leaves its zone when released outside the zones;
  - the measures are `COUNT(*)`, `COUNT(col)`, `COUNT(DISTINCT col)`, `SUM(col)`, `SUM(DISTINCT col)`, `AVG(col)`, `AVG(DISTINCT col)`, `MIN(col)` and `MAX(col)`; sums and averages of integers and decimals are exact, and a total reads the rows of its whole group;
  - a column dropped into the measures takes `COUNT(*)` for a primary key, `COUNT(col)` for a foreign key, `SUM(col)` for another number, and `COUNT(col)` otherwise;
  - an element takes a name by its menu, **Nommer…** (Name), or a double click on its label, shown in its zone and in the table;
  - the menu of a level of dates sets its **Précision** (Precision): **Année** (ISO year), **Trimestre** (Quarter), **Mois** (Month), **Semaine** (ISO week) and **Date**;
  - the configuration is saved with its result tab: it survives a page reload and a refresh, and a new run carries it over to the new tabs; an element follows its column by name, and the element of a lost column leaves its zone.
- Export as a CTE ([#30](https://github.com/sfaut/prisme/issues/30)): the selection, or the displayed result, becomes a `WITH` query that gives its rows back with their types, for MySQL from 8.0.19 or for MariaDB. It can be saved as a `.sql` file, copied, or written after the last query of the editor, in the dialect of its server, without running it. Strings follow the `NO_BACKSLASH_ESCAPES` mode of the session.
- The download button becomes **Exporter** (Export), right of the result tabs, beside the refresh and filter buttons, and its menu gathers its choices under **Fichier**, **Presse-papiers** and **Éditeur** (File, Clipboard, Editor) ([#30](https://github.com/sfaut/prisme/issues/30)). Every filter button reads **Filtrer** (Filter).
- The editor, the results, the Pivoteur and the console can all be folded at once, and folding one leaves the others as they are.

### 🐞 Bug fixes

- A large result no longer saturates the page. Its last rows arrive after 9.0 to 13.5 s for 1 million rows, against 23.5 to 37.8 s, and the page is busy for 9.1 to 12.3 s of it, against 23.7 to 38.4 s: the grid places its rows itself and grows its view in place, and the progress bar of a tab grows by a transform.

### ⚙️ Internal improvements

- Dependencies:
  - `@tanstack/vue-virtual` 3.13.49 removed: its cost per update followed the rows received, quadratic over a reception; the grid now computes the rows to draw from its scroll position;
  - `testcontainers-modules` 0.15.0 removed, replaced by the servers of `compose.yaml`: one set of servers for the tests, the screenshots and the measures, on every supported version;
  - `serde_json` 1.0.154 added to the tests of `prisme-connectors`, to read the reference files of the exports;
  - `@lucide/vue` 1.64.0 → 1.66.0, `eslint` 10.13.0 → 10.14.0, `vue-tsc` 3.3.13 → 3.3.14;
  - `rusqlite` stays at 0.40.2: `rusqlite_migration` 2.6.0 does not accept 0.41.1 yet; `typescript` stays at 6.0: `vue-tsc` and `typescript-eslint` do not support TypeScript 7 yet.
- The engine of the Pivoteur lives in three new crates: `prisme-store` (the rows of a result in columns), `prisme-pivot` (groups, measures, totals) and `prisme-web-engine`, its WebAssembly side, run in a Worker of the page. The build of the interface compiles it, with the `wasm32-unknown-unknown` target pinned by `rust-toolchain.toml`.
- The metadata of a result name the table and the column each of its columns reads, and flag the columns of a primary key.
- The tests on real servers run on the development servers of `compose.yaml`.
- New benchmarks: engine of the Pivoteur (`bench/pivot`), its parser (`bench/parser`), saved results (`bench/reload`), reception of a result (`bench/store`), and the comparison of the SQL engines (`bench/sql`).

### 📝 Documentation

- README: the Pivoteur; the export as a CTE and the **Exporter** button.
- Developer guide: the parts of the Pivoteur and the stages of a table; the development servers; the advisories known on the development tools.
- `docs/SQL-COMPARISON.md`: the behaviours of the SQL engines compared, each measured or sourced.
- `docs/PERFORMANCES.md`: the engine of the Pivoteur, the saved results, the reception of a result and its updates of the interface, `sqlparser` compiled to WebAssembly.
- `docs/DROPPED-DEPENDENCIES.md`: the dependencies dropped, what each one served and why it left.
- `docs/ROADMAP-PIVOTER.md`: the steps of the Pivoteur.

## v0.8.0 (2026-10-29)

### 🚀 Launch

We are proud to announce Prisme v0.8.0. This version downloads results as CSV files that Excel in French opens with a double click: the selection or the displayed result, built in the page, and the full result of a query, run again by the server without Prisme's row limit, however many rows. An exports manager in the top bar follows the full exports, tells when a file is ready, and keeps the files until you remove them. The interface is redrawn on Tailwind's default scales and palette, and every keyword of the transaction statements is highlighted.

### ✨ New features

- Download as CSV for Excel in French (UTF-8 with a BOM, `;` as separator), with the download button right of the bar under the grid:
  - the selection, or the displayed result without one, sorted and filtered as on screen, its columns in the displayed order; the menu says which one it downloads, with its size;
  - `NULL` is an empty field and an empty string `""`; decimal numbers take the decimal comma, so that Excel reads them as numbers; columns sharing a name refuse the download;
  - the file is built in the page by chunks of rows: a large result does not freeze the interface.
- Full export, **Résultat complet en CSV (requête relancée)** (Full result as CSV, query run again) in the same menu:
  - the server runs the query again as written, without Prisme's row limit (a `LIMIT` you wrote still applies), and writes its rows to a file of the `exports` folder of your data as they arrive, however many rows;
  - only reads can be exported, on a read-only connection of its own, on the current database of the editor; the columns keep their displayed order;
  - the query shows in the history of the console, under the **Export** action.
- Exports manager, a button of the top bar, with a dot that pulses while an export runs:
  - each export shows its state in a colored badge (**en cours**, **prêt**, **échoué**, **arrêté**, **interrompu**: running, ready, failed, stopped, interrupted), its rows, the size of its file, its duration and its throughput, followed live; the completed share too, when the total is known in advance;
  - a message tells when a file is ready, with a **Télécharger** (Download) button; a failure gets an error message;
  - a running export can be stopped: its query stops on the server at once; the file of an ended export can be downloaded, partial for a stopped, failed or interrupted one;
  - **Retirer** (Remove) deletes an export with its file; nothing is deleted automatically, and the head of the manager shows the room the files take; a file deleted outside Prisme gets a **fichier manquant** (missing file) badge, and the files no export references are counted apart, with a **Retirer** button of their own;
  - an export running when Prisme stops shows as **interrompu** (interrupted) at the next start, with the rows of its partial file;
  - warnings tell of more rows than Excel opens (1,048,576) and of the cause of a failure.
- SQL editor: every keyword of the transaction statements is highlighted, and **Enjoliver** (Beautify) puts it in capitals: `START TRANSACTION ... WITH CONSISTENT SNAPSHOT`, `READ ONLY`, `COMMIT WORK AND NO CHAIN`, the savepoints, `SET GLOBAL | SESSION TRANSACTION ISOLATION LEVEL ...` and the XA statements ([#28](https://github.com/sfaut/prisme/issues/28)).
- Results: the user filter belongs to its result tab, kept by a refresh and when a session resumes; a query in error can be refreshed.
- Object navigator: each column has a single icon that tells its key: a key for the primary key, a link for a foreign key.
- Look:
  - the interface follows Tailwind's default scales, at 75% of the browser's text size, and its palette, in light and dark;
  - each icon keeps one size wherever it appears, and the scrollbars are a little wider;
  - the split lines are one screen pixel thick, whatever the scale of the screen and the size of the window;
  - the status under the grid is a bar of items; the rows of the console take the height of their text; the top bar has more room;
  - the data explorer is wide enough, at its smallest, for its header on one line.

### 🐞 Bug fixes

- The data explorer, and the editor and the results of a cell, no longer reopen at their smallest size after a reload. The layouts saved by the previous version start again once from their default sizes.
- **Enjoliver** (Beautify) keeps the space after an operator that follows a non-reserved keyword used as a name: `start = 1`, `temporary = 1`, `END + 1` ([#28](https://github.com/sfaut/prisme/issues/28)).
- The JSONPath search of the data explorer finds a very large number of nodes (a million measured), where it reported too many results beyond about 200,000; `$.a-b` is refused, as RFC 9535 writes it `$['a-b']`.

### ⚙️ Internal improvements

- Dependencies:
  - `tokio-util` 0.7.20 added, with the `fs` and `io-util` features of `tokio`, to write the files of the full exports and send them;
  - `json-p3` 2.3.1 → 3.0.2: 3.0.2 no longer requires TypeScript 7;
  - `@lucide/vue` 1.61.0 → 1.64.0, `@tanstack/vue-virtual` 3.13.48 → 3.13.49, `oxlint` and `eslint-plugin-oxlint` 1.89.0 → 1.90.0, `eslint-plugin-vue` 10.11.1 → 10.12.0;
  - `rusqlite` stays at 0.40.2: `rusqlite_migration` 2.6.0 does not accept 0.41.1 yet; `typescript` stays at 6.0: `vue-tsc` and `typescript-eslint` do not support TypeScript 7 yet.
- The CSV of the browser and that of the server are checked against the same reference files.
- The colors of the interface are roles declared in the theme, each with its light and dark values; the sizes are Tailwind's own classes.

### 📝 Documentation

- README: the download as CSV, the full export and the exports manager, with the limits of Excel (rows, digits, leading zeros, formulas); the refresh and filter buttons placed right of the result tabs.
- Design brief of the interface, with its screenshots and the scripts that take them again (`design/`).
- Developer guide: the routes of the exports; the lines drawn as borders.
- Design notes: the decisions on copying and exporting results (`docs/IDEAS-EXPORTS.md`); the trial of the object navigator without virtual scrolling (`docs/PERFORMANCES.md`, formerly `docs/PERF.md`); the idea of reading the details of a table on opening (`docs/QUESTIONS.md`).

## v0.7.0 (2026-10-26)

### 🚀 Launch

We are proud to announce Prisme v0.7.0. This version brings transactions: `START TRANSACTION`, `COMMIT`, `ROLLBACK` and savepoints are always allowed, a **Transaction ouverte** (Transaction open) badge follows the transaction of each editor, and Prisme asks before closing a session whose transaction would be rolled back. The temporary tables get their own write switches, **Exécuter précisément** (Run exactly) runs only the selected text, and the object navigator closes and reopens the editor's session. The interface is laid out with splitters: the side panels, the editors, the results and the console share the room, fold into their rails and remember their sizes.

### ✨ New features

- Transactions:
  - always allowed, without a switch, read-only sessions included: `START TRANSACTION` (`READ ONLY`, `WITH CONSISTENT SNAPSHOT`), `BEGIN`, `COMMIT`, `ROLLBACK` (`AND [NO] CHAIN`, `[NO] RELEASE`), savepoints, `SET [SESSION] TRANSACTION`, `SET autocommit`. The writes they hold stay under their switches. A read-only session only refuses what would lift its mode: `START TRANSACTION READ WRITE`, `SET TRANSACTION READ WRITE`, and the variables `transaction_read_only` and `tx_read_only`;
  - a **Transaction ouverte** (Transaction open) badge shows at the end of the editor's buttons while a transaction is open, until its `COMMIT` or `ROLLBACK`, also after a page reload;
  - while a transaction is open, **Exécuter tout** (Run all) runs every query one after another on the editor's session, reads included, so that they see the transaction;
  - **Déconnecter** (Disconnect), closing the editor and choosing another source for it ask for a confirmation while a transaction is open, as closing the session rolls it back; the windows that change or delete the connection warn of the transactions open on it;
  - when the server closes the session's connection (`COMMIT RELEASE`, `completion_type = 2`, `KILL`, restart of the server), the session ends with a message, and **Reconnecter** (Reconnect) opens a new one;
  - `SET GLOBAL TRANSACTION` is refused, as it changes every session of the server, and so are XA transactions (`XA START`, `XA PREPARE`...), with their own message.
- Temporary tables: a **Tables temporaires** (Temporary tables) group of write switches allows `CREATE`, `ALTER`, `RENAME` and `DROP` of the temporary tables created by the editor's session, without touching the permanent ones; their data stays under the switches of the data, which now hold `TRUNCATE` too ([#24](https://github.com/sfaut/prisme/issues/24)).
- SQL editor:
  - **Exécuter précisément** (Run exactly) runs only the selected text: the part of a query outside the selection does not run ([#23](https://github.com/sfaut/prisme/issues/23));
  - the `TEMPORARY` keyword is highlighted ([#26](https://github.com/sfaut/prisme/issues/26));
  - the completion quotes the names that are reserved words (`order`) or start with a digit (`1e5`), which the server would otherwise read as a keyword or a number;
  - the line numbers stand alone in their gutter, as wide as the row numbers of the grid.
- Object navigator:
  - the object explorer is renamed **Navigateur d'objets** (Object navigator) ([#27](https://github.com/sfaut/prisme/issues/27));
  - **Déconnecter** (Disconnect) closes the editor's session; choosing its source again, or one of its databases or tables, reopens it, directly on the chosen database ([#25](https://github.com/sfaut/prisme/issues/25));
  - its own icons for showing the content of a table, using a database and the columns of a foreign key.
- Layout: the object navigator, the editors and the data explorer share the width, and the editors, the results and the console share the height, with splitters that remember their sizes. Each panel folds into its rail by its button, by a drag below its smallest size or by a double click on its line; the console no longer covers the result grid. The fold buttons of the editor, the results and the console stand at the end of their bars, and the refresh and filter buttons of a result move next to its tabs.
- Console: filters by action, level and source, shown with the funnel button; while hidden, they still apply, and the button says so.
- Result grid: Ctrl+C on a single cell copies its value alone, without its column name.
- Servers: each engine has an oldest supported version (MySQL 8.0.11, MariaDB 10.6.3, PostgreSQL 14.0). An older server still works, with a warning in the connection test and in the editor.
- Look: the badges of the sources are larger, and the status under the grid shows whole, in the small size.

### 🐞 Bug fixes

- After **Reconnecter** (Reconnect), the object navigator no longer keeps the previous session's current database in bold.
- Choosing a database of a closed session no longer shows the connection's database in bold for a moment ([#25](https://github.com/sfaut/prisme/issues/25)).
- The fields and grids of a cell keep their left border, and the grip of the editor's line stays whole when the editor is folded.

### 🔒 Security

- The advisory [GHSA-vfj7-8cjw-p6xm](https://github.com/advisories/GHSA-vfj7-8cjw-p6xm) (`braces`), reported in v0.6.0, was withdrawn: `npm audit` reports no advisory.

### ⚙️ Internal improvements

- Dependencies:
  - `axum-extra` 0.12.6 added, to read the repeated keys of the query strings (console filters);
  - `@codemirror/commands` 6.11.1 and `@codemirror/search` 6.7.2 become direct dependencies, for the copy of CodeMirror's `basicSetup` without its fold gutter;
  - the constraints of `web/package.json` follow the installed versions, unchanged;
  - `rusqlite` stays at 0.40.2: `rusqlite_migration` 2.6.0 does not accept 0.41.0 yet.
- The interface is sized in lengths relative to the root, the grid's columns and rows included; the few APIs that only take pixels are listed and checked at each release.
- Every workaround of a dependency is marked in the code and listed in the developer guide, with the drafts of its upstream tickets.

### 📝 Documentation

- README: a section on the transactions, the switches of the temporary tables, and the oldest supported versions.
- Developer guide: the icons of the interface and their actions, the lengths in pixels and the workarounds.
- Design notes: `sqlparser` is kept, extended by Prisme for MariaDB, after weighing a parser of its own.
- Ideas for a graph of the database relations, and the prototype of an object visualizer.

## v0.6.0 (2026-10-23)

### 🚀 Launch

We are proud to announce Prisme v0.6.0. This version opens the door to writes: each kind of write (`INSERT`, `UPDATE`, `CREATE TABLE`...) has its own switch in the settings, all off by default, and **Exécuter tout** (Run all) runs the batches that write one query after another, in the order of the text. The object explorer writes the operations on an index, the indentation of the SQL editor becomes a setting that the beautifier follows, and the interface gets a more even look: editor and result tabs alike, row numbers that stay visible in the result grid, and a focus ring kept for the text fields.

### ✨ New features

- Writes ([#20](https://github.com/sfaut/prisme/issues/20)):
  - in the **Paramètres** (Settings) window, one switch per kind of write: data (`INSERT`, `UPDATE`, `DELETE`), tables (`CREATE`, `ALTER`, `RENAME`, `TRUNCATE`, `DROP`), views, functions, procedures and events. All are off by default, and greyed out while the sessions are read-only;
  - a write runs when each switch it needs is on: `REPLACE` needs `INSERT` and `DELETE`, `INSERT ... ON DUPLICATE KEY UPDATE` needs `INSERT` and `UPDATE`, `CREATE INDEX` and `DROP INDEX` need `ALTER TABLE`. A refusal names the missing switches;
  - the settings of the session (`SET @v`, `SET SESSION`, `SET NAMES`) run like a read, even in a read-only session; `SET TRANSACTION`, `autocommit` and the read-only variables stay refused;
  - **Exécuter tout** (Run all) runs its queries in parallel only when they all read. A batch that writes, sets the session or holds a query Prisme cannot parse runs one query after another, in the order of the text, on the editor's session: a temporary table or a variable is seen by the next queries. The first failure stops the batch, and the next queries say they were not run;
  - the stored procedures and functions, the events (`CREATE`, `ALTER`, `DROP EVENT`) and the index operations of MySQL and MariaDB (`ALTER INDEX`, `RENAME KEY`, `DROP KEY`) are now recognised, and no longer refused as queries Prisme cannot check.
- Object explorer: on the line of an index, a button (or Ctrl+click) appends after the last query the `ALTER TABLE` statements that act on it, commented out: add an index, change its visibility (`VISIBLE` / `INVISIBLE` in MySQL from 8.0, `NOT IGNORED` / `IGNORED` in MariaDB from 10.6), remove or rename it. A primary key can only be removed ([#21](https://github.com/sfaut/prisme/issues/21)).
- SQL editor: the indentation size (Tab, Shift+Tab, Backspace in the indentation, Ctrl+[ and Ctrl+]) is a setting of the **Paramètres** (Settings) window, from 1 to 8 spaces, 4 by default. **Enjoliver** (Beautify) indents by the same size.
- Console: the older lines are read by scrolling to the top of the list, which opens on the most recent lines; the duration column of the history is renamed **Exécution** (Execution) ([#22](https://github.com/sfaut/prisme/issues/22)).
- Result grid: the row numbers stay visible on the left when the grid scrolls sideways, set apart from the cells by a line.
- Look:
  - the editor tabs and the result tabs look and behave the same: the active tab is filled, the tabs are a little taller, their buttons side by side after the label;
  - the focus ring only shows on the text fields, thinner; buttons, lists, menus and tabs no longer show one.

### 💥 Breaking changes

- Writes: in a session that is not read-only, a write now runs only if its switches are on in the settings, all off by default. The writes no switch covers are refused: `CALL`, databases, triggers, accounts, server settings...

### 🐞 Bug fixes

- SQL editor: Backspace in the indentation and Ctrl+[ remove a whole tab stop, and no longer two of its four spaces.
- **Enjoliver** (Beautify) no longer indents by 4 spaces whatever the indentation setting.
- Console: no more blank space between the tabs and the list, left by the button that read the older lines once it had lost its label ([#22](https://github.com/sfaut/prisme/issues/22)).

### 🔒 Security

- `npm audit` still reports [GHSA-vfj7-8cjw-p6xm](https://github.com/advisories/GHSA-vfj7-8cjw-p6xm) (`braces`, high), which has no patched version. No impact on Prisme: `braces` only serves the linting of the interface's sources, during development, and never gets into the executable.

### ⚙️ Internal improvements

- Dependencies:
  - `ts-rs` 12.0.1 added to the `prisme-dialects` crate, with its `format` feature in the tests;
  - `@tanstack/vue-virtual` 3.13.47 → 3.13.48;
  - `@vitest/eslint-plugin` 1.6.27 → 1.6.28.
- The editor and result tabs share one component, and the focus ring is set by utility classes from the theme's variables.
- The interface tests run on four workers: the tests that mount CodeMirror no longer exceed their time.

### 📝 Documentation

- README: how **Exécuter tout** (Run all) runs its queries, in parallel or one after another.
- Export ideas: the three scopes of an export to a file, the full export following the column order of the grid.

## v0.5.0 (2026-10-22)

### 🚀 Launch

We are proud to announce Prisme v0.5.0. This version speaks French in its errors: the messages of Prisme are written by the interface, and the answers of the servers are quoted with who wrote them, a first step towards a multilingual interface. The object explorer acts on its lines with Ctrl+click, Enter or a button of the line, and no longer on a double click. The run buttons stop the queries they started, the settings get their own window with a save button, and every tooltip shows in a single themed bubble, above its element.

### ✨ New features

- Object explorer ([#19](https://github.com/sfaut/prisme/issues/19)):
  - **Ctrl+click** (**Cmd+click** on macOS), or **Enter** on the focused line, acts on it without opening or closing it: chooses the source for the active editor, makes the database the current one (like `USE`), or shows the content of the table or view;
  - on hovering a line, a button on its right does the same: the plug of a database, the eye of a table or view;
  - the tooltip of the flavor badge of a source gives the name and version of its server, as `SELECT VERSION()` returns it (`MariaDB 10.11.11-MariaDB`, `MySQL 8.4.11`), even before its catalog is opened.
- Errors: the errors of Prisme are written in French by the interface, from codes that the server sends with their parameters. This is a first step towards a multilingual interface: each message of Prisme is written in a single place, ready to be translated. The texts written outside Prisme are quoted as they are, introduced by who wrote them: the answer of the server with its error number and SQLSTATE, the message of the driver, of the system or of the SQL parser. When the Prisme server is out of reach, a message says so instead of the browser's text (`Failed to fetch`).
- Run buttons: while queries run, the button that started them, **Exécuter** (Run) or **Exécuter tout** (Run all), turns into a red stop button; the other one stays disabled until the end. They replace the **Stopper** (Stop) button.
- Settings: the read-only sessions and the retention of the console's history and debug log move from the profile to the **Paramètres** (Settings) window, ordered by subject; the window saves with **Enregistrer** (Save) and closes without saving with **Annuler** (Cancel).
- Tooltips: every tooltip of the interface shows in a single themed bubble, above its element so that the pointer does not hide it, also on keyboard focus.
- Top bar: the state of the synchronisation with the internal database shows as an icon, with its text in a tooltip.
- Message banners: an icon per tone (information, success, warning, error), and every banner can be closed.
- Look: thinner scrollbars, the result grid attached to its tabs, and the spacing of the windows and panels made even.

### 💥 Breaking changes

- Object explorer: a double click on a line no longer acts on it: it opens and closes the line. Use Ctrl+click, Enter or the button of the line.
- API: the read-only sessions and the retentions of the console move from `/api/profile` to `/api/settings`.

### 🗑️ Removed features

- The tooltips of the values of the result grid.
- The connection and server label next to the row limit of the query cell.

### 🐞 Bug fixes

- A target server out of reach no longer shows as a failed save in the top bar.
- No more vertical scrollbar beside the editors' tabs.
- Object explorer: typing a letter on a line, to move to the line that starts with it, no longer throws an error.

### 🔒 Security

- `npm audit` reports [GHSA-vfj7-8cjw-p6xm](https://github.com/advisories/GHSA-vfj7-8cjw-p6xm) (`braces`, high), which has no patched version. No impact on Prisme: `braces` only serves the linting of the interface's sources, during development, and never gets into the executable.

### ⚙️ Internal improvements

- Dependencies:
  - `lucide-vue-next` 1.0.0 replaced by `@lucide/vue` 1.61.0: Lucide now publishes its Vue icons under this name, and `lucide-vue-next` stopped at 1.0.0, without the new icons;
  - `tokio` 1.53.3 → 1.54.1;
  - `ts-rs` 12.0.1: `format` feature in the tests, which format the generated TypeScript types;
  - `vite` 8.3.4 → 8.3.5;
  - `@codemirror/autocomplete` 6.20.3 → 6.20.4, `@codemirror/view` 6.43.14 → 6.43.15;
  - `@tanstack/vue-virtual` 3.13.46 → 3.13.47;
  - `eslint` 10.12.0 → 10.13.0, `oxlint` and `eslint-plugin-oxlint` 1.88.0 → 1.89.0, `npm-run-all2` 9.0.3 → 9.0.4.
- The generated TypeScript types are formatted, and readable.
- The lengths of the interface are written on Tailwind's spacing scale, with its canonical classes, and containers space their children without external margins.
- Release process: the dependencies are updated to their latest version and checked before each version, the security advisories are compared with the known ones, the changelog gives the reason of a replaced dependency, the merged branches are deleted once the version is published, and the local commits leave only once everything has been checked.

### 📝 Documentation

- Developer guide: badges of the main dependencies, and sections on the pinned versions, the held-back dependencies and the known security advisories.
- README: the new gestures of the object explorer.

## v0.4.0 (2026-10-20)

### 🚀 Launch

We are proud to announce Prisme v0.4.0. This version brings a console under the editors, with the history of every query sent to the servers and a debug log, side panels that fold on a rail of their edge, and a JSONPath / XPath search in the data explorer. A result tab can now run its query again in place, and the queries that use the compound time units of MySQL and MariaDB are no longer refused.

### ✨ New features

- Console, under the editors, open by default:
  - the **Historique** (History) tab lists every query sent to the servers, by the editors and by Prisme itself (opening of a session, object explorer, connection test, interruption): its time, action, SQL, error if any, number of rows (`+1 000` for a truncated result), duration and transfer time of the rows. The passwords of the server's own syntaxes (`IDENTIFIED BY`, `SET PASSWORD`, `MASTER_PASSWORD`…) are masked; the data of your databases stay as written;
  - the **Debug** tab lists the messages that the terminal of Prisme shows, and the notifications of the interface;
  - both are kept 30 days by default, from 1 to 3,650 days with the **Historique (jours)** and **Debug (jours)** fields of the profile; a button at the right of the tabs clears the list of the tab shown;
  - its height is set by dragging its top edge, and it folds on a rail of the bottom edge.
- Side panels: the object explorer and the data explorer fold towards their edge, where they leave a rail with their name that opens them again. The data explorer now opens from its rail on the right, instead of the button of the bar under the grid.
- Result tabs: a button of the bar under the grid runs the tab's query again, in the same tab, and stops this refresh; the bar shows when the execution ended ([#18](https://github.com/sfaut/prisme/issues/18)).
- Data explorer: a search field runs a JSONPath expression on JSON or an XPath expression on XML, highlights the results and moves from one to the next (Enter, Shift+Enter), or shows only the results; a button toggles line wrapping.
- Top bar: the account menu opens from an avatar with your initials, with **Profil** (Profile) and **Paramètres** (Settings); the version shows next to the name of Prisme, in smaller type. The left panel is titled **Explorateur d’objets** (Object explorer), and the profile shows the email address right under the first name.
- `--verbose` writes the use of the API in the log: each request (method, path, status, duration) and each message of the query sessions, without SQL texts, values or passwords.

### 🐞 Bug fixes

- The queries that use the compound time units of MySQL and MariaDB, such as `EXTRACT(YEAR_MONTH FROM d)` or `INTERVAL '1-2' YEAR_MONTH`, are no longer refused as not understood.

### ⚙️ Internal improvements

- A query session reads its current database again only after a query that can change it (`USE`, `DROP DATABASE`), instead of after every query; the queries run in parallel open their connection directly on it.
- Development: `rebuild.ps1 -Force` stops any Prisme executable, `-Verbose` starts it with `--verbose`, and the script stops with its reason when Prisme cannot be stopped.

### 📝 Documentation

- README: table of contents, badges for the state of the CI (release runs), the last release and the license; the developer guide shows the pinned Rust version in a badge.

## v0.3.0 (2026-10-19)

### 🚀 Launch

We are proud to announce Prisme v0.3.0. This version brings a data explorer that shows the JSON and XML values of the grid indented and foldable, a top bar with the settings and the profile, and a SQL editor that keeps the indentation, scrolls without moving the cursor and runs the queries a selection touches. Query sessions are now read-only on the database side by default, and the local server refuses the requests of other sites. The first rows of a result show sooner, and large results no longer freeze the interface.

### ✨ New features

- Data explorer: a panel on the right of the screen, opened from the bar under the grid, shows the values selected in a JSON or XML column (a cell, the whole column, ranges of it), indented with four spaces and highlighted, numbers and texts exactly as stored. Several values are gathered into one document, `[…]` for JSON, `<data>…</data>` for XML. Each level folds; buttons fold or unfold everything, or the level of the cursor; the copy gives valid JSON or XML. The panel follows the selection and the active editor; its width is set by dragging its left edge, and remembered ([#11](https://github.com/sfaut/prisme/issues/11)).
- Top bar, across the screen: the theme choice moves there, and its **Options** menu opens the settings (default row limit; interface language, French only for now) and the profile (first and last names). A marker tells whether every change is saved by the server, pending or refused.
- The version of Prisme shows beneath its name, and in the terminal at launch ([#14](https://github.com/sfaut/prisme/issues/14)).
- SQL editor:
  - Enter starts the new line at the indentation of the current line ([#13](https://github.com/sfaut/prisme/issues/13));
  - Ctrl+Up and Ctrl+Down scroll by one line without moving the cursor ([#17](https://github.com/sfaut/prisme/issues/17));
  - the spaces at the end of a line are removed when the cursor leaves it, except inside a string or a quoted identifier ([#15](https://github.com/sfaut/prisme/issues/15));
  - with text selected, Ctrl+Shift+Enter and the **Tout exécuter** (Run all) button run only the queries the selection touches; without a selection, all of them ([#16](https://github.com/sfaut/prisme/issues/16)).
- Results: the first 50 rows show without waiting for a full batch of 500 ([#9](https://github.com/sfaut/prisme/issues/9)).
- Object explorer: the source, the database and the table stay pinned at the top while their content scrolls ([#8](https://github.com/sfaut/prisme/issues/8)); the events of each database show in an **Événements** (Events) folder.
- Result grid: after a reconnection, a result with the same columns keeps its column order, widths, sort and filter; a result with other columns keeps the filter text.

### 🐞 Bug fixes

- Opening a table from the explorer no longer replaces the text of the editor: its `SELECT` goes after the last query, which gets its missing separator, and runs ([#10](https://github.com/sfaut/prisme/issues/10)).
- The server no longer fails on a text with an accented character outside a string, such as `è` in a name ([#12](https://github.com/sfaut/prisme/issues/12)).
- **Stopper** (Stop) pressed right after a run stops it: the whole batch could still run.
- A text typed less than half a second before the page closes is saved.
- A pin or a rename of a result tab that the server refuses is undone, with an error message.
- The keyboard focus of the result grid is visible.
- **Enjoliver** (Beautify): a column named like a time unit (`day`) no longer goes to capitals after `EXTRACT`, and `INTERVAL f(x) DAY` keeps its unit in capitals.
- A source whose connection was deleted no longer offers a menu that opened the wrong window; two quick changes of dialect no longer mix their keywords; an unreadable message of the session shows an error instead of stopping its updates.

### 🔒 Security

- The local server only accepts the requests of this machine: a page of another site can no longer reach it, by DNS rebinding, to run queries on the saved connections.
- Query sessions are read-only on the database side by default: the profile setting **Sessions en lecture seule** (Read-only sessions), on by default, makes each connection run `SET SESSION TRANSACTION READ ONLY`, so that the server refuses a write Prisme could not classify.

### ⚙️ Internal improvements

- Performance: a sorted grid merges the new rows instead of sorting the whole result again (15 s of main thread for 50,000 rows before), and computes a large result frame by frame; beautify and analysis run outside the server's async threads, and go faster on long texts.
- The continuous integration builds the executables for the releases only, and skips the changes of documentation alone.
- The query session is split into modules; panics are logged with their location.
- The repository is in English (code, comments, commits, tickets); the interface stays in French.
- For developers, `rebuild.ps1` rebuilds and restarts Prisme.

### 📝 Documentation

- Design documents, developer guide and changelog in English; the README describes every new feature.

## v0.2.0 (2026-10-16)

### 🚀 Launch

We are proud to announce Prisme v0.2.0. This version asks for its settings on first launch, makes the SQL editor handle Tab and Enter like a code editor, and refines the result grid: monospaced `CHAR` columns, a discreet `NULL` marker, and a raw copy that keeps one value per cell. The README is now in English, with a quick start.

### ✨ New features

- First-launch setup: Prisme asks in the terminal for the listening port (8484 by default) and the user's email address (`me@local` by default), saves them in its internal database, and does not ask again. `prisme --setup` asks the questions again; `--listen` and `--user-email` only apply to one launch. An existing installation keeps its settings, without any question ([#6](https://github.com/sfaut/prisme/issues/6)).
- SQL editor: Tab moves to the next tab stop (every four spaces) or indents the selected lines, Shift+Tab unindents them; Esc then Tab, or Ctrl+M, leave the editor with the keyboard ([#2](https://github.com/sfaut/prisme/issues/2)).
- Result grid: `CHAR` columns are displayed in a monospaced font ([#4](https://github.com/sfaut/prisme/issues/4)), and the `NULL` marker in small capitals, more discreet ([#1](https://github.com/sfaut/prisme/issues/1)).

### 💥 Breaking changes

- The short option that prints the version becomes `-v`; `-V` is no longer recognised, `--version` is unchanged ([#7](https://github.com/sfaut/prisme/issues/7)).

### 🐞 Bug fixes

- SQL editor: Enter no longer adds two spaces at the start of the line; the cursor goes to the first column ([#5](https://github.com/sfaut/prisme/issues/5)).
- Grid copy (Ctrl+C): values are copied as they are, without added quotes; control characters in a value are written literally (`\t`, `\n`, `\r`…), to keep one value per cell ([#3](https://github.com/sfaut/prisme/issues/3)).

### ⚙️ Internal improvements

- Up-to-date dependencies: Rust 1.99.1, Tokio 1.53.3, Vitest 5, Oxlint 1.88, Prettier 3.9.10, and the GitHub actions of the continuous integration.

### 📝 Documentation

- README in English, for the end user, with a quick start; separate developer guide, in `docs/DEVELOPER.md`.
- MIT license: copyright holder specified.

## v0.1.0 (2026-10-15)

### 🚀 Launch

We are proud to announce Prisme v0.1.0, the first public version of Prisme, a multi-database web client shaped like a SQL notebook. This v0.1.0 queries MySQL and MariaDB; PostgreSQL, SQLite, DuckDB and translation between dialects will come next.

- A single executable per platform, interface included: Windows (x86_64), Linux (x86_64) and macOS (universal, Apple Silicon and Intel). Nothing else to install.
- Prisme runs locally and opens in the browser, at <http://127.0.0.1:8484>.
- The executables are not signed yet: Windows shows a SmartScreen warning on first launch, and macOS asks to lift the file's quarantine (procedure in the README).

### ✨ New features

**Connections**
- Adding, editing, testing and deleting MySQL / MariaDB connections, with detection of the server flavor and version, shown as a badge in the engine's colors.
- Queries run when each connection opens (`SET NAMES`, `sql_mode`…).
- Clear messages when a connection fails.

**Object explorer**
- Sources, databases, tables, views, procedures, functions; columns, indexes, foreign keys and triggers of each table.
- Catalog displayed progressively, columns aligned with their type, primary key, foreign keys, indexed columns, `UNIQUE` and `AUTO_INCREMENT` marked.
- Double-click: choose a source, change the current database, show the content of a table.
- System databases can be hidden, resizable panel.

**SQL editor**
- Several editors in tabs, each with its connection and its session, saved with their results and reopenable for 24 hours after closing.
- Ctrl+Enter runs the query under the cursor, highlighted in the editor; Ctrl+Shift+Enter runs all the queries in parallel, one per result tab.
- Completion of databases, tables and columns, syntax errors underlined before running.
- **Enjoliver** (Beautify) button: keywords and functions in capitals, names as written in the catalog, `AS` before aliases, layout by clauses, invisible whitespace cleaned up, stored procedures and `DELIMITER` supported.
- **Stopper** (Stop) button to stop the running queries.

**Results**
- Streaming reads, with a default limit of 1,000 rows (adjustable up to 50,000) when the query specifies none, and a "truncated result" notice.
- Result tabs that can be pinned, renamed and moved, with a progress dot, execution and transfer times, data received and throughput.
- Compact grid: sorting, filtering, movable and resizable columns, type of each column in the header, numbers and dates right-aligned, clickable web links, JSON and XML recognised.
- Selection with the mouse or the keyboard, copy with Ctrl+C with the column names, ready to paste into a spreadsheet.

**Interface**
- Light, dark or system theme, editor included.
- Split bar between the editor and the results.

### 🔒 Security

- Connection passwords encrypted in the internal database (AES-256-GCM), never written to the logs nor sent back by the API.
- Listening limited to the local machine: without authentication, Prisme refuses to be reachable from the network.
- Read-only: query sessions refuse writes (`UPDATE`, `DELETE`, DDL, `CALL`…), detected by analysing the query, until the write switches exist.

### 📝 Documentation

- README: installation, launch, use of the interface and first launch of the unsigned executables.
