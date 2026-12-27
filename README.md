<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/logo/v1-2026-12-27/logo-dark.svg">
    <img src="design/logo/v1-2026-12-27/logo-light.svg" alt="Prisme" height="64">
  </picture>
</h1>

[![Release](https://img.shields.io/github/v/release/sfaut/prisme)](https://github.com/sfaut/prisme/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/sfaut/prisme/ci.yaml?event=release&label=CI)](https://github.com/sfaut/prisme/actions/workflows/ci.yaml)
[![License](https://img.shields.io/github/license/sfaut/prisme)](LICENSE)
![Databases](https://img.shields.io/badge/databases-MySQL%20%7C%20MariaDB%20%7C%20PostgreSQL%20%7C%20SQLite%20%7C%20DuckDB%20%7C%20ClickHouse-informational)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS-informational)
![Languages](https://img.shields.io/badge/languages-French%20%7C%20English%20%7C%20Spanish%20%7C%20German%20%7C%20Italian-informational)

Prisme is a multi-database web client shaped like a SQL notebook: several sources, one view. It runs on your computer as a single executable and opens in your browser.

Prisme is at the start of its first version (v1). Today it queries **MySQL**, **MariaDB**, **PostgreSQL**, **SQLite**, **DuckDB** and **ClickHouse**, read-only by default: each kind of write is allowed by its own switch of the preferences. Translation between SQL dialects comes next.

> The interface is available in French, English, Spanish, German and Italian. This guide quotes its labels as they appear in French, with a translation, for example **Exécuter** (Run).

## Contents

- [Quick start](#quick-start)
- [Installation](#installation)
- [Starting Prisme](#starting-prisme)
  - [First launch](#first-launch)
  - [Command-line options](#command-line-options)
- [Using Prisme](#using-prisme)
  - [Connections](#connections)
  - [SQLite databases](#sqlite-databases)
  - [DuckDB databases](#duckdb-databases)
  - [PostgreSQL databases](#postgresql-databases)
  - [ClickHouse databases](#clickhouse-databases)
  - [Object navigator](#object-navigator)
  - [Editors](#editors)
  - [Notebooks](#notebooks)
  - [Library](#library)
  - [Running queries](#running-queries)
  - [Transactions](#transactions)
  - [Writing SQL](#writing-sql)
  - [Result tabs](#result-tabs)
  - [Result grid](#result-grid)
  - [Searching the data explorer](#searching-the-data-explorer)
    - [JSONPath](#jsonpath)
    - [XPath](#xpath)
  - [Pivoteur](#pivoteur)
  - [Charts](#charts)
  - [Console](#console)
  - [Top bar](#top-bar)
  - [Updates](#updates)
- [Your data](#your-data)
- [Translating Prisme](#translating-prisme)
- [Developers](#developers)
- [License](#license)

## Quick start

1. **Download** the executable for your system from the [latest release](https://github.com/sfaut/prisme/releases/latest): Windows (`.exe`), Linux, or macOS (Apple Silicon and Intel). Nothing else to install.
2. **Run it** from a terminal. On Linux and macOS, first make it executable (see [Installation](#installation)).
3. **Answer the two setup questions**: listening port and your email address. Press Enter to keep the defaults (`10000`, `me@local`).
4. **Open** <http://prisme.localhost:10000> in your browser (or <http://127.0.0.1:10000>).
5. **Add a connection**: in the top bar, open the menu of **Nouveau** (New) by its chevron, choose **Connexion** (Connection), keep **MySQL / MariaDB**, click **Suivant** (Next), fill in name, host, port, user and password, click **Tester** (Test), then **Enregistrer** (Save). For a database file, choose **SQLite** instead (see [SQLite databases](#sqlite-databases)).
6. **Query**: **Ctrl+click** the new source (**Cmd+click** on macOS), type a query in the editor, press **Ctrl+Enter**.

## Installation

Each release provides three files:

| System | File |
|---|---|
| Windows (x86_64) | `prisme-vX.Y.Z-windows-x86_64.exe` |
| Linux (x86_64) | `prisme-vX.Y.Z-linux-x86_64` |
| macOS (Apple Silicon and Intel) | `prisme-vX.Y.Z-macos-universal` |

The executable contains the whole application, interface included: no runtime, database or service to install.

The executables are not signed yet, so the system warns on first launch:

- **Windows**: SmartScreen shows a warning. Click **More info**, then **Run anyway**.
- **Linux**: make the file executable: `chmod +x prisme-vX.Y.Z-linux-x86_64`.
- **macOS**: make the file executable and lift the download quarantine, once:

  ```
  chmod +x prisme-vX.Y.Z-macos-universal
  xattr -d com.apple.quarantine prisme-vX.Y.Z-macos-universal
  ./prisme-vX.Y.Z-macos-universal
  ```

## Starting Prisme

### First launch

On first launch, Prisme asks two questions in the terminal:

```
Prisme setup. Press Enter to keep the value in brackets.
Listening port [10000]:
Email address [me@local]:
```

- **Listening port**: from 1 to 65535. A port already in use is rejected and asked again. Prisme only listens on `127.0.0.1`, so no other computer can reach it.
- **Email address**: identifies you in Prisme. A malformed address is asked again.

The answers are saved, and later launches start without asking. To change them, run `prisme --setup`. Without an interactive terminal (script, service), the defaults apply.

### Command-line options

`prisme --help` lists them.

| Option | Use |
|---|---|
| `--listen <address>` | Listening address for this launch only, for example `127.0.0.1:9000`. It must be local. |
| `--data-dir <folder>` | Data folder (see [Your data](#your-data)). |
| `--user-email <email>` | User for this launch only, created if needed. |
| `--setup` | Asks the first-launch questions again and saves the answers. |
| `--no-update-check` | Never looks for a newer version of Prisme during this launch (see [Updates](#updates)), whatever the preferences say. |
| `--verbose` | Writes the use of the API in the log: each request (method, path, status, duration) and each message of the query sessions, summed up by its type and counts. SQL texts, values and passwords stay out of it. |
| `-v`, `--version` | Prints the version. Prisme also writes it on the first line of its log at each launch. |

Options given on the command line replace the saved settings for that launch, without changing them.

## Using Prisme

The screen has these areas:

- **Top bar**: the name and version of Prisme on the left; on the right, the **Nouveau** (New) button, the exports, the synchronisation state, the theme and your account menu (see [Top bar](#top-bar)).
- **Editor tabs**: several SQL editors, each one on its own connection, across the width, above the panels of the active editor.
- **Left panel**: the object navigator, **Navigateur d’objets** (Object navigator), with your connections and their databases.
- **Éditeur** (Editor): the SQL editor and its buttons, under its title.
- **Résultat** (Result), under the editor, closed at first: one result tab per query.
- **Pivoteur**, under the results, closed at first: the pivot table of the result shown (see [Pivoteur](#pivoteur)).
- **Data explorer**, on the right when it is open: the values selected in the grid, JSON or XML indented and foldable, the others as text (see [Result grid](#result-grid)).
- **Console**, at the bottom of the tab, under the side panels: the history of the queries sent to the servers by the editor, and its debug log (see [Console](#console)).

On the left of each editor's tab, a dark **activity bar** opens and closes its panels, one button each: the object navigator; the editor, the results and the Pivoteur; the data explorer and the console. A lit button, marked in blue on the edge of the bar, is an open panel; its tooltip says what a click does. A closed panel leaves no trace: its button is the way back. Dragging the line of a panel below its smallest size closes it too. Raising the line above the Pivoteur shrinks the editor and the results together, in proportion to their heights, each one down to its smallest height. At the bottom of the bar, **Réinitialiser l’affichage** (Reset the display) brings the display of the editor back to its defaults: its panels, its object navigator (the source of the editor open, at the top), the widths, order, sort and scroll of the grid of each of its result tabs, and the widths of the sections of their Pivoteur. The SQL text and the position in it, the result tab shown, the filters of the grids and the configuration of the Pivoteur stay; the other editors are left as they are. Under it, **Répartir les volets** (Share the panels) gives the open panels of the editor equal heights, and the side panels and the console their default size.

Each button has its shortcut: **Ctrl+K** (**Cmd+K** on macOS), then a key, as in VS Code. The tooltips recall them.

| Panel | Shortcut |
|---|---|
| Object navigator | Ctrl+K then N |
| Editor | Ctrl+K then E |
| Results | Ctrl+K then R |
| Pivoteur | Ctrl+K then P |
| Data explorer | Ctrl+K then X |
| Console | Ctrl+K then C |
| Reset the display | Ctrl+K then 0 |
| Share the panels again | Ctrl+K then = |
| Close the editor | Ctrl+K then W |

The side panels go from the editor tabs down to the console, and the activity bar down to the bottom of the tab. The object navigator is open by default, the data explorer and the console closed; your choice is remembered for each editor, even once closed and reopened, and a new editor starts from these defaults.

The version of Prisme shows next to its name, at the top left.

### Connections

Connections are managed in the **Connexions** (Connections) window, opened from the account menu of the [top bar](#top-bar), from **Nouveau** › **Connexion** (New › Connection) on a new connection, and from **Modifier** (Edit) in the **⋮** menu of a source, on that connection:

- **List**: your connections on the left, grouped by kind of source (database servers, database files), with a filter on their names and addresses. A green dot marks a connection that has connected at least once.
- **Edit**: the connection shown has its card at the top, with its server, its version and its last connection, and the buttons **Tester** (Test), **Dupliquer** (Duplicate) and **Supprimer** (Delete, after confirmation); then all its settings, on one page. A blank password keeps the current one. A connection changed and not saved keeps its changes while you look at another one: the list marks it in amber, **modifiée, non enregistrée** (changed, not saved). **Enregistrer** (Save) saves the connection shown, **Annuler les modifications** (Discard the changes) goes back to its saved settings. Closing the window drops the changes not saved.
- **Create**: **Nouvelle connexion** (New connection) goes in three steps: the kind of source (MySQL / MariaDB, PostgreSQL, SQLite, DuckDB or ClickHouse; the kinds to come show greyed out), the settings, then the result of their test, before saving; a failed test does not prevent saving, for a server not reachable yet. The creation in progress waits under the button while you look at other connections.
- **Duplicate**: starts a creation from the settings of the connection shown, at its settings step, under the name followed by `-copie`; left blank, its password is that of the copied connection.
- **Refresh, test, delete**: also in the **⋮** menu of each source.
- **Encryption**: the **TLS** setting of a server connection says how it uses TLS: **Désactivé** (Off, in clear), **Si le serveur l’offre** (When the server offers it, the default: encrypted when the server offers TLS, in clear otherwise), **Exigé** (Required: always encrypted, the certificate of the server not checked), **Autorité vérifiée** (Authority checked: the certificate must be signed by a trusted authority) and **Autorité et nom vérifiés** (Authority and name checked: issued for the name of the host too). The last two trust the public authorities known to Prisme, or the certificates pasted in **Certificat d’autorité** (Certificate of authority, PEM text), such as that of an internal server. For MySQL and MariaDB, **Autorité vérifiée** checks the name of the host too, which refuses the certificates MySQL makes for itself: a defect of the driver, reported to its authors. ClickHouse answers TLS on a port of its own, so it has no **Si le serveur l’offre** (see [ClickHouse databases](#clickhouse-databases)).
- **Session settings**: the **À la connexion** (On connect) field runs queries each time a connection opens, separated by `;`, for example `SET NAMES utf8mb4; SET SESSION sql_mode = ...`. Only session settings are allowed: for SQLite, the pragmas of the connection (see [SQLite databases](#sqlite-databases)).
- **System databases** (`information_schema`, `mysql`, `performance_schema`, `sys`; the schemas `information_schema`, `pg_catalog`, `pg_toast` of PostgreSQL; `system` and `information_schema` of ClickHouse; the schema `temp` of SQLite) can be hidden per source.
- **Supported versions**: MySQL from 8.0.11, MariaDB from 10.6.3, PostgreSQL from 12.0, ClickHouse from 25.3. An older server still works, without guarantee: the connection test and the editor connected to it show a warning. SQLite is built into Prisme (version 3.54.1): nothing to install.

Passwords are encrypted on disk and never sent back to the browser.

### SQLite databases

A SQLite connection is a **main database** and up to ten **attached databases**, read by Prisme on your computer. Choose **SQLite** as the kind of source, then fill in:

- **Base principale** (Main database), its **Origine** (Origin): **Fichier existant** (Existing file), opened as it is; **Nouveau fichier** (New file), created empty when the connection is saved, refused if the file exists already; **En mémoire** (In memory), empty at each session and gone when the session closes.
- Its **Emplacement** (Location):
  - an absolute path, with `\` or `/` (`D:\data\sales.db`, `D:/data/sales.db`, `/srv/sales.db`), or a `file:///` URL;
  - the address of a file on a web server, `https://…` or `http://…`, without an account. Prisme copies the file into [your data](#your-data), then reads the copy, always read-only; it downloads it again only when the server says the file changed. The **Bases distantes** (Remote databases) section of the preferences sets the timeouts, the largest size, and the days a copy no session opened is kept.

  The protocol read from what you type shows next to the field: `file`, `https`, `memory`. Other protocols (`s3`, `ftp`...) are refused, with a message that names them.
- **Bases attachées** (Attached databases): **Attacher une base** (Attach a database) adds one, with its schema (the name that qualifies its tables: `sales.orders`), its origin and its location. `main` and `temp` are taken. Removing an attached database from a saved connection strikes it through; **Rétablir** (Restore) brings it back until you save. Its file stays on the disk.
- **Accès aux fichiers** (Access to files): the switch **Dossiers autorisés** (Allowed folders), on by default, and the list of those folders, each an absolute path on the machine of Prisme's server, its subfolders included (**Ajouter un dossier**, Add a folder). The CSV tables and the `ATTACH` reach only these folders and the files of the connection; without a folder, only the files of the connection. Switched off, a warning recalls that the queries reach any file the server can read.
- **À la connexion** (On connect): pragmas run each time a connection opens, among the settings of the connection that the field lists (`PRAGMA foreign_keys = ON;`).
- **Afficher le schéma système** (Show the system schema): the schema `temp`, which holds the temporary tables of the session.
- **Mettre à jour les statistiques** (Refresh the statistics), off by default: each time a session opens, Prisme runs `PRAGMA optimize` on the files of the connection. SQLite analyzes the tables that need it (`ANALYZE`), quickly, which helps it choose its indexes, and the navigator then shows their row counts. Only the statistics are written into the files (table `sqlite_stat1`), even when the sessions are read-only; databases in memory and copies of remote databases are left out.

The **Vérification** (Check) step of a creation tests each database: its size, its journal and whether it is read-only; a file to create; a database in memory; or what is wrong (missing file, not a database, unreachable address), with its fixes: **Le créer** (Create it), **L’ouvrir tel quel** (Open it as it is), **Retirer** (Remove). A database that cannot be opened does not prevent saving: the sessions open without it, and the editor says so in a banner. Only the main database is required.

In the navigator and the editor:

- The navigator shows the schemas of the source (`main`, the attached databases, `temp`), each with the protocol of its database: `file`, `https`, `memdb` for a database in memory of the connection, `memory` for one attached by `ATTACH ':memory:'`. SQLite has no current database to change (no **Utiliser cette base**), no procedures, functions nor events. The row count of a table is the one measured by its last `ANALYZE`: a table never analyzed shows none, and the rows written since do not show. **Mettre à jour les statistiques** keeps them up to date. A table without a schema is searched in `temp`, then `main`, then the attached databases in their order; a table created without a schema goes into `main`.
- The **⋮** menu of the source has **Attacher une base…** (Attach a database): an existing file or a database in memory, **Pour cette session** (For this session) or **Dans la connexion** (In the connection), which also adds it to the connection, without closing the session. The menu of an attached database has **Détacher pour la session** (Detach for the session: it comes back at the next session) and **Retirer de la connexion…** (Remove from the connection); that of a database in memory has **Enregistrer dans un fichier…** (Save to a file), into a new file only; that of a remote database (`http`, `https`) has **Importer dans un fichier…** (Import into a file): Prisme downloads it into a new local file, which becomes its location in the connection, and the sessions of the connection close. The form of the connection has the same **Importer…** beside the location of a remote database. These actions need no switch.
- The queries of an editor see the same databases: the queries run in parallel, the navigator and the exports share its databases in memory and its attachments. After an `ATTACH ':memory:'`, which only the editor's connection sees, the queries run one after another.
- An `ATTACH` written in SQL needs its switch (see [Running queries](#running-queries)) and names its file by a literal absolute path, `':memory:'`, or the URI of a file (`file:///D:/data/sales.db?vfs=win32`; `vfs=unix` on Linux and macOS). When the main database is in memory, a path alone is refused, as SQLite would open an empty database in memory under that name instead of the file: the message gives the URI to write.
- **CSV files** read as tables, every value as text: `CREATE VIRTUAL TABLE temp.sales USING csv(filename = 'D:\data\sales.csv', header = yes)`, then `SELECT * FROM temp.sales`. The table needs the **CREATE TABLE** switch and cannot be written; a file that is not UTF-8 stops the read with an error. Its parameters, each written `name = value`:

  | Parameter | Values | Default | Effect |
  |---|---|---|---|
  | `filename` | absolute path | (required) | the CSV file |
  | `header` | `yes` / `no` (also `on` / `off`, `true` / `false`, `1` / `0`) | `no` | the first row names the columns; otherwise they are `c0`, `c1`… |
  | `columns` | a number from 1 | count of values of the first row | number of columns |
  | `schema` | `'CREATE TABLE x(id, name)'` | | names of your choice; the values stay texts |
  | `delimiter` | one character: `';'`, `'\|'`, a tab | `,` | separator of the values |
  | `quote` | one character, or `0` for none | `"` | quote of the values |
  | `flexible` | `yes` / `no` | `yes` | a row with fewer or more values than the table is read, as the `csv` extension of SQLite does: a missing value is an empty text, the values in excess are left out. With `no`, such a row stops the read with an error | With **Dossiers autorisés** (Allowed folders), as for DuckDB, only the files of the allowed folders are read, by their absolute path.
- **Dossiers autorisés** (Allowed folders), on by default, also limits the `ATTACH`: written in SQL or asked from the navigator, it reaches only the files of the allowed folders and those of the connection; SQLite answers "not authorized" for another file. A database in memory is always attached.
- **Pragmas**: those that read run freely (`PRAGMA table_info(orders)`, `SELECT * FROM pragma_index_list('orders')`); the settings of the connection change with a value (`PRAGMA foreign_keys = ON`); `optimize`, `wal_checkpoint` and `incremental_vacuum` need the **VACUUM** switch; any other pragma is refused, as SQLite would run it without a word, even one that does not exist.
- **Values**: numbers in plain decimal (`100`, `100000000000000000000`, where SQLite writes `100.0` and `1.0e+20`), binary data in hexadecimal (`0x…`). A column without a declared type takes the type of its first value. A write tells its rows inserted, found or deleted; SQLite sends no warnings.
- **Errors** name their SQLite code: **SQLite a répondu (SQLITE_CONSTRAINT_UNIQUE, code 2067)** (SQLite answered).
- The **CTE** and the **`IN` clause** copied from a result are written for SQLite: dates and times as texts, bytes in hexadecimal (`X'FF001A'`).
- On an index, the navigator writes `CREATE INDEX`, `REINDEX` and `DROP INDEX`; SQLite cannot rename an index, nor drop that of a primary key or of a `UNIQUE` constraint.
- **Comments**: SQLite has no `COMMENT` clause, but keeps the text of each `CREATE` with its comments. The navigator reads, as `-- …` or `/* … */`, on one line or several: for a table, a view, an index or a trigger, the comments written right after its name (and for a table, after its opening parenthesis, on the same line); for a column, those written after its definition on the same line, comma included, and those on the lines just before it. A comment written before `CREATE`, or after the closing parenthesis of a table, is not kept by SQLite.

  ```sql
  CREATE TABLE customer -- Customers of the shop
  (
      id INTEGER PRIMARY KEY, -- Identifier
      /* Name, as written
         by the customer */
      name TEXT NOT NULL
  );
  CREATE INDEX customer_name -- Search by name
  ON customer (name);
  ```

### DuckDB databases

DuckDB 2.0.1 is built into Prisme: nothing to install. A DuckDB connection is a **main database** and **attached databases**, as for [SQLite](#sqlite-databases), read by Prisme on your computer:

- **Base principale** (Main database): an existing `.duckdb` file, a **Nouveau fichier** (New file) that DuckDB creates when the connection is saved, or **En mémoire** (In memory). Its name in the queries is the one DuckDB gives it: the name of its file without its extension (`D:\data\shop.duckdb` gives `shop`), `memory` in memory. The **Vérification** (Check) step shows it; it cannot be changed, and no attached database takes it.
- **Bases attachées** (Attached databases): each one gets a name you choose, which qualifies its tables (`sales.main.orders`). `main`, `system`, `temp` and `memory` are taken by DuckDB, and two names that differ only by their case are the same name: the form refuses them.
- A file on a web server (`https://…`) is copied into [your data](#your-data) and read from the copy, always read-only, as for SQLite.
- **Accès aux fichiers** (Access to files): the switch **Dossiers autorisés** and the list of the folders, as for SQLite; they limit every file DuckDB reads or writes (see below). Changing them closes the sessions of the connection, as DuckDB fixes them when it opens.
- An empty file is not a DuckDB database: to start a database, choose **Nouveau fichier**, or attach a missing file in SQL (`ATTACH 'D:\data\new.duckdb' AS new`), which DuckDB creates.

**Catalogs and schemas.** A DuckDB database is a catalog, which holds schemas (`main` first), which can hold schemas of their own (`CREATE SCHEMA finance.reports`). The navigator shows each catalog, with the protocol of its database (`file`, `https`, `memdb`), then its schemas, even when it holds `main` alone, then their tables, views, sequences, macros (**Macros**, those of a table included, one line per name whatever its overloads) and types; the **⋮** menu of the database (detach, save to a file) is on the catalog. `USE shop.main` changes the current catalog and schema of the editor; Ctrl+click, or **Utiliser ce schéma** (Use this schema), on a schema does the same, and on a catalog (**Utiliser ce catalogue**) chooses its schema `main`.

**One DuckDB per connection.** Every editor open on a DuckDB connection shares one DuckDB with the other editors of that connection (one for the read-only sessions, one for the others). DuckDB lets a file be opened only once by a program: this way, several editors work on the same file, under one limit of memory and one set of threads. It follows that:

- every editor can write, as several sessions on a server: when two editors change the same row in two transactions, DuckDB refuses the second one;
- the **databases in memory** and the **attachments** are those of the connection: a table created in memory, or a database attached or detached in one editor, is seen by the others. The **temporary tables** and the current catalog (`USE`) stay those of each editor;
- a **global setting** (`SET threads`, `SET memory_limit`…) changed in one editor changes it for all the editors of the connection; the extensions loaded and the secrets created are common too;
- one user in read-only sessions and another in read-write sessions on the same connection cannot hold its files at once: the second gets a clear error;
- while Prisme holds a file in read-write, another program (the DuckDB command line, a script) cannot open it, not even to read: DuckDB allows one process at a time to write a file ([concurrency](https://duckdb.org/docs/2.0/connect/concurrency.html)).

By default, DuckDB may use up to 80 % of the memory of the computer and all its cores, for each connection: `SET memory_limit = '4GB'` and `SET threads = 4` in **À la connexion** (On connect) set lower limits.

**Files read and written in SQL.** DuckDB reads files directly: `SELECT * FROM 'D:\data\sales.parquet'`, `read_csv('D:\data\*.csv')`, `read_json`, and writes them with `COPY ... TO` and `EXPORT DATABASE`. As DuckDB runs inside Prisme, with Prisme's rights on your computer:

- **Dossiers autorisés** (Allowed folders), a protection on by default: DuckDB only reaches the folders allowed by the connection (its field **Dossiers autorisés**) and the files of the connection. A file elsewhere, a relative path (`'sales.csv'`) or a path that leaves an allowed folder through `..` is refused by DuckDB itself: "Permission Error: ... file system operations are disabled by configuration". Turned off, DuckDB reaches every file Prisme reaches.
- Writing a file (`COPY ... TO`, `EXPORT DATABASE`) needs the switch **Écriture de fichiers** (File writes).

**Settings.** `SET` and `RESET` of a session are free (`SET TimeZone = 'Europe/Paris'`), as `SET SESSION` with MySQL, but for the settings that would lift a protection: external access, allowed folders, the settings of the extensions and of the secrets, the folder of the temporary files. These are refused while the protection **Réglages de sécurité** (Security settings), on by default, is on.

**Extensions.** `json`, `parquet` and `icu` (time zones, collations) are built in. The others (`httpfs` for `https://` and `s3://` files, `postgres`, `mysql`, `sqlite`, `spatial`, `excel`…) come from the official repository of DuckDB:

- `INSTALL httpfs` needs the switch **Extensions** and downloads the extension from the Internet (a few seconds to a minute); it is then kept in [your data](#your-data), for every connection. DuckDB never installs one by itself: a function of an extension not installed fails with the `INSTALL` to run.
- An extension installed loads by itself when a query needs it; `LOAD` needs no switch.
- With **Dossiers autorisés** (Allowed folders), DuckDB installs and loads no extension once the session is open: `INSTALL`, `LOAD` and the loading by itself fail. The extension `excel`, which reads the Excel files of the navigator, is loaded when the session opens, installed first when the switch **Extensions** is on; the other extensions need the protection off.
- The extensions of the `community` repository and the unsigned ones are refused.
- Some functions of extensions act outside DuckDB, or change a database DuckDB does not hold: `postgres_execute`, `postgres_query`, `mysql_execute`, `mysql_query` send their SQL as written to another server; the `ducklake_*` functions of maintenance (`ducklake_expire_snapshots`, `ducklake_cleanup_old_files`…) and those of `iceberg` that change a catalog (`iceberg_rewrite_data_files`…) rewrite or delete files; the pragmas `create_fts_index`, `drop_fts_index` and `hnsw_compact_index` write indexes. Each one needs the switch **Extensions**, in a `SELECT` as in a `CALL`. The list follows the documentation of DuckDB and is reviewed with each of its versions: a function missing from it is read as a computation.

**Secrets.** `CREATE SECRET` keeps the keys of a cloud storage (`s3`, `gcs`, `azure`…) for the connection, until it closes. `CREATE PERSISTENT SECRET` saves it for the next sessions, which needs the switch **Secrets enregistrés** (Saved secrets): DuckDB writes it **in clear** in [your data](#your-data), unlike the passwords of the connections, which Prisme encrypts. The history of the queries masks the secrets.

**Transactions.** `BEGIN` (or `START TRANSACTION`), `COMMIT`, `ROLLBACK`; DuckDB has no `SAVEPOINT`. Unlike MySQL, MariaDB and SQLite, **any error inside a transaction invalidates it**: every following statement fails with "Current transaction is aborted (please ROLLBACK)", and the badge of the editor says so, until a `ROLLBACK`. A `COMMIT` then rolls everything back. A query stopped inside a transaction invalidates it the same way.

**Writes.** The switches of [Running queries](#running-queries), with those of DuckDB: **ATTACH** (`ATTACH`, `DETACH`, `USE` and `CONNECT` written in SQL), **Maintenance** (`CHECKPOINT`, `FORCE CHECKPOINT`, `VACUUM`, `ANALYZE`, `PRAGMA force_checkpoint`, the functions `checkpoint()` and `force_checkpoint()`), **Écriture de fichiers** (`COPY ... TO`, `EXPORT DATABASE`), **Extensions**, **Secrets enregistrés**, **Réglages de sécurité**; `COMMENT ON SCHEMA` needs `ALTER` of the schemas. The sequences and the types (`CREATE SEQUENCE`, `CREATE TYPE`) take the switches of the tables, the macros (`CREATE MACRO`, `DROP MACRO`) those of the functions. `CALL` needs its switch, whatever the function it calls (`CALL duckdb_settings()`), and that of what the function does. `COPY t FROM 'file'` needs `INSERT`; `COPY FROM DATABASE` and `IMPORT DATABASE` need `CREATE TABLE`, `CREATE VIEW`, `CREATE FUNCTION` and `INSERT`; `COMMENT ON` needs the switch that changes its object (`ALTER TABLE` for a table or a column, `CREATE VIEW` for a view). A pragma does what its list says: it reads (`PRAGMA table_info('t')`), changes a setting (`PRAGMA threads = 4`, as `SET`), or writes under a switch; an unknown pragma is refused. `nextval` and `setval` need no switch, though they advance a sequence, and neither do the functions of the external resources (`create_external_resource`…): these call functions of the extensions that create, list or destroy a resource outside DuckDB (a bucket, a database server), which Prisme does not see, and the switches do not cover them; their statements (`CREATE EXTERNAL RESOURCE`…) are refused. `SET GLOBAL` and `RESET GLOBAL`, the settings of the whole instance, also need **GLOBAL** (settings of the server). Always refused: triggers, a `query(...)` whose text is computed, and the few functions that run a statement Prisme cannot read (`json_execute_serialized_sql`). A write tells its rows inserted, updated or deleted; DuckDB gives no identifier of the row inserted (`INSERT ... RETURNING id` shows it) and sends no warnings.

**Values.** Each value is shown as DuckDB writes it (`CAST(x AS VARCHAR)`): lists `[1, 2, NULL]`, structures `{'a': 1, 'b': x}`, maps `{k=1, l=2}`, intervals `1 year 2 months 3 days 04:05:06.789`, dates before year 1 `0045-03-15 (BC)`, `infinity`, `HUGEINT` and `DECIMAL` exact, `VARIANT` included; numbers in plain decimal (`100000000000000000000`, where DuckDB writes `1e+20`), a `BLOB` in hexadecimal (`0xFF0041`, where DuckDB writes `\xFF\x00A`). DuckDB does not tell which table a column of a result comes from.

**Errors** name their kind, as DuckDB gives it: **DuckDB a répondu (Catalog Error)** (DuckDB answered), with the place of the error in the query.

**Queries Prisme cannot read** are refused, as for the other engines: Prisme reads each query to check it is allowed (see [Running queries](#running-queries)), and a statement it does not know yet is not run.

### PostgreSQL databases

A PostgreSQL connection is a server, as for MySQL and MariaDB: choose **PostgreSQL** as the kind of source, then its host, its port (5432 by default), its account, its password and, optionally, the database it opens (**Base**; left empty, the database named after the account, as PostgreSQL does). PostgreSQL from 12.0 is supported; an older server still works, with a warning.

- **URL de connexion** (Connection URL): a URL pasted there (`postgresql://account@host:5432/shop?sslmode=require`) fills the fields of the form; the URL itself is not kept. Only the scheme `postgresql://` is read.
- **TLS**: the modes of the [connections](#connections); `sslmode` of a URL gives one of them.
- **À la connexion** (On connect): the settings of the session, for example `SET statement_timeout = '5min'`. Prisme sets no delay of its own: those of the server apply, and their error shows as PostgreSQL gives it.
- **PgBouncer** in transaction mode works: Prisme names no prepared statement. A session through it is not a session of the server, though: a `SET` outside a transaction, or a temporary table, stays on a connection that other clients get.

**Databases and schemas.** A connection of PostgreSQL is bound to one database, which holds schemas. The navigator shows every database of the server you may open, then its schemas (`public` first), then their tables (partitioned, foreign, a partitioned table holding its partitions), views (materialized), functions (aggregates, window functions), procedures, sequences and types; a database shows its extensions and event triggers, the server its roles and tablespaces, after their children. **Utiliser ce schéma** (Use this schema) makes a schema the current one of the editor (`SET search_path TO "s", public`), as a `SET search_path` written in SQL does. **Utiliser cette base** (Use this database) opens the session again on another database, refused while a transaction is open; showing a table of another database does the same first, as PostgreSQL reads no object of another database.

**Transactions.** `BEGIN`, `COMMIT`, `ROLLBACK`, `SAVEPOINT`. As in DuckDB, **an error inside a transaction makes it fail**: every following statement is refused until a `ROLLBACK` (a `COMMIT` then rolls back too), and the editor shows a red **Transaction en échec** (Failed transaction) badge until then. The changes of the structure (`CREATE`, `ALTER`, `DROP`) are part of the transaction, as everything in PostgreSQL. A read-only session runs `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY`: the server refuses every write, temporary tables included, and Prisme refuses what would lift it (`BEGIN READ WRITE`, `SET default_transaction_read_only`).

**Writes.** The switches of [Running queries](#running-queries), with the forms of PostgreSQL: `TRUNCATE` under **TRUNCATE TABLE**; `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX` and `CHECKPOINT` under **Maintenance**; `DO` under **CALL**; `CREATE EXTENSION` and `DROP EXTENSION` under **Extensions**; `COPY ... FROM 'file'` (a file of the server) under **INSERT**, `COPY ... TO 'file'` under **Écriture de fichiers**; `MERGE` under the switches of its actions. Sequences, types, domains and the other objects of a schema take the switches of the tables, aggregates and operators those of the functions; roles and rights, triggers, foreign servers, replication and tablespaces have their own switches, and `ALTER SYSTEM` needs **GLOBAL**. `COPY ... TO STDOUT` and `COPY ... FROM STDIN` are refused, as are the prepared transactions (`PREPARE TRANSACTION`) and the commands of `psql` (`\d`, `\c`), which are not SQL.

**Values.** Each value is shown as PostgreSQL writes it: booleans `t` and `f`, arrays `{1,2,3}`, ranges `[1,10)`, network addresses, JSON, the geometries of PostGIS in hexadecimal. Numbers are in plain decimal (`100000000000000000000`, where PostgreSQL writes `1e+20`), `money` without its currency (`1234.50`, sorted by value), `bytea` in hexadecimal (`0x616263`). The time zone of a `timestamptz` is that of your preferences. A column of a table names its schema, table and column; JSON and XML values open in the data explorer.

**Messages.** An error shows **PostgreSQL a répondu (23505 unique_violation)** (PostgreSQL answered), its message, the line of the query with a caret under the place of the error, which the editor underlines, then its `DETAIL` and its `HINT`. The notices of a statement (`RAISE NOTICE`, the warnings) show under its result. While a statement runs, its tab shows its phase and the share of it done for `CREATE INDEX`, `VACUUM`, `CLUSTER`, `ANALYZE` and `COPY`, and, for any statement, what it waits for: `Lock: relation` is a table locked by another session.

**Queries Prisme cannot read** are refused, as for the other engines (see [Running queries](#running-queries)).

### ClickHouse databases

A ClickHouse connection is a server: choose **ClickHouse** as the kind of source, then its host, its port, its account (`default` on a new server), its password and, optionally, the database it opens (**Base**; left empty, `default`). ClickHouse from 25.3 is supported; an older server still works, with a warning. ClickHouse Cloud has not been tested.

- **Port**: Prisme speaks to the HTTP interface of ClickHouse, on the port 8123, or 8443 over TLS. The port 9000 of `clickhouse-client` is that of another protocol: the server refuses it with a message that names the port to use.
- **TLS**: **Désactivé** (Off, the default), **Exigé**, **Autorité vérifiée** or **Autorité et nom vérifiés** (see [Connections](#connections)); the default port follows the choice.
- **URL de connexion** (Connection URL): `clickhouse://account@host:8443/shop?secure=true` fills the fields of the form; `secure` checks the authority and the name of the certificate.
- **À la connexion** (On connect): the settings of the session, for example `SET max_execution_time = 60`.

**Databases and tables.** A database holds its tables, without schemas, as in MySQL: **Ctrl+click** or `USE` makes it the current one. The navigator shows its tables, views (materialized) and **Dictionnaires** (Dictionaries), and, on the server itself, the functions of the users. A table shows its columns, with their default expression, their codec and their expiry, its skipping indexes, its **Projections** and its **Stockage** (Storage): its engine, its partitioning, its keys and its expiry. The columns of the primary key are in bold without the icon of a key, as this key sorts the rows and does not make them unique. ClickHouse has no foreign key nor trigger, so their folders do not show.

**Session.** An editor keeps one session on the server: its `SET`s, its current database and its temporary tables stay from one query to the next. Prisme keeps the session alive while it is idle; if the server loses it (a restart), the editor says so, and never replaces it silently.

**No transactions.** ClickHouse offers them as an experiment only, off by default: each statement takes effect by itself, and no **ROLLBACK** undoes it.

**Writes.** The switches of [Running queries](#running-queries), with the forms of ClickHouse:

- `ALTER TABLE ... UPDATE` and `ALTER TABLE ... DELETE` under **UPDATE** and **DELETE**. The server answers before it has changed the rows: the result says **Modification lancée, encore en cours sur le serveur** (Change started, still running on the server), without a count of rows, which ClickHouse does not give. `system.mutations` tells whether the change is done, or why it failed; `SET mutations_sync = 1` makes the next ones wait for their end.
- Dictionaries under the switches of the tables; `DETACH` under **DROP**, `ATTACH` and `UNDROP` under **CREATE**; `EXCHANGE TABLES` under **RENAME TABLE**; `TRUNCATE DATABASE`, which drops the tables and the views, under their **DROP**.
- `OPTIMIZE` and the `SYSTEM` commands that destroy nothing under **Maintenance**; `INSERT INTO FUNCTION` and `BACKUP`, which write outside the tables, under **Écriture de fichiers** (Writing files).
- Quotas and settings profiles under the switches of the roles, named collections under those of the servers.

A read-only session runs `SET readonly = 2`: the server refuses the writes, and Prisme refuses what would lift it (`SET readonly`, `SET allow_ddl`).

**Clauses refused.** `FORMAT`, `INTO OUTFILE` and `FROM INFILE` belong to `clickhouse-client`: Prisme reads the rows and shows them itself. To get a file, use the [exports](#result-grid).

**Values.** Each value is shown as ClickHouse writes it: arrays `[1,NULL,3]`, tuples `(1,'a')`, maps `{'k':1}`, integers up to 256 bits with every digit, floating-point numbers in plain decimal. A `String` that is not UTF-8 text, and the state of an aggregate, show in hexadecimal (`0xFF00`). The row that `WITH TOTALS` adds is the last row of the result, as any other: it counts in a sum made on the grid. An impossible date is not always refused: `toDate('2026-02-30')` gives `2026-03-02`, by a choice of ClickHouse; `parseDateTime('2026-02-30', '%Y-%m-%d')` refuses it.

**Running and stopping.** A result tells the number of its rows, not the number ClickHouse read to compute them. **Annuler** (Cancel) stops the statement on the server, which asks for an account allowed to read `system.processes`; without this right, a message says so.

**Messages.** An error shows **ClickHouse a répondu (60 UNKNOWN_TABLE)** (ClickHouse answered), then its message. The place of a syntax error is underlined in the editor; ClickHouse does not tell that of the other errors.

**Queries Prisme cannot read** are refused, as for the other engines (see [Running queries](#running-queries)).

### Object navigator

Each editor has its own navigator, in its tab, which acts on that editor. It keeps, for its editor, the rows you opened, its scroll, whether it is folded and its width: going back to an editor, or reopening Prisme, finds its navigator as you left it. A new editor starts with its navigator open, at the default width. The catalogs read are common to all the navigators.

The tree shows, for each source:

- its **databases**, then their **tables**, **views**, **procedures**, **functions** and **events** (**Événements** folder; a disabled event is marked **désactivé**);
- for each table, its **columns**, **indexes**, **foreign keys**, **references** and **triggers**. The **Références** folder (References) lists the foreign keys of every database that point to the table: `id ← orders.customer_id`, `(country, code) ← address (country, region_code)` for a composite key, the database named when it is another one.

How it behaves:

- A **click** on a row opens or closes it.
- A **Ctrl+click** (**Cmd+click** on macOS), or **Enter** on the focused row, acts on it without opening or closing it: on a source, makes it the connection of the editor; on a database, makes it the current database (like `USE`); on a table or view, shows its content: its `SELECT` goes after the last query of the editor, without overwriting anything, and runs; on an index, writes the operations on it after the last query, commented out: adding a primary key, a unique index or an index, then making the index visible or invisible (ignored in MariaDB), removing or renaming it, as far as the version of the server allows (a primary key can only be removed). Uncomment the line to run and fill in the names left as placeholders (`column_name`, `new_index_name`).
- On hovering a row, a button on its right does the same: the **plug** of a database makes it the current database, the **eye** of a table or view shows its content, the **pencil and ruler** of an index writes the operations on it.
- **Déconnecter** (Disconnect), the **unplugged plug** on hovering a source or the current database, or the **⋮** menu of the source, closes the session of the editor at once: its connection to the server closes, and the editor shows **Session fermée** (Session closed) with **Reconnecter** (Reconnect). Running a query or refreshing a result tab also opens a new session, then runs. It is only available on the source of the editor, once its session is open, and stays disabled while queries run: stop them first. Afterwards, choosing the source again, making one of its databases current or opening one of its tables also opens a new session, on the database of the connection; a database made current opens it on that database directly.
- The catalog loads progressively, and the source of the editor opens by itself, in a new navigator and when the editor changes its connection. The **refresh** button of **Navigateur d’objets** (Object navigator), **Rafraîchir** (Refresh), reloads the catalogs already read. The navigator also follows the schema changes of the editor: after a `CREATE`, `ALTER`, `DROP` or `RENAME` that succeeds, the source is read again once the batch is over (and, with a transaction open, once it is closed: the catalog is read apart from the session and sees a change only when it is committed). The new catalog replaces the old one at once, without the navigator emptying: the open nodes and the scroll stay, and the icon of the source spins while it is read.
- The current database is in **bold**.
- Each table shows, after its name, its row count as estimated by the server: exact below 1,000 (`345`), shortened above (`1,3 k`, `4,5 M`). The estimate can differ from the real count: on MySQL it can be up to a day old, on SQLite it is that of the last `ANALYZE`. Views show none.
- **Afficher les commentaires** (Show the comments), the speech bubble of **Navigateur d’objets**, shows the comment of each object after its name and its row count: databases (MariaDB), tables, columns, indexes, procedures, functions, events, and the triggers of SQLite; a view has none on MySQL and MariaDB. The comments are hidden by default; your choice is kept with the editor, and **Réinitialiser l’affichage** (Reset the display) hides them again.
- On hovering a **Tables** folder of two tables or more, two buttons sort its tables: by name (A to Z, the default), or by row count, the largest first, tables without an estimate last. Sorted by row count, its button stays shown. Each folder keeps its order, with the editor.
- While the tree scrolls, the source, the database and the table of the rows on screen stay pinned at the top; they open, close and act like the rows of the tree.

Columns show, on three aligned columns: a symbol, the name, then the type, nullability and `AUTO_INCREMENT`.

- A **key** marks the primary key, a **hash** marks foreign keys.
- Indexed columns are in **bold**. Indexes show `PRIMARY KEY` or `UNIQUE`, and these are in **bold** too.
- Long labels are shortened (…); hover to read them in full.

**Files** (DuckDB and SQLite). Under the databases of the source, the folder **Fichiers** (Files) lists its [allowed folders](#sqlite-databases), then their subfolders and the files its engine reads, each with its size: Parquet, CSV, TSV, JSON and Excel for DuckDB, CSV and TSV for SQLite, and the database files (`.duckdb`, `.db`, `.sqlite`…). With **Dossiers autorisés** off, the folder shows a forbidden sign, its tooltip recalling that the queries reach every file.

- A **click** on a file opens it on its columns and their types: those DuckDB reads, from the schema of a Parquet file or from a sample of a CSV or JSON file; the header of a CSV file with SQLite, every column as text.
- A **Ctrl+click**, **Enter** or the **eye** shows its content, as for a table: its reading goes after the last query of the editor and runs. DuckDB reads the file by its path (`SELECT ALL * FROM 'D:\data\ventes.parquet'`); SQLite through a virtual table of its module `csv`, named after the file and kept for the session (`CREATE VIRTUAL TABLE IF NOT EXISTS temp."ventes" USING csv(...)`, then `SELECT ALL * FROM temp."ventes"`), which needs the switch **CREATE TEMPORARY TABLE**.
- An Excel file is marked while the extension `excel` is not loaded in the session (see [DuckDB databases](#duckdb-databases)).
- The **⋮** menu of a database file offers **Attacher une base…** (Attach a database), its window filled with the path of the file.

Drag the right edge of the panel to resize it, or use the arrow keys once the edge has the focus; dragged below its smallest width, the panel closes.

### Editors

The tab bar above the SQL editor holds several editors:

- **Nouveau** (New), the blue button at the right of the top bar, opens an editor on the connection of the active one. Its chevron, then **Éditeur** (Editor), lists the connections: click one to open an editor on it, its session on the database of the connection. Point at a connection to list its databases (MySQL, MariaDB, ClickHouse) or its schemas, under their catalog (DuckDB), and click one to open the editor on it, as a `USE` would; the databases of the system show only if the connection shows them in its navigator. A SQLite session always opens on its main database: its connections have no such list.
- A **dot** and a **progress bar**, as on the [result tabs](#result-tabs), follow the last run of the editor's queries: pulsing while they run, then green once all are done, red if one failed.
- **Double-click** a tab to rename it. Drag it to move it. A new editor is named after its connection; a name emptied (or made of blanks only) goes back to the name of the connection, and the blanks of a name are cleaned: the ends are trimmed, each run of blanks becomes a single space.
- The **cross** (or a middle click, or **Ctrl+K then W** for the active editor) closes it. An editor saved in the [library](#library) stays there, closed. Any other editor is a **draft**, its name in *italics*: closed, it can be reopened from the library until its purge (1 day by default, see **Purge des brouillons fermés** in the preferences); a draft closed with a blank text is deleted at once, with its results. A reopened editor comes back as it was left: its text, its results, its panels and their sizes, its object navigator with its open levels, its scroll and its sorts.

Each editor has its own connection, its own session (and therefore its own transactions, see [Transactions](#transactions)) and its own results. Everything is saved as you type: texts, editors, result tabs and rows, and the display of each editor and of the console. A page reload, a browser restart or another browser brings everything back. The result tabs show at once, the one you were looking at in front, and their rows arrive in the background, the tab shown first, the status bar counting them ("Chargement : 120 000 / 1 000 000 lignes"): the grid and the Pivoteur follow them as during a run, and the editor can run queries meanwhile.

The current database of each editor (the last `USE`, or the database made current in the navigator) is remembered too: a new session of the editor opens on it, after **Reconnecter** (Reconnect) as after a page reload once its session has closed. Choosing another source for the editor forgets it. A database that no longer opens (dropped, access withdrawn) shows its error, and the next session opens on the database of the connection.

### Notebooks

**Nouveau** › **Carnet** (New › Notebook) opens a notebook, in a tab among those of the editors: the icon of a tab tells an editor from a notebook. It is one column of cells: SQL, Markdown, HTML or charts. The **+** between two cells, before the first and after the last offers the four kinds; the new cell goes there, ready for typing.

Its name, "Nouveau carnet" at first, is changed in its tab by a double click, or in its header by a double click or by the pencil shown on hover; an emptied name goes back to the first one. The characters that Windows forbids in the name of a file (`\ / : * ? " < > |`) are refused as they are typed. A notebook is saved in the [library](#library), closed and reopened as an editor; a draft closed while empty is deleted at once.

Each cell has:

- its name, `cellule_12` at first, changed by a double click or by its pencil; two cells of a notebook cannot have the same one;
- on its left, a strip to move it: drag it to another line, or focus it and press the up and down arrows;
- three buttons that choose what it shows: a text cell its code, its code beside its preview, or its rendering alone; a SQL cell its SQL, its SQL and its result, or its result alone;
- a button that deletes it, after a confirmation.

The chevron before its name folds a cell into one line: its name, its connection with the type of its database, its state, its number of rows and **Exécuter**, which still runs it. A click anywhere else in this line unfolds it. Folded cells that follow one another share one frame; point at the border between two of them to insert a cell. **Tout replier** (Collapse all) and **Tout déplier** (Expand all), at the top of the notebook, act on every cell.

A **Graphique** (Chart) cell draws the result of a SQL cell, chosen by its name in its header: the nearest one above it at first. It is out of date when that result is, and its **Exécuter** button runs that cell. A SQL cell can also show its own result as a chart, by the switch in its header. Both are set as the [charts](#charts) of the editors.

**Exécuter**, or **Ctrl+Enter**, shows the rendering of a text cell alone. A Markdown cell takes the [syntax of GitHub](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax): headings, tables, alerts, task lists, footnotes, emojis, links to its headings, and HTML; type `[!` to choose an alert. [Markdown of the notebooks](docs/guides/MARKDOWN.md) shows how to write each of them. An HTML cell keeps its styles to itself, and its scripts never run.

A SQL cell runs on its own connection, chosen in its header from a list that gives the type of each database, with its database or schema; a new one takes those of the SQL cell above it. It has one result: a second query that returns rows is underlined, and needs a cell of its own. Its height follows its text, up to 10 lines; the line under it sets another one, and a double click on that line goes back to the automatic height.

**Exécuter** runs the cell to its end, without the row limit of the editors; **Arrêter** (Stop) takes its place meanwhile. The cells of one connection run one after the other, those of several connections at the same time. The grid under the SQL is that of the editors, with its filter, its exports and the data explorer; it shows 8 rows, and the bottom border of the cell sets another height. A run that fails leaves the former result, with its date. Results are kept with the notebook: opening it again runs nothing.

Choose **Ce carnet** (This notebook) as the source of a cell to query the results of the others by their names, in the SQL of DuckDB. This joins several databases, one cell for each:

```sql
SELECT c.pays, sum(v.total) AS ca
FROM clients AS c              -- a cell that reads MySQL
JOIN ventes AS v ON v.client_id = c.id   -- a cell that reads ClickHouse
GROUP BY c.pays
```

A cell can create tables of its own there, if the preferences allow it, but the result of a cell only changes when it runs. Under each result, **Lit** (Reads) and **Lue par** (Read by) name the linked cells; arrows show the same links in the list of the cells, and pointing at a cell there lights those it has, in both directions. A result is marked **Pas à jour** (Out of date), with the reason, when a cell it read ran again, or when its SQL, its source or its database changed. Renaming or deleting a cell that others read asks for a confirmation.

**Tout exécuter** (Run all) runs every cell, each one after those it reads, and shows the texts as rendered. It asks first when cells write in a database, and names them. A cell does not run when one it reads failed. **Tout arrêter** (Stop all) stops everything.

The memory shown beside the volume of a result is what it takes in the page: showing only the SQL of a cell frees it, and the other cells still read the result.

The column takes the whole width; **Largeur** (Width) narrows it. On the left, the list of the **Cellules** (Cells), opened and closed from the activity bar or by **Ctrl-K then N**, shows the state of each cell by a dot, its number of rows and the type of its database. It goes to the cell clicked, and moves a cell whose row is dragged.

### Library

The **Bibliothèque** (Library), opened from the account menu of the [top bar](#top-bar) or by **Ctrl-K then O**, keeps the editors and the notebooks you saved, in folders and with badges, and the drafts not purged yet. One window shows everything:

- On the left, **Tous les documents** (All documents), **Brouillons** (Drafts), then the folders under **Mes documents** (My documents), their root, and the badges, each with its number of documents.
- In the middle, the path of the folder shown, its folders, then its documents: name, badges, description, connection, state (open, or the time left before the purge of a closed draft, in the warning color when it is close) and last change. The search, which has the focus on opening, finds the documents in every folder by their name, description, badges or connection, case and accents ignored.
- On the right, the card of the document selected: its name, description and badges, changed in place and saved at once, its folder, connection and last change; **Ouvrir** (Open) activates its tab or reopens it, **Retirer de la bibliothèque** (Remove from the library) makes it a draft again, purged after the retention once closed: until then, saving it again brings it back. Without a selection, the card is hidden.

The **arrows** go through the documents of the list, **Enter** opens the one selected, **Escape** hides the card, then closes the window. **Nouveau dossier** (New folder) creates a folder in the folder shown, its name ready to type; the pencil of the path renames the folder shown, the bin deletes it when it is empty. Documents and folders move by dragging them onto a folder of the tree or of the list, or onto **Mes documents**.

**Saving a document.** The disk icon of the tab bar, or **Ctrl-K then S**, opens the library on the card of the active document. A draft goes into the folder shown, marked in dashes in the list: choose its folder, its name, description and badges, then **Enregistrer** (Save). A saved document keeps saving everything as you work (text, results, Pivoteur, display), as a draft does; it is never purged. The badges stand in their field: a badge is added by typing its name then Enter, a comma or a semicolon, or by leaving the field, or by clicking one of the badges your other documents carry, under the field; it is taken off by its cross, or by Backspace in the empty field, which selects the last one, then Backspace again (the arrows go from badge to badge). Each new badge takes the next color, and a badge no document carries any more disappears.

### Running queries

| Action | Key | Button |
|---|---|---|
| Run the query under the cursor | Ctrl+Enter | **Exécuter** (Run) |
| Run every query of the editor: in parallel if they only read, one after another as soon as one writes or a transaction is open | Ctrl+Shift+Enter | **Exécuter tout** (Run all) |
| Run the queries touched by the selected text, the same way | Ctrl+Shift+Enter, with text selected | **Exécuter tout**, with text selected |
| Run only the selected text, the same way: the part of a query outside the selection does not run | | **Exécuter précisément** (Run exactly), with text selected |
| Stop every running query | | The button that started them, **Exécuter**, **Exécuter précisément** or **Exécuter tout**, again; the others wait, disabled |

- When the editor holds several queries, the one Ctrl+Enter would run is **highlighted**.
- **Exécuter précisément** (Run exactly) runs the selected text as it is. With `SELECT ALL id, name, email FROM user WHERE email LIKE '%.fr';` selected from `SELECT` to `user`, only `SELECT ALL id, name, email FROM user` runs. A selection over several queries runs each of their selected parts. Without a selection, the button is disabled.
- **Exécuter tout** (Run all) and **Exécuter précisément** open one result tab per query. How the queries run depends on what they do:
  - When they all read, they run **in parallel**, each on its own connection, opened on the current database, eight at a time at most.
  - As soon as one of them writes, sets the session (`SET`), changes the current database (`USE`), controls a transaction (`START TRANSACTION`, `COMMIT`...) or cannot be parsed by Prisme, or while a transaction is open on the session, they all run **one after another**, in the order of the text, on the editor's session, inside its transaction. A temporary table, a variable or a `USE` is then seen by the queries that follow. The first query that fails stops the batch: the next ones are not run and say so.
- Syntax errors are **underlined in red** as you type, with the message on hover.
- **Row limit**: when a query has no `LIMIT`, Prisme shows at most 1,000 rows (adjustable up to 50,000 with the list next to the buttons) and reports a truncated result. A query that has its own `LIMIT` runs as written.
- **Writes**: reads are always allowed (`SELECT`, `SHOW`, `DESCRIBE`, `EXPLAIN`, `USE`). Each write is allowed by its own switch of the preferences (**Écritures autorisées**, see [Top bar](#top-bar)), all off by default: `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`, then `CREATE`, `ALTER`, `RENAME`, `DROP` of the tables, `CREATE`, `ALTER`, `RENAME`, `DROP` of the temporary tables, `CREATE`, `DROP` of the views, functions and procedures, `CALL` of a procedure, `CREATE`, `ALTER`, `DROP` of the events, `CREATE`, `ALTER`, `DROP` of the triggers (`CREATE TRIGGER`, `DROP TRIGGER`), `CREATE`, `ALTER`, `DROP` of the schemas (with MySQL and MariaDB, whose databases are the schemas, `CREATE DATABASE`, `ALTER DATABASE`, `DROP DATABASE`; a `DROP` drops all that the schema holds), `CREATE`, `ALTER`, `GRANT`, `DROP` of the roles and their privileges (`CREATE USER`, `CREATE ROLE`, `ALTER USER`, `RENAME USER`, `SET PASSWORD`, `SET DEFAULT ROLE`, `GRANT`, `REVOKE`, `DROP USER`, `DROP ROLE`), `CREATE`, `ALTER`, `DROP` of the servers (`CREATE SERVER`...). The body of a trigger runs on the writes of its table, under the rights of the server: creating it only needs its switch. The names of the switches name no engine: the tooltip of each switch says which engines it concerns. `REPLACE` needs `INSERT` and `DELETE`, `INSERT ... ON DUPLICATE KEY UPDATE` needs `INSERT` and `UPDATE`, `MERGE` needs the switches of the actions of its clauses (`INSERT`, `UPDATE`, `DELETE`), `CREATE OR REPLACE TABLE` (MariaDB) needs `CREATE TABLE` and `DROP TABLE`, as it drops the table it replaces with its data, `CREATE INDEX` / `DROP INDEX` need `ALTER TABLE`, `ALTER VIEW` needs `CREATE VIEW`. The switches of the **Tables temporaires** (Temporary tables) group allow changing the temporary tables without touching the permanent ones: Prisme follows the temporary tables created by the editor's session, and an `ALTER`, `RENAME` or `DROP` that names only them needs these switches; `CREATE TEMPORARY TABLE` and `DROP TEMPORARY TABLE` always do. Their data stays under the switches of the data (`INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`). A table name written in another case than at its creation is taken for a permanent table. `LOAD DATA INFILE` and `LOAD XML INFILE` read a file of the server and need `INSERT` (and `DELETE` with `REPLACE`); `LOAD DATA LOCAL`, which would send a file of your machine, is refused, the session being closed by the driver otherwise. `SELECT ... INTO OUTFILE` and `INTO DUMPFILE` need **COPY TO** (writing files), and write on the server, in the folder its `secure_file_priv` allows; `SELECT ... INTO @v` sets variables, as a setting of the session, and gets no default limit. `SET GLOBAL`, `SET PERSIST`, `RESET PERSIST`, `SET GLOBAL TRANSACTION` and the resource groups need **GLOBAL** (settings of the server). With MySQL and MariaDB, the maintenance of the tables (`ANALYZE TABLE`, `OPTIMIZE`, `REPAIR`, `CHECK TABLE`, `FLUSH`) needs **Maintenance**, the plugins and components **Extensions**, the replication (`CHANGE REPLICATION SOURCE`, `START REPLICA`, `PURGE BINARY LOGS`) and the tablespaces their own switches; `KILL` needs **KILL**, and `SHUTDOWN`, `RESTART`, `ALTER INSTANCE`, `CLONE INSTANCE` and the locks of a backup need **SHUTDOWN** (group **Serveur**). MariaDB's sequences take the switches of the tables, its packages those of the functions and procedures. A statement that runs another (`PREPARE s FROM '...'`, `EXECUTE IMMEDIATE '...'`, `ANALYZE SELECT`, `SET STATEMENT ... FOR`) and a compound statement of MariaDB (`BEGIN NOT ATOMIC ... END`, `IF`, `WHILE`...) need the switches of the statements they hold; `BINLOG` and a statement whose text is computed (`PREPARE s FROM @v`) are refused. A setting of the session (`SET @v = 1`, `SET SESSION sql_mode = ...`, `SET NAMES`, `SET ROLE`, `LOCK TABLES`, `DO`) is always allowed, and so are transactions (see [Transactions](#transactions)). While **Sessions en lecture seule** (Read-only sessions), on by default, is on, the database itself refuses the writes, and Prisme refuses them all first. A procedure, function or event whose body is a `BEGIN ... END` block is written after a `DELIMITER` command (`DELIMITER //`, the body, `//`).
- **Database name required**: a `DROP` or a `TRUNCATE` whose object is named without its database (`DROP TABLE orders`) is refused, as the current database of the session would resolve it unseen, and could drop an object of another database than the one in mind. Naming the database (`DROP TABLE shop.orders`, `main.t` in SQLite) lets it through. The refusal says why and how to go around it. The guard is on by default, one switch per statement in the preferences (**Nom de base obligatoire**, between **Sessions en lecture seule** and **Écritures autorisées**): `DROP TABLE`, `DROP INDEX` (the table, for MySQL and MariaDB), `DROP VIEW`, `DROP FUNCTION`, `DROP PROCEDURE`, `DROP EVENT` and `TRUNCATE TABLE`. The temporary tables are exempt. It comes after the switches of the writes: a write that is not allowed is refused first.
- **Writes in SQLite**: SQLite has no `TRUNCATE`, no `RENAME` of a table, no functions, procedures nor events; the tooltip of each switch names the engines it concerns. The **Fichiers SQLite** (SQLite files) group adds **ATTACH** (`ATTACH` and `DETACH` written in SQL, allowed even while the sessions are read-only: the database attached is then read-only too) and **VACUUM** (`VACUUM`, `REINDEX`, `ANALYZE`, and the pragmas that write in the file). `INSERT OR REPLACE` and `REPLACE` need `INSERT` and `DELETE`, `UPDATE OR REPLACE` needs `UPDATE` and `DELETE`, `INSERT ... ON CONFLICT DO UPDATE` needs `INSERT` and `UPDATE`, `CREATE VIRTUAL TABLE` needs `CREATE TABLE`; a table of the schema `temp` is a temporary table. `CREATE TRIGGER` and `DROP TRIGGER` need the switches of the triggers. `VACUUM INTO` is always refused.

### Transactions

A transaction lives on the session of its editor: its queries run on the session's connection, one after another, and each editor has its own transactions.

- **Allowed statements**, always, without a switch, read-only sessions included: `START TRANSACTION` (`READ ONLY`, `WITH CONSISTENT SNAPSHOT`), `BEGIN`, `COMMIT`, `ROLLBACK` (`AND [NO] CHAIN`, `[NO] RELEASE`), `SAVEPOINT`, `ROLLBACK TO SAVEPOINT`, `RELEASE SAVEPOINT`, `SET [SESSION] TRANSACTION` (isolation level, access mode), `SET autocommit`. The writes inside a transaction stay under their own switches (see [Running queries](#running-queries)).
- **SQLite** writes its transactions `BEGIN [DEFERRED | IMMEDIATE | EXCLUSIVE]`, `COMMIT` or `END`, `ROLLBACK`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`; it has no `START TRANSACTION`. A statement that fails leaves the transaction open, and a query stopped inside a transaction rolls the whole transaction back.
- **ClickHouse** has no transactions: each statement takes effect by itself (see [ClickHouse databases](#clickhouse-databases)).
- **Read-only sessions**: while **Sessions en lecture seule** (Read-only sessions) is on, Prisme refuses what would lift the read-only mode, which the servers would otherwise apply: `START TRANSACTION READ WRITE`, `SET [SESSION] TRANSACTION READ WRITE`, and the variables `transaction_read_only` and `tx_read_only`. A plain `START TRANSACTION` and `SET autocommit = 0` keep the session read-only.
- **Always refused**: distributed transactions (`XA START`, `XA PREPARE`, `XA COMMIT`...; `PREPARE TRANSACTION`, `COMMIT PREPARED` of PostgreSQL): a prepared transaction outlives its session and keeps its locks.
- **Indicator**: while a transaction is open on the session, a **Transaction ouverte** (Transaction open) badge shows at the end of the editor's buttons, until its `COMMIT` or `ROLLBACK`. With `SET autocommit = 0`, a transaction opens again with the first query after each `COMMIT`, and the badge with it. A page that comes back during the transaction shows the badge again. On PostgreSQL and DuckDB, a query of the transaction that fails turns it into a red **Transaction en échec** (Transaction failed) badge: the engine refuses the next queries until the `ROLLBACK`.
- **Run all**: while a transaction is open, **Exécuter tout** (Run all) runs the queries one after another on the session, reads included, so that they see the transaction; without one, reads run in parallel on their own connections, outside any transaction.
- **End of the session**: closing the session rolls its open transaction back. While one is open, **Déconnecter** (Disconnect), closing the editor and choosing another source for it (a source, a table or a database of another source in the navigator, a connection just created) ask for a confirmation first; the window that changes the connection warns of it, and its button says the transaction will be rolled back. A connection that an editor uses, open or closed, is not deleted: the message names these editors. Without an attached page for the delay **Session gardée** (Session kept) of the connection, the session closes and its transaction is rolled back without asking.
- **Closing by the server**: `COMMIT RELEASE` and `ROLLBACK RELEASE` end the transaction, then the server closes the connection; `SET completion_type = 2` does the same at each `COMMIT` or `ROLLBACK`. The session then ends with a message, as it does after a `KILL` or a restart of the server; **Reconnecter** (Reconnect), or running a query, opens a new one.

### Writing SQL

- **Completion** (Ctrl+Space, or while typing): databases, tables, views, functions and procedures of the current database, and columns after `table.` or `alias.`. Only names are suggested, never keywords.
- **Tab** moves to the next tab stop (every 4 spaces, set by the **Indentation** field of the preferences), or indents the selected lines. **Shift+Tab** unindents them, like **Backspace** in the indentation.
- **Enter** starts a new line at the indentation of the current line.
- When the cursor leaves a line, the spaces at its end are removed, except inside a string or a quoted identifier that goes on to the next line.
- **Ctrl+Up** / **Ctrl+Down** scroll the editor by one line, without moving the cursor.
- To leave the editor with the keyboard: **Esc** then **Tab**, or **Ctrl+M** (Tab then moves the focus again).
- **Ctrl+Shift+[** folds the block at the cursor, **Ctrl+Shift+]** unfolds it.
- The editor opens where you left it, after a page reload or a reopening: cursor and selection, scroll, folded passages.
- **Enjoliver** (Beautify) rewrites the query in a consistent style: keywords and function names in capitals, table and column names as written in the catalog, `AS` before aliases, one clause per line, indented by the **Indentation** of the preferences, spaces around operators. Stored procedures and `DELIMITER` blocks are supported. Ctrl+Z undoes it. The button is active once the connection's catalog is loaded.

The editor, the results and the Pivoteur each stand under a header, its title on the left, and open and close from the activity bar. At first, the editor takes the whole height, and the results and the Pivoteur are closed. When all three are closed, the room left is grey; a panel opened again takes back the height it had when it was closed, or else shares the height with the panels already open. Running queries opens the results, which show their tabs. Drag the line between two panels to share the height between them, or use the arrow keys once the line has the focus; dragged below its smallest height, the panel under the line closes. Your layout is remembered for each editor.

### Result tabs

A query that gives several results, a `CALL` of a procedure or a compound statement of MariaDB (`BEGIN NOT ATOMIC ... END`), shows each `SELECT` it runs in a tab of its own, after the others, as it comes. When one of its queries fails, the error shows in one more tab, after the results already received.

Each query gets its own tab:

- Its **label**, without a name of yours, is **Résultat No 1**, **Résultat No 2**...: a run numbers its tabs after the largest number among the tabs still open (pinned ones included), so successive runs count up, and once every tab is closed the count starts again at 1. A refresh keeps the number of its tab. The downloaded and exported files of a tab take its label.
- A **dot** shows its progress: grey while waiting its turn, blue and pulsing while running and receiving rows, green when done, orange when you stopped it, red on failure.
- A **progress bar** on its bottom edge fills as the query advances: while the engine runs it, with the share the engine tells (DuckDB; MariaDB for some statements: an `ALTER TABLE` by copy, an index added; PostgreSQL for each phase of `CREATE INDEX`, `VACUUM`, `CLUSTER`, `ANALYZE` and `COPY`; ClickHouse, the share of the rows read), then while rows arrive, with the most advanced of that share and of the rows received out of those expected.
- The **stop** button (red square), while the query runs or waits its turn, stops this query alone; the other queries of a read run go on. Stopped during the reception, the result keeps the rows received: a **Résultat tronqué** (Cut result) badge opens the bar under the grid, its tooltip giving the rows received, and the grid, the exports and the Pivoteur work on these rows. Stopped before its first row, the tab says **Requête arrêtée.** (Query stopped).
- **Double-click** the label to rename the tab. The **pin** keeps the tab when queries are run again. The **cross** (or a middle click) closes it and stops its query. Drag a tab to move it.
- The bar under the grid shows the number of rows, the execution time (followed, while the query runs, by its stage when the engine names one: MySQL, MariaDB), the transfer time, the data received, the throughput, and the date and time (to the second) the execution ended: the instant the result reflects.
- A query that returns no rows (`INSERT`, `UPDATE`, `DELETE`, `CREATE`...) shows what it did in place of the grid, repeated at the start of its bar, each row counted once by what happened to it: **3 lignes insérées** (3 rows inserted), **1 ligne insérée, 1 ignorée** (an `INSERT IGNORE` that skipped a duplicate), **1 ligne insérée, 1 modifiée, 1 inchangée** (an `INSERT ... ON DUPLICATE KEY UPDATE`), **1 ligne insérée, 1 remplacée** (a `REPLACE`), **2 lignes modifiées sur 3 trouvées** (an `UPDATE` whose third row already had the new values), **2 lignes supprimées** (2 rows deleted), **Table vidée** (Table emptied) for a `TRUNCATE`. The id of the row inserted, in an auto-increment column, shows under it, whether the server generated it or the query wrote it (**Premier id inséré : 1042**, the id of the first row when several were inserted). A `CREATE TABLE ... SELECT` or an `ALTER TABLE` gives its rows as **lignes concernées** (rows affected); without a count, the tab says **Requête exécutée** (Query run). Warnings of the server turn the icon orange and show as a badge in the bar (**2 avertissements**); their text follows the summary, one line each, with their level and their code (**Avertissement 1265** Data truncated for column 's' at row 1). Prisme reads them right after the query, before the next one clears them: this reading shows in the console as **Diagnostic**. The server keeps 64 warnings by default: the tab says how many more it counted.

### Result grid

| Action | How |
|---|---|
| Sort | ⇅ button of a column header: ascending, descending, none |
| Refresh | Refresh button, right of the result tabs: the query runs again in its tab, for a read that gives one result |
| Filter | Funnel button, right of the result tabs: its form shows above the grid, on all columns or on one |
| Move a column | Drag its name |
| Resize a column | Drag the right edge of its header; double-click the edge to fit the longest value |
| Select | Click a cell, a row number or a column name; drag for a range; click the top-left corner for everything |
| Invert the selection | Alt+click the top-left corner: everything without a selection, nothing when everything is selected |
| Extend / add to the selection | Shift+click / Ctrl+click |
| Unselect cells | Ctrl+click on a selected cell; drag to unselect a range |
| Toggle cells | Alt+click; drag to toggle a range: each cell takes the opposite of its state before the drag |
| Select all / clear | Ctrl+A / Esc |
| Copy | Ctrl+C |
| Download as CSV | **Exporter** (Export) button, right of the result tabs, group **Fichier** (File) |
| Rows as a CTE, for MySQL or MariaDB | **Exporter** button: groups **Fichier** (as a `.sql` file), **Presse-papiers** (Clipboard) or **Éditeur** (Editor) |
| Selection as an `IN` clause | **Exporter** button, **Sélection en clause IN**: groups **Presse-papiers** or **Éditeur** (at the cursor) |
| Export the full result as CSV | **Exporter** button, then **Résultat complet en CSV (requête relancée)**; followed in the exports manager of the top bar |
| Explore the selected values (JSON, XML or text) | Button of the data explorer, in the activity bar of the editor's tab |

- **The display of the grid** is saved with its tab: the widths and the order of the columns, the sort, the filter and its form, the scroll. A page reload finds it again, and a new run gives each new tab the display of the tab it replaces, as for the [Pivoteur](#pivoteur): the widths, the order, the sort and the scroll while the columns stay the same, the filter in any case (on all columns if the columns changed).
- **Refresh** runs only a query that reads (`SELECT`, `SHOW`, `EXPLAIN`...) and gives one result. For any other query, the button stays, disabled, and its tooltip says why: the query changes the database (`UPDATE`, `CALL`...), it sets the session (`SET`, `BEGIN`...), or it is a block that can give several results (a compound statement of MariaDB, `EXECUTE IMMEDIATE`, the `EXECUTE` of a statement prepared). A click must not run a write again, nor a block whose results, or writes, its text does not tell, and whose tabs would no longer match its results one by one. Such a query runs again from the editor. A refresh keeps the tab, its name and its pin, and, while the columns stay the same, the sort and the filter. The current result stays displayed until the new one starts to arrive. While other queries run, the refresh waits for their end. During the refresh, or while it waits, the same button (crossed out) stops it: the result stays as it was. If the query fails, the result stays too, with the error above it.
- **Line breaks** of a value (`\r\n`, `\n`, `\r`) show in the cell as a `↵` marker, in the same discreet style as `NULL`, so that a multi-line value stays readable on the single line of its cell. The marker is for display only: the copy and the exports keep the value as it is.
- **Copy** is a raw copy: values as they are, separated by tabs, with column names on the first line, ready to paste into a spreadsheet. A single cell is copied as its value alone, without its column name. `NULL` is copied as an empty cell. Control characters are written literally (`\t`, `\n`, `\r`, `\0`, `\b`, `\f`…, or `\xHH`), so each value stays in one cell.
- **Download** saves a CSV file that Excel in French opens with a double click: UTF-8 with a BOM, `;` as separator. With a selection, it holds the selected cells only, an unselected cell among the selected rows and columns left empty; without one, the displayed result, sorted and filtered as on screen. The menu says which one it downloads, with its size. Columns come in the displayed order, with their names on the first line. `NULL` is an empty field and an empty string is `""`, which Excel both shows as an empty cell. Decimal numbers take the decimal comma (`3,14`), so that Excel reads them as numbers; other values are written as stored, line breaks included. Columns sharing a name refuse the download. Excel itself opens at most 1,048,576 rows, rounds integers beyond 15 digits and drops the leading zeros of codes such as `007`: the file keeps them all. Excel also reads a value that starts with `=`, `+`, `-` or `@` as a formula, which it may compute on opening: the file keeps the value as it is.
- **CTE**: the same rows (the selection, or the displayed result, sorted and filtered as on screen) become a query that gives them back, to query them again or to run them on another server:

  ```sql
  WITH ds (id, name, created_at) AS (
      VALUES
          ROW (1, 'Ada', TIMESTAMP'2026-10-12 09:32:00'),
          ROW (2, NULL, NULL)
  )
  SELECT ALL id, name, created_at
  FROM ds
  ;
  ```

  The export menu saves it as a `.sql` file (**Fichier**) or copies it (**Presse-papiers**), for MySQL (`ROW (…)`), for MariaDB (`(…)`, without `ROW`) or for PostgreSQL (each value cast to the type of its column, `'12.50'::numeric(10,2)`, `'{1,2}'::integer[]`) or for ClickHouse (each value cast too, in `SELECT * FROM VALUES (…)`), whatever the server of the editor; or writes it after the last query of the editor (**Éditeur**), in the dialect of its server, without running it. **Minimum versions**: MySQL reads the CTE from 8.0.19 (an older MySQL refuses `VALUES ROW`: its editor does not offer the insertion); MariaDB reads it in every version Prisme supports. Each value keeps its type: dates, date-times and times are typed (`DATE'…'`, `TIMESTAMP'…'`, `TIME'…'`), floating numbers carry an exponent (`1.5E0`), JSON is cast for MySQL, bytes are written in hexadecimal (`X'…'`) or as a binary string (`_binary'…'`). For DuckDB, lists, structures and maps are cast from their text to the type of their column (`CAST('[1, 2]' AS INTEGER[])`), nested types included; a union or a variant becomes text. For ClickHouse, tuples, maps, variants and geometries become text, and a statement of more than 256 KiB is refused by the server unless its setting `max_query_size` is raised. MySQL refuses a typed date whose month or day is zero (`0000-00-00`) under its default modes: such a date is written as a string for MySQL, and its column becomes text. Names are quoted only when needed, with backticks, or double quotes under the `ANSI_QUOTES` mode; backslashes in strings are doubled unless the `NO_BACKSLASH_ESCAPES` mode is active: the CTE follows the modes of the editor's session, even for another server. Not kept: the collation of strings, and the types `YEAR` (integer), `BIT` (binary string), `ENUM` and `SET` (text); a geometry becomes a binary string. Columns sharing a name, or a selection with gaps (Ctrl+click), refuse the CTE.
- **`IN` clause**: the selection becomes a list of values, to filter a query on them. One column gives `IN (1234, 2345, 3456)`, several columns one row per line, compared as a whole (`(name, id) IN (…)`):

  ```sql
  IN (
      ('val1', 1234),
      ('val2', 2345)
  )
  ```

  The export menu copies it (**Presse-papiers**) or writes it at the cursor of the editor (**Éditeur**), in place of the selected text if any. The values are those of the CTE, in the dialect and the modes of the editor's server: numbers bare, strings quoted, dates typed. A value, or a row of values, met several times is written once. `NULL` never matches in an `IN`: it is left out of a single column (a selection of `NULL` alone is refused), and a row of several columns that holds it is kept as it is. The selected rows must all be selected on the same columns, which need not be side by side: otherwise the choice stays inactive (**Sélection malformée**).
- **Full export** (**Résultat complet en CSV (requête relancée)** in the export menu) runs the query again on the server, as written, without Prisme's row limit (a `LIMIT` you wrote still applies), and writes the same CSV file in the `exports` folder of [your data](#your-data), however many rows. Columns keep their displayed order; the sort and the filter of the grid do not apply: write them in SQL (`ORDER BY`, `WHERE`). Only reads can be exported. The export runs on a read-only connection of its own, on the current database of the editor: it sees neither the temporary tables nor the variables of the editor's session, nor its open transaction. The [exports manager](#top-bar) follows it, and a message tells when its file is ready, with a **Télécharger** (Download) button.
- **Display**: the header shows each column's type (hover for the full name). Numbers and dates are right-aligned; numbers are written in plain decimal, never in scientific notation (a `DOUBLE` of 10²⁰ shows `100000000000000000000`, where the server sends `1e20`). Binary data (`BINARY`, `VARBINARY`, `BLOB`, literals `0x…` and `0b…`) is always shown in hexadecimal (`0x00`, `0x616263`), and a bit field in binary digits, as many as its type has (`BIT(1)`: `0` or `1`; `BIT(8)`: `00000111`); a text of a binary collation (`utf8mb4_bin`) stays a text. `CHAR` columns use a monospaced font, web addresses are clickable, `NULL` is shown in small grey capitals.
- **Data explorer**: a panel on the right of each editor shows the values selected in a column of type `JSON`, or in a text column that holds JSON or XML: a cell, the whole column, or ranges of it. The values are indented with 4 spaces and highlighted; numbers and texts stay exactly as stored. Several values are gathered into one document: a `[…]` array for JSON (`NULL` becomes `null`), a `<data>…</data>` element for XML (`NULL` is left out, `<?xml?>` declarations are removed). Each level folds with the arrows in the margin; the buttons fold or unfold everything, or every node at the depth of the cursor. The line wrap button wraps long lines to the width of the panel; it is off by default and your choice is remembered. The search button finds values with JSONPath or XPath (see [Searching the data explorer](#searching-the-data-explorer)). The copy button, or Ctrl+A then Ctrl+C, copies valid JSON or XML, folded parts included. Any other selection, over several columns or in a column that holds neither JSON nor XML, shows as text: each selected row under its number, then each of its cells as a paragraph under the name of its column, in bold, line breaks kept and `NULL` marked as in the grid. A value longer than six lines at the width of the panel is cut, with **Voir plus** to show it whole and **Voir moins** to cut it again; the rows are drawn as you scroll down. The copy button then copies this text, each row under a separator line `******** Ligne No 3 ********`, one `column: value` per cell. Each editor has its own explorer, which follows the selection of its grid and keeps its own search; drag its left edge to resize it, below its smallest width to close it: whether it is open and its width are remembered for the editor, and a new editor starts closed, at the default width.

### Searching the data explorer

The search button (magnifying glass) of the data explorer opens a field above the document. Type a JSONPath expression for JSON, an XPath expression for XML: the results follow as you type.

- **Selection mode**, the default: the results are highlighted in the document. Enter and Shift+Enter, or the arrows beside the field, go to the next and previous result, unfolding what hides it. The counter shows the current result and the total.
- **Filter mode**, with the funnel button: the document shows only the results, and the arrows and the counter go through them, the current one highlighted. For JSON, an array of the values found. For XML, a `<data>…</data>` element with the nodes found, attributes and texts as text. An XPath expression that computes a number, a string or a boolean (`count(//item)`) shows that value.
- The search runs on the document shown. With several values, that is the gathered `[…]` array or `<data>` element: `$[*].name`, `/data/client/name`.
- While the expression is invalid, the error shows under the field and the previous results stay. Esc closes the field.
- The copy button copies the document shown: in filter mode, the results.

#### JSONPath

JSONPath follows its standard, [RFC 9535](https://www.rfc-editor.org/rfc/rfc9535) (2024), and only it: the extensions of other tools (`^`, `~`, `@parent`, JavaScript in filters) are refused.

| Expression | Finds |
|---|---|
| `$` | The whole document |
| `$.name`, `$['first name']` | Member `name` of the root object; brackets for a name with spaces or dashes |
| `$.items[0]`, `$.items[-1]` | First, last element of the array `items` |
| `$.items[0:3]`, `$.items[::2]` | Slices: the first three elements, every other element |
| `$.items[*]`, `$.*` | All the elements of `items`, all the members of the root |
| `$..name` | Every member `name`, at any depth |
| `$.items[?@.price > 10]` | Filter: the elements whose `price` is above 10 |
| `$.items[?@.tag == 'new' && @.stock]` | Conditions with `&&`, `\|\|`, `!` and parentheses; `@.stock` alone: the member exists |
| `$.items[?length(@.tags) > 2]` | Functions: `length()`, `count()`, `match()` (the whole value matches a regular expression), `search()` (a part matches), `value()` |

Comparisons: `==`, `!=`, `<`, `<=`, `>`, `>=`; strings between single or double quotes. In a filter, numbers are compared as JavaScript numbers: an integer beyond 2⁵³ is approximated. It is still shown as stored.

#### XPath

XPath is the version built into browsers, [XPath 1.0](https://www.w3.org/TR/1999/REC-xpath-19991116/) (W3C, 1999). XPath 2.0 and later (sequences, `if`, date functions…) are not available.

| Expression | Finds |
|---|---|
| `/order` | The root element `order` |
| `/order/item` | The children `item` of the root |
| `//item` | Every `item`, at any depth |
| `//item[1]`, `//item[last()]` | The first, the last `item` of each parent |
| `//item/@id`, `//@*` | The attributes `id` of the `item`, all the attributes |
| `//item[@id = '42']` | Filter on an attribute |
| `//item[price > 10]` | Filter on the value of a child |
| `//item[contains(name, 'blue')]` | Functions: `contains()`, `starts-with()`, `normalize-space()`, `string-length()`, `not()`… |
| `//item/text()`, `//comment()` | Texts, comments |
| `//a \| //b` | Union |
| `count(//item)`, `sum(//price)` | A value: number, string or boolean |

- **Namespaces**: the prefixes declared in the document can be used (`//p:item`). XPath 1.0 has no default namespace: an element in a namespace without prefix is found with `//*[local-name() = 'item']`.
- **Blanks**: the indentation the explorer adds between elements is not part of the document, so `//text()` finds only the texts of the values.

### Pivoteur

The **Pivoteur** is the pivot table of the result shown, in a panel under the results of the editor. It works in the page, on the rows Prisme has received, after the filter of the grid: no query goes to the server, and a result limited to some rows gives the table of those rows. It computes from the first rows received: during the reception, the table follows the rows as they arrive, computed again at most once per delay (1 second by default, **Mise à jour pendant la réception** in the **Pivoteur** section of the **Préférences** of the [top bar](#top-bar)), then a last time at the end of the query. Until then, the bar under the table says that it is partial, `Calcul partiel : 334 894 lignes reçues`, and the list of the values of a filter says that it holds the values of the rows received when it opened. Folded, as it is at first, it computes nothing. It unfolds and folds by the button of its header, by a double click on the line above it, or by a drag. The editor, the results, the Pivoteur and the console can all be folded at once, and folding one leaves the others as they are.

The panel has three columns: the columns of the result, with their type and a search by name; the zones **Lignes**, **Colonnes**, **Mesures** and **Filtres** (Rows, Columns, Measures, Filters), stacked; the table, which takes the remaining width and scrolls on both axes, its headers and its labels staying in sight. The line on the right of the first two columns sets their width; each result tab keeps its widths. The bar under the table shows the rows taken into account, the groups and the duration of the computation.

| Action | How |
|---|---|
| Place a column in a zone | Drag it there, or the **+** button of its line |
| Widen or narrow the columns of the result, or the zones | Drag the line on their right, or the arrow keys once it has the focus; a double click, or Enter, gives back the default width |
| Move an element, in its zone or to another one | Drag it: the zone it passes over is framed in blue |
| Send a level to the other axis | Drag it, or its menu: **Passer en lignes**, **Passer en colonnes** (Move to rows, Move to columns) |
| Remove an element | Its menu, **Retirer** (Remove), or drag it and release it outside the zones; Esc cancels the drag |
| Name an element | Its menu, **Nommer…** (Name), or a double click on its label; Enter confirms, Esc cancels |
| Hide an element for a while | Its eye, beside its menu, or its menu, **Masquer** (Hide); the eye crossed out, or **Afficher** (Show), brings it back |
| Change the aggregate of a measure | Its menu, group **Agrégat** (Aggregate), the current one highlighted |
| Join the values of a measure into one text | Its menu, group **Agrégat**, `GROUP_CONCAT(col)`: the menu stays open and shows the group **Concaténation** (Concatenation): **Valeurs distinctes** (`DISTINCT`) to check, then **Ordre** (`ORDER BY`), **Séparateur** (`SEPARATOR`) and **Limite** (`LIMIT / OFFSET`), each with its current value, which open their submenu. A box, a key or a usual separator applies at once, a text typed at Enter, on leaving its field or when its submenu closes; Esc closes the submenu and forgets what is being typed. The separator writes a line break `\n`, a carriage return `\r`, a tab `\t` and a backslash `\\` |
| Keep a part of the dates of a level, or of `COUNT(DISTINCT)`, `MIN`, `MAX` and `GROUP_CONCAT` | Its menu, group **Précision** (Precision), the current one highlighted; **Tranche libre** (Free slice) opens a number and a unit, **Partie de la date** (Part of the date) its choices |
| Show the periods of a level of dates that hold no row | Its menu, group **Précision**, **Périodes sans valeur** (Periods without a value): **Valeur par défaut** (Default value), `NULL` or a number |
| Put the numbers of a level in classes | Its menu, group **Classes**: **Nombre de classes** (Number of classes) or **Largeur** (Width), then the lowest and the highest values if wanted; **Aucune, les valeurs** (None, the values) brings the values back |
| Show a count, a sum or an average as a share of a total | Its menu, group **Affichage** (Display): **Part du total de la ligne** (Share of row total) or **Part du total de la colonne** (Share of column total); the menu stays open and shows the line **Décimales** (Decimals), whose submenu offers 0 to 6. **Valeur** (Value) brings the values back |
| Filter on a column | Place it in **Filtres**: its menu opens, with the submenu of what its condition compares to open, its first field ready to type. Its menu holds its settings: group **Condition**, as radio choices, then the line of the values checked, of the value or of the bounds, with its current value, which opens its submenu. A choice that compares to something else keeps the menu open. A tick applies at once, a text typed at Enter, on leaving its field or when its submenu closes; a refused value shows why and changes nothing; Esc closes the submenu and forgets what is being typed |
| Filter on the dates of a column | In the menu of its filter, group **Précision** (Precision) |
| Keep the groups of a measure | Drag it into **Filtres**, or its menu, **Filtrer sur cette mesure** (Filter on this measure): the menu of the filter opens, group **Filtre** (Filter) first, whose lines **Agrégat** (Aggregate) and **Niveau** (Level) open their choices, then its condition and its values |
| Name a filter | **Nommer…** (Name) in its menu, or a double click on its label |
| Sort the values of a level | The ▲▼ button by its name, in the corner of the table: ascending, descending |
| Rank the lines by the values of a column | The ⇅ button of its header, a total included: ascending, descending, none |
| Rank the columns by the values of a line | The ⇅ button of its label, which shows under the pointer: ascending, descending, none |
| Choose the form of the lines | **Disposition** (Layout), in the header of the panel, **Mode**: **Compact**, **Plan** (Outline), **Tabulaire** (Tabular) |
| Repeat the labels of the groups | **Disposition**, **Répéter les libellés** (Repeat the labels), in **Plan** and **Tabulaire** |
| Show or hide the totals | **Disposition**, for each axis: **Total général** (Grand total), and under **Sous-totaux** (Subtotals) a box per level, with **Tout** and **Aucun** (All, None) |
| Change the width of a column of the table | Drag the right edge of its header; for the labels, the right edge of their column in the corner |
| Fit a column of the table to its content | A double click on the right edge of its header; a second one gives back its default width |

- **Levels**: the first element of a zone is the outermost level. A column can be placed several times, in a zone and on both axes (`d (Année)` in **Colonnes**, `d (Mois)` in **Lignes**): dropping it from the list always adds an element, dragging an element moves it. Its values rank in the order of the grid; `NULL` comes first, in a group of its own, apart from the text `NULL` and from the empty text. The lines are in compact form: one column of labels, indented by depth, the subtotal of a group on its line, the grand total last. A subtotal of columns stands right of its group.
- **Sorts**: the hierarchy stays: the villes of a region rank among themselves, the regions by their subtotals, and a total stays last. A tie keeps the order of the labels, an empty cell ranks like `NULL`, first in ascending order. Several measures: each column of measure ranks the lines by its own, the label of a line ranks the columns by the first measure. A click on the name of a level gives its axis back to its labels. The sorts are saved with the tab; a change of the levels of the other axis drops the sort by values. A sort lays the table out again without computing it.
- **Layout**: **Compact** gives one column of labels, indented by level, the subtotal of a group on its line. **Plan** gives one column per level, a group on its line and its members below it, in the next column. **Tabulaire** also gives one column per level, a group starting on the line of its first member and its subtotal on a line of its own below them (`Total Nord`). Without its subtotal, the line of a group stays empty in **Compact** and **Plan**, and leaves in **Tabulaire**; **Tabulaire** with repeated labels and no subtotal gives a flat table, one line per combination. On the columns, a level without its subtotal loses its column. The last level of an axis has no subtotal, and each setting follows its level wherever it goes. A layout computes nothing again: a sort by a subtotal out of sight still ranks, and the ▲▼ button of a level gives the axis back to its labels. The labels stay on the left of what scrolls while they leave half of the visible width to the values.
- **Widths**: each column of the table takes its own width, as in a spreadsheet: a column of values, a column of labels per level, or the single column of labels in **Compact**. By default, a column of values takes the width of its longest text, among its values on every line, those out of sight included, and its header, within the bounds the result grid gives its columns; a column of labels takes a width of its own. A column of values keeps its width by its labels and its measure: it follows the column when a sort moves it, and finds it again when a filter or a total that was hidden brings the column back. It lasts as long as the levels of the columns, and follows its measure when the measure moves; the width of a level follows the level. A double click fits the column to the texts drawn on screen, up to the cap of the grid. The widths are saved with the tab, and only draw the table again, without computing it.
- **Names**: a name replaces the expression of its element in the zones and in the table, and the tooltip of the element recalls the expression; an empty name gives it back. A name only changes the labels, without a new computation. The corner of the table names the levels: each level of the columns at the end of its row of headers, those of the lines on the last row.
- **Filters**: a filter leaves the grid as it is, and reads the rows the filter of the grid keeps; several filters combine by `AND`. A level dragged into the filters leaves its axis, a measure dragged there stays, and a column of the list gives a new filter each time: two filters on one column combine by `AND` too. A column of numbers or dates starts on **Entre**, another one on the list of its values, with a search. A filter takes **Dans la liste** (`IN`), **Hors de la liste** (`NOT IN`), **Égal à** (`=`), **Différent de** (`<>`), **Inférieur à** (`<`), **Inférieur ou égal à** (`<=`), **Supérieur à** (`>`), **Supérieur ou égal à** (`>=`), **Entre** (`BETWEEN`), **N’est pas entre** (`NOT BETWEEN`), **Est NULL** (`IS NULL`) or **N’est pas NULL** (`IS NOT NULL`), as ANSI SQL reads them: `BETWEEN` includes its bounds, bounds in the wrong order keep nothing, and a row whose value is `NULL` only passes `IS NULL`, or a list with `NULL` checked. A list writes `region IN ('Nord')`, its dates typed (`d IN (DATE'2026-01-15')`), and `NULL` apart (`region IN ('Nord') OR region IS NULL`). **Hors de la liste** does not offer `NULL`: `NOT IN ('Nord', NULL)` would keep no row. As long as a value is missing, the filter keeps every row. A column of dates chooses its precision, and a level or a measure dragged there keeps its own: `d (Mois) BETWEEN '2026-01' AND '2026-03'` keeps all of 31 March, and the list offers the periods (`2026`, `2026-T1`, `2026-01`, `2026-S03`, `2026-01-15 10:00:00`). The year is that of the calendar: `d (Année) = 2026` keeps 2026-12-31 and leaves out 2027-01-01, whose ISO week is `2026-S53`. A date outside of the calendar, such as `0000-00-00`, or an hour such as `25:00:00`, stops the computation under a comparison or a precision, when a row still there holds it; a list without a precision reads it as it is and can leave it out, whatever its place among the filters. A filter on a measure takes the same conditions without the lists: `SUM(montant) BETWEEN 100 AND 400`; `MIN` and `MAX` at a precision compare periods, `MAX(vendue_le (Mois)) >= '2026-03'`. Its groups are those of a level of either axis with the levels above it, by default the deepest level of the rows; a group whose measure is `NULL` leaves, except under `IS NULL`. The table is computed from the rows that remain, so its totals count the groups that remain and the table adds up, unlike `GROUP BY ROLLUP … HAVING` on a server. A value follows the kind of what it compares to: numbers compare by value, a date, an instant, an hour or a period is checked for its form, and any other text compares by code points. An expression as a filter, `LIKE` and relative dates come with the dialect of the Pivoteur.
- **Refusal**: an error of calculation, such as a sum that overflows or a cell that is not a number, empties the table and shows its message, with the value in cause. An element the engine refuses, such as the sum of a column without numbers, shows its message above the table, which keeps its last computation.

A column dropped into the measures takes its aggregate from what it holds; the keys come from the metadata of the result and from the catalog of the connection, and a computed column has none:

| Column | Aggregate |
|---|---|
| Of a primary key | `COUNT(*)` |
| Of a foreign key | `COUNT(col)` |
| Another number | `SUM(col)` |
| Anything else | `COUNT(col)` |

The menu of a measure gives them all. `NULL` values are left out, and a total reads the rows of its whole group: the total of a `COUNT(DISTINCT col)` counts the distinct values of that group.

| Aggregate | Columns | Result |
|---|---|---|
| `COUNT(*)`, `COUNT(col)`, `COUNT(DISTINCT col)` | Any | The rows, the values, the distinct values |
| `SUM(col)`, `SUM(DISTINCT col)` | Numbers | Exact for integers and decimals, `DOUBLE` for floats; `NULL` without a value; an overflow stops the computation |
| `AVG(col)`, `AVG(DISTINCT col)` | Numbers | Exact at the scale of the column + 4, rounded away from zero, as MySQL and MariaDB write it (`1.5000` for 1 and 2); `DOUBLE` for floats |
| `MIN(col)`, `MAX(col)` | Any | Numbers compared by value, texts by code points (`A B a b`); the cell is shown as it is |
| `GROUP_CONCAT(col)` | Any | The values joined into one text, in the order chosen, as MariaDB writes them |

`GROUP_CONCAT(col)` takes the settings of MariaDB, in a panel beside its measure. **Valeurs distinctes** (`DISTINCT`) keeps each value once, the values compared by code points. **Ordre** (`ORDER BY`) ranks the values by keys, each one a column of the result, ascending (`ASC`) or descending (`DESC`); a `NULL` key comes first in ascending order, as in MariaDB, and a tie keeps the order of the rows. Without a key, the values follow the order of the rows of the result. **Séparateur** (`SEPARATOR`), `, ` by default, is kept as it is typed, its spaces included, and can be empty. **LIMIT** keeps that many values after their order, and **OFFSET** skips the first ones, after a `LIMIT` only, as MariaDB writes it; a window beyond the values gives an empty text. The zones and the table write the measure in full, `GROUP_CONCAT(DISTINCT ville ORDER BY montant DESC SEPARATOR ' | ' LIMIT 5 OFFSET 1)`; the menu names it `GROUP_CONCAT(ville)`. A text longer than its limit, 1,000 bytes by default (**Préférences** of the [top bar](#top-bar)), is cut between whole values and ends with `…` and the number of values left out, `Lille, Nice, …(2)`: the text, its mark included, stays within the limit, and a first value too long gives the mark alone, `…(3)`. A sort of the table by this measure compares its texts by code points. It gives no filter for now: the filters refuse it, and its menu does not offer **Filtrer sur cette mesure**.

`COUNT`, `SUM` and `AVG`, with or without `DISTINCT`, can show each value as the share it makes of a total, in percent, in place of the value itself (group **Affichage** of their menu). **Part du total de la ligne** divides each cell by the total of its line, the row total; **Part du total de la colonne**, by the total of its column, the column total. The total itself reads `100 %`, whether the layout shows it or not. The share is rounded away from zero, to the whole number by default, or to 1 to 6 decimals (group **Décimales**), and is written with a point, as the other numbers of the table, then a narrow space and `%`: `12.5 %`. A total of 0 (`SUM` of 5 and -5) or `NULL` gives `NULL`, as MySQL, MariaDB and SQLite divide by zero. The share of an average divides it by the average of its total: the shares of a line or of a column do not add up to 100 %. A sort of the table by this measure follows the shares shown; a filter on this measure compares its values, not its shares. The zones name the measure after its total, `SUM(montant) (% ligne)`, unless it has a name of its own. A measure that changes to `MIN`, `MAX` or `GROUP_CONCAT` shows its values again.

An element of any zone can be hidden for a while, by its eye or its menu: greyed, its eye crossed out in blue, it keeps its place, its name and its settings, and the table is computed without it. A hidden filter keeps no row out; with every measure hidden, the table shows as it does without measures. The sorts and the widths of the table stay: shown again, the element finds the order and the widths it had. While a level of the columns is hidden, a sort by a column of values of the full table ranks nothing, its column being out of the table. The hidden elements are saved with the tab, and stay hidden after a reload.

The menu of a level of a `date` or `datetime` column sets its precision, what the level keeps of its dates. The periods rank in the order of time. A precision of the time truncates it to its unit, as `DATE_TRUNC` does: `10:59:59.999999` falls in the hour `10:00:00`, and a date written without a time, at midnight. The name of an element gives only the unit of such a precision: `vue_le (Horodatage (µs))`.

| Précision | Keeps | For 2027-01-01 10:30:15.123456 |
|---|---|---|
| **Siècle** (Century) | The century, named by the first two digits of its years: 2000 to 2099 | `20XX` |
| **Décennie** (Decade) | The decade: 2020 to 2029 | `202X` |
| **Année** (Year) | The year of the calendar, that of the date | `2027` |
| **Semestre** (Half-year) | The half of the year | `2027-H1` |
| **Trimestre** (Quarter) | The quarter of the calendar | `2027-T1` |
| **Mois** (Month) | The month of the calendar | `2027-01` |
| **Semaine** (Week) | The ISO 8601 week, which starts on Monday | `2026-S53` |
| **Date** | The day; on a `date` column, its values as they are | `2027-01-01` |
| **Horodatage** (Timestamp) | On a `datetime` column, its values as they are, as the result grid shows them | `2027-01-01 10:30:15.123456` |
| **Horodatage (hh)** | The hour, its minutes and seconds at 0 | `2027-01-01 10:00:00` |
| **Horodatage (hh:mm)** | The minute, its seconds at 0 | `2027-01-01 10:30:00` |
| **Horodatage (hh:mm:ss)** | The second, without its fraction | `2027-01-01 10:30:15` |
| **Horodatage (hh:mm:ss.ms)** | The millisecond, three digits, as a `TIMESTAMP(3)` | `2027-01-01 10:30:15.123` |
| **Horodatage (hh:mm:ss.µs)** | The microsecond, six digits, as a `TIMESTAMP(6)` | `2027-01-01 10:30:15.123456` |

**Tranche libre** (Free slice) cuts the time in slices of a number of units, 15 minutes or 2 weeks, each one named by its start: `2027-01-01 10:30:00`. They follow one another without a break, as `time_bucket` of DuckDB counts them: from 2000-01-01 for months and longer units, from the Monday 2000-01-03 for the others. A slice of 7 minutes therefore does not start again at each hour.

**Partie de la date** (Part of the date) puts all the years together: the quarter of the year (`1`), the month (`01`), the ISO week (`53`), the day of the month (`01`), the day of the week (`5`, 1 being Monday) and, for a `datetime` column, the hour (`10`), the minute (`30`) and the second (`15`).

A period that holds no row is left out. **Périodes sans valeur** (Periods without a value), in the menu of a level of dates, shows those that stand between the first and the last date: with their default value, 0 for a count or a sum and `NULL` for an average, `MIN`, `MAX` or `GROUP_CONCAT`, with `NULL`, or with a number. Under a level of years, a level of months shows the months of each year. A part of the date shows all its values. A level adds nothing beyond 100,000 of these periods, and the bar under the table says so.

A level of numbers can put them in classes, as a histogram does: `0 – 10`, `10 – 20`. A class holds its first number and leaves its last one to the next class. **Largeur** (Width) sets the size of the classes, which start at its multiples, or at the lowest value when one is given. **Nombre de classes** (Number of classes) takes the smallest round width, 1, 2 or 5 followed or preceded by zeros, that makes at most that number of classes; between a lowest and a highest value both given, it makes exactly that number. The numbers out of these two values form groups of their own, `< 0` and `> 100`, so that the totals lose nothing. **Classes sans valeur** (Classes without a value) shows the empty classes between the first and the last one, as the periods above. The classes follow the rows kept by the filter of the grid.

`COUNT(DISTINCT col)`, `MIN(col)`, `MAX(col)` and `GROUP_CONCAT(col)` of a `date` or `datetime` column take a precision too, in the group **Précision** of their menu: `COUNT(DISTINCT vendue_le (Mois))` counts the months that hold a row, `MIN(vendue_le (Mois))` gives the first one, `2026-01`, and `GROUP_CONCAT(vendue_le (Mois))` joins the month of each row. Another aggregate reads the values as they are, and a measure that changes to it leaves its precision.

A date outside of the calendar stops the computation under a precision, of a level or of a measure: the table empties, and the message gives the value and its row. MySQL and MariaDB can hold such dates (`0000-00-00`, `2026-03-00`); the calendar holds the years 0001 to 9999. Without a precision, it stays a value of its own. To leave its rows out, use the filter of the grid, or a filter on the values of this column: a row left out stops nothing.

The configuration belongs to its result tab, and is saved with it: a page reload and a refresh find it again. A new run gives each new tab the configuration of the tab it replaces: the tab of the same text at the same rank, else of the same text, else of the same rank. An element follows its column by name; the element of a lost column leaves its zone, except `COUNT(*)`, a column that holds no dates any more loses its precision, in a level, a measure or a filter, and one that holds no numbers any more loses its classes.

### Charts

A result can be drawn as a chart: **Graphique** (Chart), beside **Tableau** (Table) in the bar of the result tabs, puts the chart in place of the grid. Prisme proposes what to draw after the types of the columns, from the first rows received: the figures along the dates, else by the first column of names. The chart follows the rows as they arrive, and keeps those that the filter of the grid keeps.

Its settings stand on its right, by category; the sliders button closes them.

- **Type de graphique** (Kind of chart): lines, bars, pie, donut, histogram, Sankey, ranking, radar, funnel, gauge, radial bars, units, waffle, heatmap, calendar. The columns chosen stay when the kind changes.
- **Données** (Data): the column of X, the figures, their computation (sum, average, count, lowest, highest, or the values as they are), the series. Dates are grouped by period, from the second to the decade, or by part, all years together (month, day of the week...): each year then has its own series.
- **Apparence** (Appearance): the palette, then the color and the order of each series: drag its grip, or use the arrow keys on it.
- **Forme** (Shape): what belongs to the kind. For a gauge, its bounds, a target and colored zones. For units, the mark (a disc, a square, ten outlines, an SVG path of your own, or an image, by its address or from a file) and how the marks stand together (grid, half circle as an assembly, circle, groups, columns, funnel, or inside an outline), each arrangement with its settings. For a heatmap, the cells and their colors.
- The other categories: numbers and money, axes, fixed lines (a target, a date), texts, tooltip.

A setting starts from the one of the preferences (**Graphiques** section). Changed in a chart, it is in bold, with a button that gives its value back; **Tout rétablir** (Restore everything) gives them all back, and leaves the kind. The chart is saved with its tab, and a new run gives it to the new tab.

Units, waffles and heatmaps take dates too: with a date and a second column, units and waffles make one drawing per period; a heatmap has one column per period, and a calendar one cell per day. An image given by its address is read from its site each time the chart is drawn; that of a file is kept with the chart, and redrawn at 128 pixels when it is too large.

### Console

The console, at the bottom of each editor's tab, shows what Prisme does besides the results, for this editor: the queries its session, its object navigator and its full exports send, the messages written for it, and the notifications shown while it was on screen. Tick **Tous les éditeurs** (All the editors) to see those of every editor instead, with the queries Prisme sends outside the editors (connection test) and the rest of its messages; the choice holds for every console. The console opens and closes from the activity bar. Drag its top edge to change its height; dragged below its smallest height, it closes. Whether it is open and its height are remembered for each editor; a new editor starts with it closed.

The **Historique** (History) tab lists every query sent to your servers, the oldest at the top: those of your editors, and those Prisme sends itself (opening of a session, object navigator, connection test, interruption, warnings of a query). New queries show as they are sent. Passwords of the server's own syntaxes are masked (`'***'`): `IDENTIFIED BY`, `PASSWORD('…')`, `SET PASSWORD`, `MASTER_PASSWORD`, `OPTIONS (PASSWORD …)` of `CREATE SERVER`…; the data of your databases stay as written, and the text of your editors keeps everything as typed. Each line gives:

| Column | Content |
|---|---|
| **#** | Number of the query in the history |
| **Heure** (Time) | Time it was sent; the date shows in its tooltip |
| **Action** | What sent it: **Session**, **Exécuter** (Run), **Exécuter tout** (Run all), **Exécuter précisément** (Run exactly), **Rafraîchir** (Refresh), **Base courante** (Current database), **Interruption**, **Navigateur** (Navigator), **Test de connexion** (Connection test), **Export** (full export), **Diagnostic** (reading of the warnings of a query, right after it); the connection shows in its tooltip |
| **Message** | The query on one line, then its error in red if it failed, or **arrêtée par l’utilisateur** (stopped by the user) in orange if you stopped it; the full query shows in its tooltip |
| **Lignes** (Rows) | Rows read, preceded by "+" when the result was truncated ("+1 000"), or rows changed by a write; "—" otherwise |
| **Exécution** (Execution) | Execution time, until the result, or until the columns for a result read row by row |
| **Transmission** | Transfer time of the rows of a result read row by row; "—" when not measured |

The **Debug** tab lists the messages of Prisme: those its terminal shows (the same level, see [Command-line options](#command-line-options)), and the notifications of the interface, such as **Sélection copiée** (Selection copied). Each line gives its number, time, level (**Erreur**, **Avertissement**, **Info**, **Debug**, **Trace**), source (**Serveur** or **Interface**; the module of the server shows in its tooltip) and message.

Both tabs are kept in the internal database, 30 days by default: the **Historique des requêtes** and **Messages de débogage** fields of the **Console** section of the preferences change it, from 1 to 3,650 days. Older lines are deleted when Prisme starts, then every hour. The interface shows their last 2,000 lines; scrolling up to the top of the list reads the older ones. The button at the right of the tabs clears the list of the tab shown, as it is shown: **Effacer l’historique de l’éditeur** (Clear the history of the editor) and **Effacer le debug de l’éditeur** (Clear the debug log of the editor) delete the lines of the editor; with **Tous les éditeurs** ticked, **Effacer l’historique de tous les éditeurs** deletes your whole history, **Effacer le debug de tous les éditeurs** the whole debug log.

### Top bar

- **Nouveau** (New): opens a new SQL editor, on the connection of the active editor (see [Editors](#editors)). Its chevron opens a menu of what it creates: **Éditeur** (Editor), the same, or, from its submenu, an editor on a connection or on one of its databases, **Carnet** (Notebook), a [notebook](#notebooks), or **Connexion** (Connection), a new connection in the window of the [connections](#connections).
- **Exports**: the file icon opens the exports manager, the list of your [full exports](#result-grid), the most recent first; a blue dot pulses beside the icon while an export runs. Each export shows its file name (the query in its tooltip), its state in a colored badge (**en cours**, **prêt**, **échoué**, **arrêté**, **interrompu**: running, ready, failed, stopped, interrupted), a **fichier manquant** (missing file) badge when its file was deleted outside Prisme, its connection, the rows written, the size of its file, its duration and its throughput; while it runs, the completed share too, when it is known: the share the engine tells (DuckDB), or the rows written out of the total of a displayed result that Prisme's limit did not cut, the most advanced of the two. Its buttons stop a running export (its partial file stays), download the file of an ended export, partial for a stopped, failed or interrupted one, and **Retirer** (Remove) an export with its file. The folder is never cleaned automatically: the head of the manager shows the room the files take. Warnings tell of more rows than Excel opens, or of the cause of a failure. Files of the folder that no export lists (copied there, internal database replaced) are counted apart, with a **Retirer** button that deletes them. An export running when Prisme stops shows as **interrompu** (interrupted) at the next start, its partial file kept, with the rows it holds.
- **Synchronisation**: Prisme saves every change as you go in its local database, and reads it back from there. A database icon shows the state, explained by its tooltip: a check mark when everything is saved, a down arrow while reading, a clock arrow while changes wait for the delay of their save, an up arrow while saving, a cross when the last save was refused (plain database icon: nothing exchanged yet).
- **Theme**: the switch of the top bar, **Clair / Système / Sombre** (Light / System / Dark), sets the theme of the whole interface. **Système** follows your computer's setting.
- **Account** menu, the round avatar with your initials (those of your first and last names, or the first letter of your email address). The menu opens on your name and your email address, above its choices:
  - **Profil** (Profile): your first and last names, and your email address (read-only);
  - **Connexions** (Connections): the window of your [connections](#connections);
  - **Bibliothèque** (Library): the [library](#library) of your saved editors and notebooks, and of the drafts;
  - **Préférences** (Preferences): one window for the settings, in sections listed on its left; each setting says under its name what it changes, and **Enregistrer** (Save) saves them all:
    - **Langue** (Language): the language of the interface, each one shown with the flag of its main country; **Automatique** (Automatic), the default, takes the language of the browser when Prisme has it, English otherwise;
    - **Requêtes** (Queries): the default row limit; **Fuseau horaire des sessions** (Time zone of the sessions), the time zone of the sessions of PostgreSQL, DuckDB and ClickHouse, a name such as `Europe/Paris`, empty for that of the system (DuckDB) or of the server, for the sessions opened afterwards; **Horodatages avec fuseau** (Timestamps with time zone), the text of a `TIMESTAMPTZ` in the results and the exports, in the time zone of the session (by default) or in UTC;
    - **Protections**: **Sessions en lecture seule** (Read-only sessions), on by default: each query session asks the database to refuse its writes, on top of Prisme's own check; **Nom de base obligatoire** (Database name required), the `DROP` and `TRUNCATE` statements that must name the database of their object, all on by default; **Écritures autorisées** (Writes allowed), the switches of the writes, one row per object and one column per verb, greyed out while the sessions are read-only;
    - **Éditeur SQL** (SQL editor): the **Indentation** of the editor and of **Enjoliver**, from 1 to 8 spaces (4 by default), the **Enregistrement du texte** (Save of the text): the delay between the last change of the text of an editor and its save, from 0.1 to 10 seconds (1 by default; the position of the cursor and the panels of the editor wait as long), the **Taille du texte** (Size of the text): the largest text of an editor that is saved, from 1 to 50 MB (10 by default; a refused save tells its cause in a toast, kept by the console, and under the icon of the synchronisation; a text of more than 64 MB cannot be run), and the **Purge des brouillons fermés** (Purge of the closed drafts): the days a closed draft stays reopenable before it is deleted with its results, from 1 to 3,650 (1 by default);
    - **Carnets** (Notebooks): the largest automatic height of the SQL of a cell, from 4 to 50 lines (10 by default); the height of the results, from 3 to 50 rows (8 by default); the width of a new notebook, from 50 to 100% (100 by default); the links drawn side by side in the list of the cells, from 1 to 20 (10 by default), and the gap between two of them, from 2 to 8 pixels (3 by default);
    - **Pivoteur**: the longest text of a `GROUP_CONCAT` of the [Pivoteur](#pivoteur), from 100 to 1,000,000 bytes (1,000 by default); **Mise à jour pendant la réception** (Update during the reception), the shortest delay between two computations of its table while the rows arrive, from 0.2 to 60 seconds (1 by default);
    - **Console**: how many days the [console](#console) keeps its history and its debug log;
    - **Bases distantes** (Remote databases): the reading of the databases held on a web server (`http`, `https`): **Délai de connexion** (Connection timeout), from 1 to 300 seconds (10 by default); **Durée d’un téléchargement** (Download duration), from 1 to 1,440 minutes (5 by default); **Taille la plus grande** (Largest size), from 1 MB to 100 GB (1,000 MB by default); **Copies inutilisées** (Unused copies), the days after which Prisme deletes its copy of a remote database no session opened, from 1 to 3,650 (30 by default).

### Updates

Prisme looks for a newer version on GitHub when it starts, then once a day, and tells you with a blue pill after its version in the top bar (**v0.21.0 disponible**). The pill opens the notes of the release, its size, and the **important changes** (lines `Breaking:`) of the versions you skipped; **Télécharger** (Download) then **Installer et redémarrer** (Install and restart) update Prisme, which waits for your running statements, transactions and exports (**Installer quand même**, Install anyway, cuts them), keeps a copy of its database and of the previous executable, and goes back to the previous version by itself if the new one does not start. **Plus tard** (Later) closes the pill, **Ignorer cette version** (Ignore this version) hides it until a newer one is published. The files of the downloaded executables are checked against the `SHA256SUMS` of the release. In a container, or in a folder Prisme cannot write, it only warns.

The account menu has **Rechercher une mise à jour** (Check for updates). In the preferences, **Mises à jour** (Updates) chooses what Prisme does with a new version (warn only, download and offer, or install by itself when nothing runs), shows the last check, lets you stop ignoring a version and go back to the previous version; **Versions** shows the installed version and platform (with a **Copier** button for a report of a problem) and the history of the versions on a timeline. After an update, the preferences open once on **Versions**. `--no-update-check` turns the search off for a launch.

## Your data

Prisme keeps its data in a folder of your user account:

| System | Default folder |
|---|---|
| Windows | `%APPDATA%\Prisme` |
| Linux | `~/.local/share/Prisme` |

It holds two files that go together:

- **`prisme.db`**: the internal database (settings, connections, editors, results, history of the queries, debug log). It also keeps the display: the theme, the panels and their sizes, the object navigator, the position in the SQL text, the columns, sort, filter and scroll of each result grid, the console. Opening Prisme from another browser or another computer finds them as you left them; the browser itself only keeps a copy of the theme, for the first paint.
- **`prisme.key`**: the master key, created on first launch. It encrypts the passwords of your connections.

The **`exports`** folder holds the files of the full exports, until you remove them from the exports manager. The **`cache`** folder holds the copies of the SQLite databases read from a web server, each deleted once no session opened it for the days set in the preferences.

- **Back up** both files. Without the key, saved passwords cannot be read and must be typed again; everything else is kept.
- **Protect** the folder: whoever has both files can read the saved passwords. By default, only your user account can read it.
- **Never edit `prisme.key`**: Prisme refuses to start with an invalid key, and never overwrites it.

## Translating Prisme

The interface is available in five languages: French, English, Spanish, German and Italian. It follows the language chosen in the preferences, else the first language of the browser that Prisme has, else English.

Help is welcome:

- **Correct a text**: a wording that reads badly, a term that is not the one your field uses, a typo. A correction is a pull request on the file of your language.
- **Add a language** (guide: [`docs/guides/TRANSLATING.md`](docs/guides/TRANSLATING.md)): a new language is a folder of text files, copied from English and translated. It appears in the preferences once merged, and the texts it lacks show in English meanwhile.
- **Keep one voice**: a text names an action by an infinitive or a noun and addresses the reader only when it must; the same term names the same thing everywhere.

The values of the result grids are never translated: they stay as the database holds them.

## Developers

Building from source, tests, internal API, continuous integration and releases: see [guides/DEVELOPER.md](docs/guides/DEVELOPER.md).

## License

MIT, see [LICENSE](LICENSE).
