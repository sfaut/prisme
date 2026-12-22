# Prisme: developer guide

[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Frust-toolchain.toml&query=%24.toolchain.channel&label=rust)](../rust-toolchain.toml)
[![vue](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/vue?filename=web%2Fpackage.json&label=vue)](../web/package.json)
[![typescript](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/dev/typescript?filename=web%2Fpackage.json&label=typescript)](../web/package.json)
[![axum](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.axum.version&label=axum)](../crates/server/Cargo.toml)
[![tokio](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.tokio.version&label=tokio)](../crates/server/Cargo.toml)
[![sqlparser](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fdialects%2FCargo.toml&query=%24.dependencies.sqlparser.version&label=sqlparser)](../crates/dialects/Cargo.toml)
[![mysql_async](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fconnectors%2FCargo.toml&query=%24.dependencies.mysql_async&label=mysql_async)](../crates/connectors/Cargo.toml)
[![rusqlite](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.rusqlite.version&label=rusqlite)](../crates/server/Cargo.toml)
[![vite](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/dev/vite?filename=web%2Fpackage.json&label=vite)](../web/package.json)
[![tailwindcss](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/tailwindcss?filename=web%2Fpackage.json&label=tailwindcss)](../web/package.json)
[![reka-ui](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/reka-ui?filename=web%2Fpackage.json&label=reka-ui)](../web/package.json)
[![codemirror](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/codemirror?filename=web%2Fpackage.json&label=codemirror)](../web/package.json)
[![pinia](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/pinia?filename=web%2Fpackage.json&label=pinia)](../web/package.json)
[![lucide](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/@lucide/vue?filename=web%2Fpackage.json&label=lucide)](../web/package.json)

How to build Prisme from source, run it in development, test it, and how it is delivered. For using Prisme, see the [README](../README.md).

The backend is written in Rust (`tokio`, `axum`), the interface in Vue 3 and TypeScript (Vite). Both are delivered as a single executable that embeds the compiled interface. Design decisions are in the [other documents](#design-documents) of this folder.

## Prerequisites

| Tool | Role | Windows installation |
|---|---|---|
| Rust (through `rustup`) | Backend build, and the engine of the Pivoteur compiled to WebAssembly for the interface. The exact version and the `wasm32-unknown-unknown` target are pinned by `rust-toolchain.toml` and installed on the first `cargo` command. | `winget install Rustlang.Rustup` |
| Visual Studio Build Tools (C++) | MSVC linker, and build of the embedded SQLite. | `winget install Microsoft.VisualStudio.2022.BuildTools`, with the "Desktop development with C++" workload |
| Node.js and npm | Vue interface. | `winget install OpenJS.NodeJS` |
| Docker Desktop | The MySQL and MariaDB development servers (see "Development servers"). The engine must be running. | `winget install Docker.DockerDesktop` |
| sccache (recommended) | Compiler cache: the C++ of DuckDB compiled once for every target folder and profile (see "Build times"). | `winget install Mozilla.sccache`, or the executable of its [releases](https://github.com/mozilla/sccache/releases) in `~/.cargo/bin` |

## Running from source

From the repository root:

```
cargo run
```

Prisme then serves the API and the compiled interface on <http://prisme.localhost:10000> (or the port chosen on first launch, see the [README](../README.md#first-launch)). If the interface has never been compiled, the home page explains how to compile it.

- Options go after `--`, for example `cargo run -- --data-dir ./tmp` for a throwaway data folder (ignored by Git). `cargo run -- --help` lists them.
- Use of the API: `cargo run -- --verbose` writes each request (method, path, status, duration) and each message of the query sessions, without their content (`crates/server/src/api_log.rs`).
- More detailed logs: set `RUST_LOG` first, `$env:RUST_LOG="debug"` in PowerShell.
- `./rebuild.ps1` stops the running Prisme, compiles the interface (`npm run build`) and the backend (`cargo build`), then starts Prisme again in the terminal. `-Release` uses the release build, `-Force` also stops the other Prisme executables (a downloaded release, `prisme-v0.3.0-windows-x86_64.exe`), `-Verbose` starts Prisme with `--verbose`; Prisme's other options go after `--` (`./rebuild.ps1 -- --data-dir ./tmp`).

## Working on the interface

There are two ways to see the interface, at two different addresses:

| Address | Serves | Updated |
|---|---|---|
| <http://prisme.localhost:5173> (`npm run dev`) | the sources, live, through Vite, which forwards the API to Prisme | on every save, without reloading |
| <http://prisme.localhost:10000> (`cargo run`) | the compiled interface, `web/dist` | only after `npm run build`, then a page reload |

For interface work, use Vite, with two terminals at the repository root:

```
cargo run
```

```
cd web
npm install          # the first time, or after a dependency change
npm run dev
```

Then open <http://prisme.localhost:5173>. Vite announces `localhost:5173`, which serves the same page, but under the origin shared by every tool served on `localhost`: under `prisme.localhost`, the local storage of Prisme stays its own. The page on port 10000 keeps showing the last `npm run build` until the next one.

`npm run dev`, `npm run build` and the Vitest tests first build the engine of the Pivoteur (`crates/web-engine`) with Cargo, for `wasm32-unknown-unknown` (`pivotEngine` in `web/vite.config.ts`): the page imports the module as `@pivot-engine?url`, which the development server serves from Cargo's target folder and the build copies into `web/dist`. After a change of `crates/store`, `crates/pivot` or `crates/web-engine`, restart `npm run dev`.

### Components

A component is named after its area of the interface, as the README calls it, then after its role: `NavigatorPanel`, `EditorView`, `ResultGrid`, `PivotLayoutPopover`, `ConsoleHistoryTable`. One suffix per role: `Panel` for a panel of the screen (header, activity bar), `Popover` for settings floating beside an element, `Submenu` for the fields of a setting in a submenu of a menu, `Dialog` for a modal window, `Bar` for a bar, `Tab` for a tab and `View` for its content, `Grid` for a grid of data, `Table` for a list of the console. A component made for one parent starts with its name (`PivotFilterValues` in `PivotFilterListSubmenu`); the base components start with `Ui`, the splitters with `Split`.

Each area has its folder in `web/src/components/` (see "Repository layout"), with its components, the modules that carry its notions (`pivot/pivotConfig.ts`, `result/csv.ts`) and its tests (`__tests__/`); another area imports them from there (`@/components/result/typeIcons`). Inside a folder, imports are relative. A module of no area goes to `web/src/utils/`.

### Messages

The interface writes the messages of the errors (`web/src/api/messages.ts`): a sentence of Prisme, then, when another program explains the failure (a server, an engine, a driver, the system, the SQL parser), the sentence that names it ("DuckDB a répondu (Catalog Error)", "Le serveur MySQL a répondu (erreur 1146, SQLSTATE 42S02)") and its answer as it was written (`quoted`). A message is a structure, `Message`: the text of Prisme, and the answer of the other program apart (`answer`, its author and its text), never mixed into the text; `flatText` writes both in one string for what takes text only (logs, tooltips, the diagnostics of the editor). Every place that shows a message goes through `UiMessage` (`components/ui/`), the one component of the messages: alone in its container (toasts, the "Vérification" step), or in a banner when it has a tone (information, success, warning, error, `components/ui/tones.ts`, whose colors and icons the toasts share). It shows the text of Prisme, the author as a caption, then the answer preformatted, in monospace with its spaces and line breaks kept, behind a line of the color of the message; a line too long scrolls instead of wrapping, so that the carets of an engine (`^^^`) stay under the word they point at, the same way for every engine. A code of the engine that is a number (SQLite) follows its name; one that is a name (`DatabaseCatalog`, from the C interface of DuckDB) repeats it, and is left out.

### Saved display

Every setting and every adjustment of the user is saved on the server side, in the internal database, and comes back after a page reload, on another browser, and when a closed editor is reopened. A new setting or adjustment joins one of the documents below, and its row in the tables of this section, in the same change. The browser's local storage keeps one key only, `prisme.app.colorMode`: a copy of the theme (`system`, `light` or `dark`), read before the settings so that the first paint has the right theme, then rewritten with the value of the database and kept in sync with it (`web/src/utils/colorMode.ts`). The keys `prisme.*` that held settings before are removed as the interface starts, without migration.

Common rules:

- One JSON document per owner: the user (`users.display`, plus the column `users.theme`), the editor (`editors.display`), the result tab (`result_tabs.grid`). The types are defined in Rust (`user_display.rs`, `editor_display.rs`, `grid_display.rs`) and generated for TypeScript by `ts-rs`; keys in `snake_case`.
- A field added later takes `#[serde(default)]`: an older or partial document is still read, its missing fields at their default. In the database, an empty string means nothing saved: the interface then starts from its defaults (`defaultUserDisplay`, `defaultEditorDisplay`, `startingLayout`).
- Each panel has the same shape: `{ open, size }`, `size` in CSS pixels, `null` for the default size of the theme or a share of the room.
- The page sends the whole document on each change, shortly after the last one (300 ms, `utils/deferredSave.ts`; the display of an editor waits as long as its text, `editor_save_ms`, as it holds the position of the cursor, which moves at every key typed); a save waiting for its delay goes out at once, with `keepalive`, when the page is hidden or closed, and before an editor closes.
- A change waiting for its save shows in the synchronisation state of the top bar (`api/sync.ts`) from the change to the end of its save: `markPending` at the change, `clearPending` once saved or dropped. The state is `pending` while the change waits for its delay, `writing` only while a request runs. Any save made later than the change itself (delay, grouping of changes) declares itself that way, so that "synchronised" only shows once everything is in the database; `deferredSave` does it for its documents, the editors store for the SQL texts.

**User** (`GET` / `PUT /api/display`, `userDisplay` store, read before the interface is mounted):

| Field | Type | Default | Role |
|---|---|---|---|
| `theme` | `system` / `light` / `dark` | `system` | Theme of the interface; column `users.theme`, with its `CHECK` |
| `active_editor` | id or `null` | `null` | Editor shown; `null`, or an editor no longer open: the first one |
| `console.tab` | `history` / `debug` | `history` | Tab of the console |
| `console.all_editors` | boolean | `false` | The lists show the elements of all the editors |
| `console.filters_open` | boolean | `false` | The buttons of the filters are shown |
| `console.history_filter.action` | strings | `[]` | Actions kept by the history; all of them when empty |
| `console.debug_filter.level`, `.source` | strings | `[]` | Levels and sources kept by the debug log; all of them when empty |
| `explorer.wrap` | boolean | `false` | The data explorers wrap long lines |

**Editor** (`editors.display`, `PUT /api/editors/{id}/display`, `editorDisplays` store, received with the editors):

| Field | Type | Default | Role |
|---|---|---|---|
| `panels.navigator` | panel | open | Object navigator; its size is a width |
| `panels.explorer` | panel | closed | Data explorer; its size is a width |
| `panels.editor` | panel | open | SQL editor; it fills the height the others leave, without a size of its own |
| `panels.results` | panel | closed | Results; its size is a height |
| `panels.pivot` | panel | closed | Pivoteur; its size is a height |
| `panels.console` | panel | closed | Console; its size is a height |
| `navigator.expanded` | keys | `[]` | Open nodes of the tree (`navigatorNodes.ts`) |
| `navigator.scroll_top` | number | `0` | Scroll of the tree, in CSS pixels |
| `navigator.tables_by_rows` | keys | `[]` | "Tables" folders sorted by row count; the others by name |
| `navigator.comments` | boolean | `false` | The comments of the objects are shown after their label and note (see "Comments of the objects") |
| `active_result` | id or `null` | `null` | Result tab shown; `null`, or a tab no longer there: the first one |
| `sql.anchor`, `sql.head` | numbers | `0` | Selection in the SQL text, in UTF-16 code units; `head` is the cursor |
| `sql.top` | number | `0` | Start of the first line shown at the top of the editor |
| `sql.folds` | `[from, to]` pairs | `[]` | Folded passages of the SQL text |

The positions in the SQL text are brought back within the text when it is shorter (`withinText`, `editorPosition.ts`).

**Result tab** (`result_tabs.grid`, `PUT /api/results/{id}/grid`, `gridDisplay.ts`, read with the tabs of the editor):

| Field | Type | Default | Role |
|---|---|---|---|
| `columns` | names | — | Columns of the result the display was made on, in the order of the `SELECT` |
| `widths` | lengths or `null` | `[]` | Width given to each column, by index in the `SELECT`, a CSS length relative to the root; `null`: estimated |
| `order` | indexes | `[]` | Index in the `SELECT` of each column shown, from left to right; empty: the order of the `SELECT` |
| `sort` | `{ column, direction }` or `null` | `null` | Sort of the rows, `direction` `asc` or `desc` |
| `filter` | `{ text, column }` | `{ "text": "", "column": null }` | User filter; `column` `null`: all the columns |
| `filter_open` | boolean | `false` | The form of the filter is open |
| `scroll_top`, `scroll_left` | numbers | `0` | Scroll of the grid, in CSS pixels; given back once the rows that reach it are there |

The widths, the order, the sort and the scroll apply only to a result with the same `columns`; the filter applies to any result, on all the columns if they changed. A new run gives each new tab the display of the tab it replaces, with the configuration of the Pivoteur (`carry_over`, see "Pivoteur"). The configuration of the Pivoteur, the widths of its sections (`fields_px`, `zones_px`) and of its table are saved in `result_tabs.pivot` (see "Pivoteur"), the preferences in `users` (`GET` / `PUT /api/settings`).

**Reset.** The button **Réinitialiser l’affichage** of the activity bar (Ctrl-K then 0) brings the display of its editor back to the defaults (`editorDisplays.reset`): the panels, the navigator (the source of the editor open, at the top, the comments hidden), the layout of the grid of each result tab (its filter kept) and the widths of the sections of their Pivoteur. The position in the SQL text, the result tab shown, the configuration of the Pivoteur, the documents of the user and of the other editors stay. The objects of the display are reset in place, so that the components that hold them follow.

### Icons and actions

The icons come from Lucide (`@lucide/vue`). An action keeps the same icon wherever it appears, and an icon keeps the same meaning: before adding a button, look for its action below, and add any new icon to these tables in the same change.

Rules:

- **Size**: one size, `size-5`, small buttons included: an icon keeps the same size wherever it appears, and icons side by side have the same size. Only the marks that go with a text keep their own size: `size-4` for the chevrons of the tree and the marks of the grid (type of a column, link). The icons of the theme switch (`UiChoiceSwitch`) take `size-4` as well, so that its round thumb (`size-8`, as high as the track) shows around them; both are multiples of 4 steps, so that the circle falls on whole screen pixels at 125% and 150% (see "Lines").
- **Icon-only button**: `UiButton` with `variant="ghost"` and `small` in a bar, an `aria-label` and a `v-tooltip`. Its tooltip follows the rule below.
- **Tooltip**: `v-tooltip="{ title, description, shortcut }"` (`ui/tooltip.ts`), each part in its own element and style of the bubble (`UiTooltip.vue`). The title of an action starts with a verb in the infinitive and says what it does ("Arrêter la requête"); that of a state or a setting says what it is ("Fichier partiel", "Sans effet en lecture seule"); the description, on the next line, subtle, adds only what the title needs ("Les lignes reçues restent"): a consequence, a condition, the gesture ("Glisser ; double clic : largeur par défaut"). The keyboard shortcut goes in `shortcut`, after the title, never in the text ("Ctrl-Entrée", "Maj-Entrée", keys joined by a hyphen). Neither part ends with a period, except a description of several sentences. A disabled element says why in its description, under the same title. A tooltip that shows a value in full (a cell, a query, a type) is a string, its title alone. An element whose label or icon already says it all gets no tooltip.
- **Toggle button**: `aria-pressed`. The primary color (`tone="primary"`) means the state is in effect: a filter keeps only some elements, a tab is pinned. The raised background (`bg-surface-raised`) means the button shows its panel or form (the console's filters, the grid's filter).
- **Place**: the actions of a bar stand at its right end, side by side.
- **Open and closed panels**: every panel of an editor's tab (object navigator, editor, results, Pivoteur, data explorer, console) opens and closes from the activity bar of the tab (`PanelActivityBar`), on its left edge, under the editors' tabs: one button per panel, lit and marked in the primary color on the bar's edge while the panel is open (`aria-pressed`), its tooltip, on its right, naming the panel, then its shortcut, smaller ("Navigateur d’objets Ctrl-K puis N", `v-tooltip:right="{ title, shortcut }"`): the state of the button says what the click does. The shortcuts are chords of two keys, as in VS Code (`panelChord.ts`): Ctrl-K (Cmd-K), then a key without modifier, within two seconds (O and S, outside the panels, open the library of the editors and save the active editor in it; W closes the active editor, as the cross of its tab, through `App.vue`, which confirms first while a transaction is open); the bar of the active editor alone follows them, on the window in the capture phase, so that the second key reaches neither CodeMirror nor the browser. Ctrl with a digit (tabs of the browser) and Ctrl+Alt (AltGr of a French keyboard) are left alone; CodeMirror binds Ctrl-Shift-K, not Ctrl-K. A closed panel takes no room (folded size `0px`), nor does its line; its content stays mounted, out of reach (`inert`). The bar is near black in both modes (roles `activity`, `activity-line`, `on-activity`, `on-activity-strong`).
- **Running action**: the button that starts a long action turns into its stop button while it runs, with the stop icon and the error color for queries.
- **Badge**: a pill that tells a state or a kind beside a text (flavor, protocol, state of an export, open transaction, "à venir") is a `UiBadge`, its colors by `tone`. Its text is trimmed to its x-height, and the text beside it carries `text-trim`: the pill then stands centered on the capitals of its neighbour, at any font size of either.
- **Tabs**: the editor, result and console tabs share one look, the utility `tab-pill` of `main.css`: pills of a button's height, medium regular text, the active one on the raised background, a line between two inactive tabs (as in VS Code), their bar spacing them by `gap-2`. A tab that follows a work (query, last run of an editor) shows its dot and its progress bar (`progress`, `fraction`); the console's tabs have neither, nor cross, renaming or dragging.

#### Panels and folding

| Icon | Action | Where |
|---|---|---|
| `ListTree` | Open / close the object navigator | activity bar (`PanelActivityBar`) |
| `Code` | Open / close the editor | activity bar |
| `Table` | Open / close the results | activity bar |
| `TableProperties` | Open / close the Pivoteur | activity bar |
| `Braces` | Open / close the data explorer | activity bar |
| `SquareTerminal` | Open / close the console | activity bar |
| `LayoutDashboard` | Share the room again: equal heights for the open panels of the view, default sizes for the side panels and the console | activity bar, at its bottom |
| `ChevronRight` / `ChevronDown` | Open / close a node of the tree | object navigator (`NavigatorLine`) |
| `ChevronsDownUp` / `ChevronsUpDown` | Fold / unfold the whole document | data explorer |
| `FoldVertical` / `UnfoldVertical` | Fold / unfold the cursor's level | data explorer |

#### Queries and results

| Icon | Action | Where |
|---|---|---|
| `Play` | Run the query under the cursor ("Exécuter") | editor's buttons |
| `ScanText` | Run the selected text only ("Exécuter précisément") | editor's buttons |
| `FastForward` | Run all the queries ("Exécuter tout") | editor's buttons |
| `Square` | Stop the running queries (the run button, while they run); stop the query of a result tab | editor's buttons; result tab, while its query can be stopped (`ResultTab`) |
| `WandSparkles` | Rewrite as "beautiful SQL" ("Enjoliver") | editor's buttons |
| `RefreshCw` / `RefreshCwOff` | Run the result's query again / stop that refresh | bar of the result tabs (`ResultTabActions`) |
| `Funnel` | Show / hide the filter of a list; in the data explorer, keep only the search results | bar of the result tabs (`ResultTabActions`), console's header, data explorer's search |
| `Search` | Mark of a search or filter field; open the search | result's filter field (`ResultFilter`); data explorer; filter of the connections manager |
| `ChevronUp` / `ChevronDown` | Previous / next search result | data explorer |
| `Pin` | Pin / unpin a result tab | result tab (`ResultTab`) |
| `Copy` | Copy the document shown | data explorer |
| `TextWrap` | Wrap the long lines | data explorer |
| `ExternalLink` | Open a web address of a cell in a new tab | grid's cells |
| `MessageCircleOff` | Clear the list of the console's tab | console's header |

#### Editors and tabs

| Icon | Action | Where |
|---|---|---|
| `Plus` | New editor; add a connection; attach a database to a connection or a session | top bar, first of its right group, filled in the primary color (`TopBar`); connections manager (`ConnectionManagerList`, `ConnectionFormFiles`); source's menu ("Attacher une base…") |
| `ChevronDown` | Menu of what "Nouveau" creates | top bar, joined to "Nouveau" (`UiSplitButton`) |
| `Code`, `Server` | Create an editor, a connection | menu of "Nouveau" |
| `Save` | Save the active editor in the library (Ctrl-K then S) | editors' bar |
| `Library` | Open the library of the editors (Ctrl-K then O); its view "Tous les éditeurs" | account menu of the top bar (`TopBar`); library's tree (`LibraryTree`) |
| `FilePen` | Drafts of the library | library's tree |
| `FileCode` | An editor of the library | library's list (`LibraryList`) |
| `FolderPlus` | Create a folder in the folder shown | library's window (`LibraryDialog`) |
| `Folder` / `FolderOpen` | A folder of the library / the one shown | library's tree and list |
| `Pencil` / `Trash2` | Rename / delete (when empty) the folder shown | library's path bar |
| `X` | Close a tab, a dialog or a message; empty a field | tabs (`DocumentTab`), `UiDialog`, `UiMessage`, result's filter field (`ResultFilter`) |

#### Object navigator

| Icon | Meaning or action | Where |
|---|---|---|
| `Server` | Root of the data sources | tree |
| `Cable` | A data source (connection) | tree |
| `Database` | A database | tree; also the empty state of an editor (`App.vue`) |
| `Layers2` | A schema of a catalog (DuckDB), the catalog being a database | tree |
| `Notebook` | Root of the notebooks | tree |
| `NotebookPen` | Create a notebook (not available yet) | notebooks' menu |
| `Folder` / `FolderOpen` | A closed / open folder (tables, views...) | tree |
| `Table` | A table | tree |
| `Eye` | A view | tree |
| `Rows3` | Show the content of a table or a view (`SELECT`) | line's button |
| `ScrollText` | A procedure | tree |
| `SquareFunction` | A function | tree |
| `CalendarClock` | An event | tree |
| `ArrowUp01` | A sequence (DuckDB) | tree |
| `Parentheses` | A macro (DuckDB) | tree |
| `Table2` | A table macro (DuckDB) | tree |
| `Blocks` | A type of the user (DuckDB) | tree |
| `Columns3` | A column outside any key | tree |
| `ListOrdered` | An index | tree |
| `Link` | A foreign key; column of a foreign key, in place of `Columns3` | tree |
| `Zap` | A trigger | tree |
| `KeyRound` | Column of the primary key, in place of `Columns3` (and of `Link` if it is part of a foreign key too) | tree |
| `DatabaseZap` | Use this database (`USE`) | line's button |
| `PlugZap` | Test a connection | source's menu; connections manager |
| `Unplug` | Close the session ("Déconnecter") | line's button; source's menu |
| `PencilRuler` | Write the operations on an index | line's button |
| `Pencil` | Edit a connection, in the connections manager | source's menu |
| `RefreshCw` | Reload the catalog of a connection, of all of them | source's menu; sources' menu |
| `Trash2` | Delete a connection; remove a database attached to a connection | source's menu; database's menu ("Retirer de la connexion…"); connections manager (`ConnectionFormFiles`, `ConnectionCheckFiles`) |
| `Unlink` | Detach a database for the session ("Détacher pour la session") | database's menu |
| `Save` | Copy a database in memory into a file ("Enregistrer dans un fichier…") | database's menu |
| `HardDriveDownload` | Import a remote database into a local file ("Importer dans un fichier…", "Importer…") | database's menu, form of a connection |
| `EllipsisVertical` | Menu of a line | line's button |

#### Connections manager

| Icon | Meaning or action | Where |
|---|---|---|
| `CopyPlus` | Duplicate a connection: a new one with its settings | card of the connection |
| `ChevronDown` / `ChevronRight` | Unfold / fold a family of sources | list |
| `Check` | Step of a creation passed | steps of a creation (`ConnectionManagerSteps`) |
| `ArrowLeft` / `ArrowRight` | Previous / next step of a creation, the arrow after the label of the next one | footer of the creation |
| `Server`, `ChartNoAxesColumn`, `HardDrive`, `FileSpreadsheet`, `Sheet`, `Braces`, `Layers` | Kinds of sources: database server, ClickHouse, database file (SQLite, DuckDB), CSV, Excel, JSON, Parquet | list, card, choice of the kind (`sourceTypes.ts`) |

#### Types of the grid's columns (`typeIcons.ts`)

| Mark | Type family or content |
|---|---|
| `123` (text) | integer |
| `.00` (text) | decimal |
| `Hash` | float |
| `CaseSensitive` | text |
| `Binary` | binary |
| `Calendar` / `Clock` / `CalendarClock` / `CalendarDays` | date / time / date and time / year |
| `Braces` | JSON, as a type or as the content of a text column |
| `CodeXml` | XML content of a text column |
| `Link` | web addresses in a text column |
| `ToggleRight` | bit |
| `List` / `ListChecks` | enum / set |
| `Shapes` | geometry |
| `SquareCheck` | boolean |
| `Fingerprint` | UUID |
| `Timer` | interval |
| `Brackets` / `Package` / `BookKey` | list / structure / map (DuckDB) |
| `Split` / `Variable` | union / variant (DuckDB) |
| `CircleDashed` | other types |

#### States and messages

| Icon | Meaning | Where |
|---|---|---|
| `LoaderCircle` (spinning) | Loading, action in progress | `UiButton` (`loading`), results, tree |
| `Database`, `DatabaseArrowDown`, `DatabaseBackup`, `DatabaseArrowUp`, `DatabaseCheck`, `DatabaseX` | Exchanges with the internal database: none, reading, changes waiting, writing, synced, failed | top bar (`SyncStatus`) |
| `Info`, `CircleCheckBig`, `CircleAlert`, `CircleX` | Message: information, success, warning, error | `tones.ts`, for `UiMessage`, `UiToaster` and the "Vérification" step |
| `Eye` / `EyeOff` | Show / hide the password | connections manager (`ConnectionFormServer`) |
| `Undo2` | Restore a database removed from a saved connection, until saving | connections manager (`ConnectionFormFiles`) |
| `FileCheck`, `FilePlus`, `MemoryStick` | Origin of a database held in files: existing file, new file, memory; fixes "L’ouvrir tel quel" and "Le créer" of the "Vérification" step | connections manager (`ConnectionFormFiles`, `ConnectionCheckFiles`) |
| `ChevronDown`, `Check` | Open a list; chosen item | `UiSelect` |
| `Sun`, `Monitor`, `Moon` | Color mode: light, system, dark | top bar (`UiChoiceSwitch`) |
| `User`, `Server`, `Settings` | Profile, connections, preferences | account menu |
| `Languages`, `Database`, `Code`, `Grid2x2`, `SquareTerminal` | Sections of the preferences: language, queries, SQL editor, Pivoteur, console | preferences window |

### Logos of the engines

`web/src/assets/engines/` holds the logos of the database engines and services, to illustrate the connectors, in two folders. `docs/IDEAS-ICONS.md` describes them and gathers the ideas for their use; `docs/IDEAS-ICONS.png` shows them all, engine by engine, on a light and a dark ground.

- `mini/`: one small icon per engine or service, named after it (`postgresql.svg`, `sql-server.svg`...).
- `press/<engine>/`: the official files of the engines Prisme serves or plans (MySQL, MariaDB, PostgreSQL, SQLite, DuckDB, ClickHouse), as their vendors publish them (2026-12-05), under their original names: SVG, PNG and the other formats offered (EPS, AI, ICO...), the archives unpacked. MySQL offers no SVG; MariaDB only logos with its name.

The icons of `mini/` were cleaned without any change to their drawing: identical rendering, pixel for pixel, at 16 and 512 px. The cleaning renames the ids of the Figma export after the logo (`postgresql-clip`, `sql-server-gradient-1`), so that two logos inlined in one page never share an id; it puts the definitions first, writes the colors in lowercase hexadecimal, drops the paint of the clipping shapes, writes the paths with their shortest separators, and indents by two spaces. Each logo is drawn on a 16 × 16 grid (`viewBox="0 0 16 16"`) in its own colors.

### Lengths in pixels

The interface is built in lengths relative to the root, `:root` being fixed: steps of Tailwind's `--spacing`, in `rem`, and `ch` or `em` of a font (rule 10 of [CLAUDE.md](../CLAUDE.md)). Only the strokes of `:root` stay in pixels. A few APIs of dependencies accept nothing but a number of pixels, though. They receive a theme variable converted by `cssPixels` (`web/src/utils/cssLength.ts`): the theme stays the only source of the length, read once, on loading. As `:root` is fixed, and the zoom of the browser does not change the ratio of a `rem` to a CSS pixel, the value stays exact for the whole session; only a change of the browser's default font size, with the page open, needs a reload.

| Dependency | API in pixels | Variables | Where |
|---|---|---|---|
| `reka-ui` 2.12.0 | `side-offset` of the menus and lists (a number, passed to Floating UI). | `--popup-offset` | `UiSelect.vue`, `UiDropdownMenu.vue`, `PivotLayoutPopover.vue` |
| `reka-ui` 2.12.0 | `estimate-size` of `TreeVirtualizer` (built on `@tanstack/vue-virtual`): height of a line of the tree, to turn the scroll position (in pixels) into the lines to draw. | `--row-height` | `NavigatorPanel.vue` |
| `reka-ui` 2.12.0 | `estimate-size` of `ListboxVirtualizer`, on the same library: height of a value of a list. | `--row-height` | `PivotFilterValues.vue` |

The pointer and the scroll position also give pixels. A column of the grid resized with the mouse converts its width into `rem` once, at the time of the drag (`resizedWidth` in `resultGrid.ts`). The result grid turns its scroll position into the rows to draw with the height of a row, read once (`--grid-row-height`, `drawnRange` in `resultGrid.ts`), and places these rows itself in CSS (`calc(var(--grid-row-height) * n)`). The pivot table of the Pivoteur does the same on both axes, with the height of a row of the grid and the widths of its columns of labels (`--grid-row-height`, `--pivot-label-width`, `--pivot-level-width`, in `PivotGrid.vue`). The default width of each of its columns of values is a number of steps of `--spacing`, computed from the lengths of its texts with the width of a character, the room beside the text and the bounds of the estimate of the result grid (`--grid-char-width`, an `em` of the font of the table, which is that of the root, `--grid-cell-room`, `--grid-column-min-width`, `--grid-estimated-max-width`; `defaultSteps` in `pivotWidths.ts`). A width given to one of its columns is a number of steps of `--spacing`: a drag or a fit converts the pixels into steps with the length of a step and the bounds of the grid, read once (`--spacing`, `--grid-column-min-width`, `--grid-fitted-max-width`), and the table draws them in CSS (`calc(var(--spacing) * n)`).

In the code, each of these places carries a comment that starts with "Fixed size" and refers to this section.

These are workarounds too (see "Workarounds"). Before each release, after the update of the dependencies, each API is checked again (process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"): once one accepts a CSS length or a relative unit, the theme variable goes to it directly, and its `cssPixels` goes away, with its row here.

### Splitters

The panels of the layout (object navigator, editors, console, data explorer), of the view of an editor (editor, results, Pivoteur) and the sections of the Pivoteur (columns of the result, zones, table) stand in splitters of Prisme (`web/src/components/split/`): a group (`SplitGroup`) lays its panels (`SplitPanel`) out as a flexbox, with lines between them (`SplitHandle`). A panel takes its default size, a theme length given as it is (`var(--side-panel-width)`), or the size the user gave it, in CSS pixels. The browser shares the room alone, without any smallest size (`min-inline-size` and `min-block-size` at `0`), so that the panels always fit in the window: a window too small shrinks the panel that fills first (the editors), then the others; nothing is clipped, and the page never scrolls. A content that does not fit in its panel scrolls in it (`overflow: auto`). The smallest size of a panel (`minSize`) is a threshold of the drag, below; the editor, the results and the Pivoteur also hold it in the browser (`holdMinSize`, `--view-min-height`: the height that shows two rows of the result grid, 52 steps), so that a window too small makes the view of the editor scroll in its panel instead of crushing them, and that none of them shows under its smallest size. One panel of a group fills the room the others leave; a panel without a default size nor a size kept shares that room with it in equal parts, and keeps the size it shows once a line moves; a group without a panel that fills leaves the room free, to an element marked `data-split-room` (the view of an editor, whose three panels can all fold). In the view of an editor (`editorLayout.ts`), the highest open panel fills, so that the folded ones stay against it, and a line stands only between two open panels, where it resizes the panel under it; a folded panel has no line, and opens from the activity bar. The strategy of a group (`strategy` of `SplitGroup`, `SplitStrategy`) says where the room a line gives or takes goes: to the panel that fills alone (`fill`, by default: the side panels, the console, the sections of the Pivoteur), or to all the open panels beyond the line, in proportion to their sizes at the start of the drag (`proportional`, `shareSizes`: the view of an editor, where raising the Pivoteur shrinks the editor and the results together); each of them stops at its smallest size, the others taking the rest, and the panels that do not fill keep the size they show at the release. The code computes only during a drag or a key on a line (`dragSizes` in `splitLayout.ts`, tested by Vitest), from the lengths it measures then; the browser lays the group out the rest of the time, shown or hidden alike.

- **Drag**: the line follows the pointer (pointer events captured by the handle), and its position is kept as it is at the release, in CSS pixels, without rounding. Below its smallest size, a panel folds past half the way to its folded size (a panel of the layout then closes, its folded size being `0px`); it takes its room from the panel that fills, down to that one's smallest size. A panel that fills and folds (the editor, above the results or the Pivoteur) folds the same way, past half the way below its smallest size; the panel of the line keeps then the size it had. Home and End stop at the smallest and largest sizes, without folding either panel. A panel open under its smallest size (shrunk by the window) never jumps to it as the line starts moving: the size it shows stands for its smallest size during the drag.
- **Keyboard** (pattern "window splitter" of WAI-ARIA, role `separator` with its `aria-value*` in pixels): the arrows move the line by four steps of `--spacing`, Home and End to the smallest and largest size, Enter does what a double click does (give back the default width of a section of the Pivoteur; the lines of the panels have no action of their own).
- **Animation**: a panel that folds or unfolds, and those that take or give its room, change size in a transition of the three parts of `flex`, with Tailwind's default duration and curve (`--default-transition-duration`, `--default-transition-timing-function`); the room marked `data-split-room` follows it, always mounted, its growth going from 0 to 1 while the last panel's goes from 1 to 0. The content shows or hides at once. During the drag of a line, the group is marked `data-resizing` and nothing animates, so that the line stays under the pointer, except while a panel folds or unfolds (`data-folding` on the panel and on the group, from the change to the end of its transition): all the panels of the group then animate, their held smallest size included, and the line glides to its place; with reduced motion asked (`prefers-reduced-motion`), nothing animates either.
- **Box of the zone grabbed while a panel folds or unfolds** (ticket 56): each line holds a transparent box, `.split-hit`, that widens the zone the pointer grabs to `--split-hit-margin` on each side of the line (2 steps, `--split-hit-margin-coarse`, 5 steps, for a coarse pointer); absolute, above the panels beside, it overflows the line on both sides and adds to the scrollable overflow of the panel around the group. A panel that opens starts at `0px`: for the first frame, its line stands against the edge of the group, and half of the box comes out of it. On the right of the data explorer, the panel that holds the columns of the layout (`overflow: auto`) then showed a horizontal scrollbar as wide as the window for a frame, which took 5 px from the height of the navigator, the editors and the explorer and gave them back: a jolt at each opening. Under the console, the page showed a vertical scrollbar for two frames. On the left of the object navigator, the box goes into negative coordinates, which make no scrollbar: no jolt there. Measured on 2026-12-05 in Chrome, frame by frame (`requestAnimationFrame`, the window in front: a hidden window draws no frame, and the transition does not run). Solution, in CSS only (`SplitHandle.vue`, end of its style): `[data-folding] > .split-handle .split-hit { display: none }`. The box leaves while a panel of its group folds or unfolds, `data-folding` being set on the group before the first frame; the line cannot be grabbed for that time, and a drag under way goes on, its pointer captured. Only the lines of the group that animates: they are children of the group's element (tested in `SplitPanel.spec.ts`). Clipping the group (`overflow: clip`) would also hold the box in, but would cut it at every edge, always.
- **Saved**: the sizes and folds of the layout in the display of the editor (`panels`, see "Saved display"), the widths of the sections in the configuration of the Pivoteur of the tab (`fields_px`, `zones_px`; a width saved in steps before, `fields_width`, `zones_width`, is read in pixels and replaced by the next one set).

Measured on 2026-11-11 in Chrome 156 started with `--force-device-scale-factor` at 1, 1.25 and 1.5 (method at the end of "Lines"), on the lines of the navigator, the console and the explorer: each line one pixel of a single color at rest, after each of 40 steps of a drag by one device pixel, after the release (no jump) and after 12 resizes of the window; the band of the hover and the grip symmetric on the line (3 + 1 + 3 pixels and 2 + 3 + 2 at 1.25, 4 + 1 + 4 and 2 + 5 + 2 at 1.5).

The splitter of Reka UI held the layout from 2026-10-25 to 2026-11-11. Its model (sizes in percent of a group always full) cost six workarounds and four tickets drafted, which left with it (`docs/QUESTIONS.md`, question 34).

### Translation of the interface

The texts of the interface are in `src/locales/<language>/<area>.yaml` (`docs/ROADMAP-I18N.md`): one folder a language (`fr`, `en`, `es`, `de`, `it`), one file an area, named after the folders of `components/`; the name of the file is the first part of the keys it holds. `meta.json` of the folder gives the code, the name of the language in itself, its direction and its `status`; `flag.svg`, a circle in a square viewBox, is the flag of its main country, shown beside its name in the language selector of the preferences. A folder registers its language by existing: nothing in the code names it. The language shown is the `language` setting of the user (the `language` column of `users`, empty for the language of the browser), applied by the settings store when the settings are read and saved.

```yaml
# src/locales/en/console.yaml, read as the keys console.run.label and console.rows
run:
  label: "Run"
rows: "no rows | {count} row | {count} rows"
```

- **In the code**: `t('console.run.label')` in a script, `$t('console.run.label')` in a template, `<i18n-t keypath="…">` for a text with a component inside. The key is always a literal text, never built: a search for it finds where the message is used.
- **Parameters** are named, `{count}`, and the same in every language. A plural lists its forms after `|` and takes the number with the call: `t('console.rows', { count: 2 }, 2)`. In a message, `@`, `|`, `{`, `}` and `# Prisme: developer guide

[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Frust-toolchain.toml&query=%24.toolchain.channel&label=rust)](../rust-toolchain.toml)
[![vue](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/vue?filename=web%2Fpackage.json&label=vue)](../web/package.json)
[![typescript](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/dev/typescript?filename=web%2Fpackage.json&label=typescript)](../web/package.json)
[![axum](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.axum.version&label=axum)](../crates/server/Cargo.toml)
[![tokio](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.tokio.version&label=tokio)](../crates/server/Cargo.toml)
[![sqlparser](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fdialects%2FCargo.toml&query=%24.dependencies.sqlparser.version&label=sqlparser)](../crates/dialects/Cargo.toml)
[![mysql_async](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fconnectors%2FCargo.toml&query=%24.dependencies.mysql_async&label=mysql_async)](../crates/connectors/Cargo.toml)
[![rusqlite](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fsfaut%2Fprisme%2Fmaster%2Fcrates%2Fserver%2FCargo.toml&query=%24.dependencies.rusqlite.version&label=rusqlite)](../crates/server/Cargo.toml)
[![vite](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/dev/vite?filename=web%2Fpackage.json&label=vite)](../web/package.json)
[![tailwindcss](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/tailwindcss?filename=web%2Fpackage.json&label=tailwindcss)](../web/package.json)
[![reka-ui](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/reka-ui?filename=web%2Fpackage.json&label=reka-ui)](../web/package.json)
[![codemirror](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/codemirror?filename=web%2Fpackage.json&label=codemirror)](../web/package.json)
[![pinia](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/pinia?filename=web%2Fpackage.json&label=pinia)](../web/package.json)
[![lucide](https://img.shields.io/github/package-json/dependency-version/sfaut/prisme/@lucide/vue?filename=web%2Fpackage.json&label=lucide)](../web/package.json)

How to build Prisme from source, run it in development, test it, and how it is delivered. For using Prisme, see the [README](../README.md).

The backend is written in Rust (`tokio`, `axum`), the interface in Vue 3 and TypeScript (Vite). Both are delivered as a single executable that embeds the compiled interface. Design decisions are in the [other documents](#design-documents) of this folder.

## Prerequisites

| Tool | Role | Windows installation |
|---|---|---|
| Rust (through `rustup`) | Backend build, and the engine of the Pivoteur compiled to WebAssembly for the interface. The exact version and the `wasm32-unknown-unknown` target are pinned by `rust-toolchain.toml` and installed on the first `cargo` command. | `winget install Rustlang.Rustup` |
| Visual Studio Build Tools (C++) | MSVC linker, and build of the embedded SQLite. | `winget install Microsoft.VisualStudio.2022.BuildTools`, with the "Desktop development with C++" workload |
| Node.js and npm | Vue interface. | `winget install OpenJS.NodeJS` |
| Docker Desktop | The MySQL and MariaDB development servers (see "Development servers"). The engine must be running. | `winget install Docker.DockerDesktop` |
| sccache (recommended) | Compiler cache: the C++ of DuckDB compiled once for every target folder and profile (see "Build times"). | `winget install Mozilla.sccache`, or the executable of its [releases](https://github.com/mozilla/sccache/releases) in `~/.cargo/bin` |

## Running from source

From the repository root:

```
cargo run
```

Prisme then serves the API and the compiled interface on <http://prisme.localhost:10000> (or the port chosen on first launch, see the [README](../README.md#first-launch)). If the interface has never been compiled, the home page explains how to compile it.

- Options go after `--`, for example `cargo run -- --data-dir ./tmp` for a throwaway data folder (ignored by Git). `cargo run -- --help` lists them.
- Use of the API: `cargo run -- --verbose` writes each request (method, path, status, duration) and each message of the query sessions, without their content (`crates/server/src/api_log.rs`).
- More detailed logs: set `RUST_LOG` first, `$env:RUST_LOG="debug"` in PowerShell.
- `./rebuild.ps1` stops the running Prisme, compiles the interface (`npm run build`) and the backend (`cargo build`), then starts Prisme again in the terminal. `-Release` uses the release build, `-Force` also stops the other Prisme executables (a downloaded release, `prisme-v0.3.0-windows-x86_64.exe`), `-Verbose` starts Prisme with `--verbose`; Prisme's other options go after `--` (`./rebuild.ps1 -- --data-dir ./tmp`).

## Working on the interface

There are two ways to see the interface, at two different addresses:

| Address | Serves | Updated |
|---|---|---|
| <http://prisme.localhost:5173> (`npm run dev`) | the sources, live, through Vite, which forwards the API to Prisme | on every save, without reloading |
| <http://prisme.localhost:10000> (`cargo run`) | the compiled interface, `web/dist` | only after `npm run build`, then a page reload |

For interface work, use Vite, with two terminals at the repository root:

```
cargo run
```

```
cd web
npm install          # the first time, or after a dependency change
npm run dev
```

Then open <http://prisme.localhost:5173>. Vite announces `localhost:5173`, which serves the same page, but under the origin shared by every tool served on `localhost`: under `prisme.localhost`, the local storage of Prisme stays its own. The page on port 10000 keeps showing the last `npm run build` until the next one.

`npm run dev`, `npm run build` and the Vitest tests first build the engine of the Pivoteur (`crates/web-engine`) with Cargo, for `wasm32-unknown-unknown` (`pivotEngine` in `web/vite.config.ts`): the page imports the module as `@pivot-engine?url`, which the development server serves from Cargo's target folder and the build copies into `web/dist`. After a change of `crates/store`, `crates/pivot` or `crates/web-engine`, restart `npm run dev`.

### Components

A component is named after its area of the interface, as the README calls it, then after its role: `NavigatorPanel`, `EditorView`, `ResultGrid`, `PivotLayoutPopover`, `ConsoleHistoryTable`. One suffix per role: `Panel` for a panel of the screen (header, activity bar), `Popover` for settings floating beside an element, `Submenu` for the fields of a setting in a submenu of a menu, `Dialog` for a modal window, `Bar` for a bar, `Tab` for a tab and `View` for its content, `Grid` for a grid of data, `Table` for a list of the console. A component made for one parent starts with its name (`PivotFilterValues` in `PivotFilterListSubmenu`); the base components start with `Ui`, the splitters with `Split`.

Each area has its folder in `web/src/components/` (see "Repository layout"), with its components, the modules that carry its notions (`pivot/pivotConfig.ts`, `result/csv.ts`) and its tests (`__tests__/`); another area imports them from there (`@/components/result/typeIcons`). Inside a folder, imports are relative. A module of no area goes to `web/src/utils/`.

### Messages

The interface writes the messages of the errors (`web/src/api/messages.ts`): a sentence of Prisme, then, when another program explains the failure (a server, an engine, a driver, the system, the SQL parser), the sentence that names it ("DuckDB a répondu (Catalog Error)", "Le serveur MySQL a répondu (erreur 1146, SQLSTATE 42S02)") and its answer as it was written (`quoted`). A message is a structure, `Message`: the text of Prisme, and the answer of the other program apart (`answer`, its author and its text), never mixed into the text; `flatText` writes both in one string for what takes text only (logs, tooltips, the diagnostics of the editor). Every place that shows a message goes through `UiMessage` (`components/ui/`), the one component of the messages: alone in its container (toasts, the "Vérification" step), or in a banner when it has a tone (information, success, warning, error, `components/ui/tones.ts`, whose colors and icons the toasts share). It shows the text of Prisme, the author as a caption, then the answer preformatted, in monospace with its spaces and line breaks kept, behind a line of the color of the message; a line too long scrolls instead of wrapping, so that the carets of an engine (`^^^`) stay under the word they point at, the same way for every engine. A code of the engine that is a number (SQLite) follows its name; one that is a name (`DatabaseCatalog`, from the C interface of DuckDB) repeats it, and is left out.

### Saved display

Every setting and every adjustment of the user is saved on the server side, in the internal database, and comes back after a page reload, on another browser, and when a closed editor is reopened. A new setting or adjustment joins one of the documents below, and its row in the tables of this section, in the same change. The browser's local storage keeps one key only, `prisme.app.colorMode`: a copy of the theme (`system`, `light` or `dark`), read before the settings so that the first paint has the right theme, then rewritten with the value of the database and kept in sync with it (`web/src/utils/colorMode.ts`). The keys `prisme.*` that held settings before are removed as the interface starts, without migration.

Common rules:

- One JSON document per owner: the user (`users.display`, plus the column `users.theme`), the editor (`editors.display`), the result tab (`result_tabs.grid`). The types are defined in Rust (`user_display.rs`, `editor_display.rs`, `grid_display.rs`) and generated for TypeScript by `ts-rs`; keys in `snake_case`.
- A field added later takes `#[serde(default)]`: an older or partial document is still read, its missing fields at their default. In the database, an empty string means nothing saved: the interface then starts from its defaults (`defaultUserDisplay`, `defaultEditorDisplay`, `startingLayout`).
- Each panel has the same shape: `{ open, size }`, `size` in CSS pixels, `null` for the default size of the theme or a share of the room.
- The page sends the whole document on each change, shortly after the last one (300 ms, `utils/deferredSave.ts`; the display of an editor waits as long as its text, `editor_save_ms`, as it holds the position of the cursor, which moves at every key typed); a save waiting for its delay goes out at once, with `keepalive`, when the page is hidden or closed, and before an editor closes.
- A change waiting for its save shows in the synchronisation state of the top bar (`api/sync.ts`) from the change to the end of its save: `markPending` at the change, `clearPending` once saved or dropped. The state is `pending` while the change waits for its delay, `writing` only while a request runs. Any save made later than the change itself (delay, grouping of changes) declares itself that way, so that "synchronised" only shows once everything is in the database; `deferredSave` does it for its documents, the editors store for the SQL texts.

**User** (`GET` / `PUT /api/display`, `userDisplay` store, read before the interface is mounted):

| Field | Type | Default | Role |
|---|---|---|---|
| `theme` | `system` / `light` / `dark` | `system` | Theme of the interface; column `users.theme`, with its `CHECK` |
| `active_editor` | id or `null` | `null` | Editor shown; `null`, or an editor no longer open: the first one |
| `console.tab` | `history` / `debug` | `history` | Tab of the console |
| `console.all_editors` | boolean | `false` | The lists show the elements of all the editors |
| `console.filters_open` | boolean | `false` | The buttons of the filters are shown |
| `console.history_filter.action` | strings | `[]` | Actions kept by the history; all of them when empty |
| `console.debug_filter.level`, `.source` | strings | `[]` | Levels and sources kept by the debug log; all of them when empty |
| `explorer.wrap` | boolean | `false` | The data explorers wrap long lines |

**Editor** (`editors.display`, `PUT /api/editors/{id}/display`, `editorDisplays` store, received with the editors):

| Field | Type | Default | Role |
|---|---|---|---|
| `panels.navigator` | panel | open | Object navigator; its size is a width |
| `panels.explorer` | panel | closed | Data explorer; its size is a width |
| `panels.editor` | panel | open | SQL editor; it fills the height the others leave, without a size of its own |
| `panels.results` | panel | closed | Results; its size is a height |
| `panels.pivot` | panel | closed | Pivoteur; its size is a height |
| `panels.console` | panel | closed | Console; its size is a height |
| `navigator.expanded` | keys | `[]` | Open nodes of the tree (`navigatorNodes.ts`) |
| `navigator.scroll_top` | number | `0` | Scroll of the tree, in CSS pixels |
| `navigator.tables_by_rows` | keys | `[]` | "Tables" folders sorted by row count; the others by name |
| `navigator.comments` | boolean | `false` | The comments of the objects are shown after their label and note (see "Comments of the objects") |
| `active_result` | id or `null` | `null` | Result tab shown; `null`, or a tab no longer there: the first one |
| `sql.anchor`, `sql.head` | numbers | `0` | Selection in the SQL text, in UTF-16 code units; `head` is the cursor |
| `sql.top` | number | `0` | Start of the first line shown at the top of the editor |
| `sql.folds` | `[from, to]` pairs | `[]` | Folded passages of the SQL text |

The positions in the SQL text are brought back within the text when it is shorter (`withinText`, `editorPosition.ts`).

**Result tab** (`result_tabs.grid`, `PUT /api/results/{id}/grid`, `gridDisplay.ts`, read with the tabs of the editor):

| Field | Type | Default | Role |
|---|---|---|---|
| `columns` | names | — | Columns of the result the display was made on, in the order of the `SELECT` |
| `widths` | lengths or `null` | `[]` | Width given to each column, by index in the `SELECT`, a CSS length relative to the root; `null`: estimated |
| `order` | indexes | `[]` | Index in the `SELECT` of each column shown, from left to right; empty: the order of the `SELECT` |
| `sort` | `{ column, direction }` or `null` | `null` | Sort of the rows, `direction` `asc` or `desc` |
| `filter` | `{ text, column }` | `{ "text": "", "column": null }` | User filter; `column` `null`: all the columns |
| `filter_open` | boolean | `false` | The form of the filter is open |
| `scroll_top`, `scroll_left` | numbers | `0` | Scroll of the grid, in CSS pixels; given back once the rows that reach it are there |

The widths, the order, the sort and the scroll apply only to a result with the same `columns`; the filter applies to any result, on all the columns if they changed. A new run gives each new tab the display of the tab it replaces, with the configuration of the Pivoteur (`carry_over`, see "Pivoteur"). The configuration of the Pivoteur, the widths of its sections (`fields_px`, `zones_px`) and of its table are saved in `result_tabs.pivot` (see "Pivoteur"), the preferences in `users` (`GET` / `PUT /api/settings`).

**Reset.** The button **Réinitialiser l’affichage** of the activity bar (Ctrl-K then 0) brings the display of its editor back to the defaults (`editorDisplays.reset`): the panels, the navigator (the source of the editor open, at the top, the comments hidden), the layout of the grid of each result tab (its filter kept) and the widths of the sections of their Pivoteur. The position in the SQL text, the result tab shown, the configuration of the Pivoteur, the documents of the user and of the other editors stay. The objects of the display are reset in place, so that the components that hold them follow.

### Icons and actions

The icons come from Lucide (`@lucide/vue`). An action keeps the same icon wherever it appears, and an icon keeps the same meaning: before adding a button, look for its action below, and add any new icon to these tables in the same change.

Rules:

- **Size**: one size, `size-5`, small buttons included: an icon keeps the same size wherever it appears, and icons side by side have the same size. Only the marks that go with a text keep their own size: `size-4` for the chevrons of the tree and the marks of the grid (type of a column, link). The icons of the theme switch (`UiChoiceSwitch`) take `size-4` as well, so that its round thumb (`size-8`, as high as the track) shows around them; both are multiples of 4 steps, so that the circle falls on whole screen pixels at 125% and 150% (see "Lines").
- **Icon-only button**: `UiButton` with `variant="ghost"` and `small` in a bar, an `aria-label` and a `v-tooltip`. Its tooltip follows the rule below.
- **Tooltip**: `v-tooltip="{ title, description, shortcut }"` (`ui/tooltip.ts`), each part in its own element and style of the bubble (`UiTooltip.vue`). The title of an action starts with a verb in the infinitive and says what it does ("Arrêter la requête"); that of a state or a setting says what it is ("Fichier partiel", "Sans effet en lecture seule"); the description, on the next line, subtle, adds only what the title needs ("Les lignes reçues restent"): a consequence, a condition, the gesture ("Glisser ; double clic : largeur par défaut"). The keyboard shortcut goes in `shortcut`, after the title, never in the text ("Ctrl-Entrée", "Maj-Entrée", keys joined by a hyphen). Neither part ends with a period, except a description of several sentences. A disabled element says why in its description, under the same title. A tooltip that shows a value in full (a cell, a query, a type) is a string, its title alone. An element whose label or icon already says it all gets no tooltip.
- **Toggle button**: `aria-pressed`. The primary color (`tone="primary"`) means the state is in effect: a filter keeps only some elements, a tab is pinned. The raised background (`bg-surface-raised`) means the button shows its panel or form (the console's filters, the grid's filter).
- **Place**: the actions of a bar stand at its right end, side by side.
- **Open and closed panels**: every panel of an editor's tab (object navigator, editor, results, Pivoteur, data explorer, console) opens and closes from the activity bar of the tab (`PanelActivityBar`), on its left edge, under the editors' tabs: one button per panel, lit and marked in the primary color on the bar's edge while the panel is open (`aria-pressed`), its tooltip, on its right, naming the panel, then its shortcut, smaller ("Navigateur d’objets Ctrl-K puis N", `v-tooltip:right="{ title, shortcut }"`): the state of the button says what the click does. The shortcuts are chords of two keys, as in VS Code (`panelChord.ts`): Ctrl-K (Cmd-K), then a key without modifier, within two seconds (O and S, outside the panels, open the library of the editors and save the active editor in it; W closes the active editor, as the cross of its tab, through `App.vue`, which confirms first while a transaction is open); the bar of the active editor alone follows them, on the window in the capture phase, so that the second key reaches neither CodeMirror nor the browser. Ctrl with a digit (tabs of the browser) and Ctrl+Alt (AltGr of a French keyboard) are left alone; CodeMirror binds Ctrl-Shift-K, not Ctrl-K. A closed panel takes no room (folded size `0px`), nor does its line; its content stays mounted, out of reach (`inert`). The bar is near black in both modes (roles `activity`, `activity-line`, `on-activity`, `on-activity-strong`).
- **Running action**: the button that starts a long action turns into its stop button while it runs, with the stop icon and the error color for queries.
- **Badge**: a pill that tells a state or a kind beside a text (flavor, protocol, state of an export, open transaction, "à venir") is a `UiBadge`, its colors by `tone`. Its text is trimmed to its x-height, and the text beside it carries `text-trim`: the pill then stands centered on the capitals of its neighbour, at any font size of either.
- **Tabs**: the editor, result and console tabs share one look, the utility `tab-pill` of `main.css`: pills of a button's height, medium regular text, the active one on the raised background, a line between two inactive tabs (as in VS Code), their bar spacing them by `gap-2`. A tab that follows a work (query, last run of an editor) shows its dot and its progress bar (`progress`, `fraction`); the console's tabs have neither, nor cross, renaming or dragging.

#### Panels and folding

| Icon | Action | Where |
|---|---|---|
| `ListTree` | Open / close the object navigator | activity bar (`PanelActivityBar`) |
| `Code` | Open / close the editor | activity bar |
| `Table` | Open / close the results | activity bar |
| `TableProperties` | Open / close the Pivoteur | activity bar |
| `Braces` | Open / close the data explorer | activity bar |
| `SquareTerminal` | Open / close the console | activity bar |
| `LayoutDashboard` | Share the room again: equal heights for the open panels of the view, default sizes for the side panels and the console | activity bar, at its bottom |
| `ChevronRight` / `ChevronDown` | Open / close a node of the tree | object navigator (`NavigatorLine`) |
| `ChevronsDownUp` / `ChevronsUpDown` | Fold / unfold the whole document | data explorer |
| `FoldVertical` / `UnfoldVertical` | Fold / unfold the cursor's level | data explorer |

#### Queries and results

| Icon | Action | Where |
|---|---|---|
| `Play` | Run the query under the cursor ("Exécuter") | editor's buttons |
| `ScanText` | Run the selected text only ("Exécuter précisément") | editor's buttons |
| `FastForward` | Run all the queries ("Exécuter tout") | editor's buttons |
| `Square` | Stop the running queries (the run button, while they run); stop the query of a result tab | editor's buttons; result tab, while its query can be stopped (`ResultTab`) |
| `WandSparkles` | Rewrite as "beautiful SQL" ("Enjoliver") | editor's buttons |
| `RefreshCw` / `RefreshCwOff` | Run the result's query again / stop that refresh | bar of the result tabs (`ResultTabActions`) |
| `Funnel` | Show / hide the filter of a list; in the data explorer, keep only the search results | bar of the result tabs (`ResultTabActions`), console's header, data explorer's search |
| `Search` | Mark of a search or filter field; open the search | result's filter field (`ResultFilter`); data explorer; filter of the connections manager |
| `ChevronUp` / `ChevronDown` | Previous / next search result | data explorer |
| `Pin` | Pin / unpin a result tab | result tab (`ResultTab`) |
| `Copy` | Copy the document shown | data explorer |
| `TextWrap` | Wrap the long lines | data explorer |
| `ExternalLink` | Open a web address of a cell in a new tab | grid's cells |
| `MessageCircleOff` | Clear the list of the console's tab | console's header |

#### Editors and tabs

| Icon | Action | Where |
|---|---|---|
| `Plus` | New editor; add a connection; attach a database to a connection or a session | top bar, first of its right group, filled in the primary color (`TopBar`); connections manager (`ConnectionManagerList`, `ConnectionFormFiles`); source's menu ("Attacher une base…") |
| `ChevronDown` | Menu of what "Nouveau" creates | top bar, joined to "Nouveau" (`UiSplitButton`) |
| `Code`, `Server` | Create an editor, a connection | menu of "Nouveau" |
| `Save` | Save the active editor in the library (Ctrl-K then S) | editors' bar |
| `Library` | Open the library of the editors (Ctrl-K then O); its view "Tous les éditeurs" | account menu of the top bar (`TopBar`); library's tree (`LibraryTree`) |
| `FilePen` | Drafts of the library | library's tree |
| `FileCode` | An editor of the library | library's list (`LibraryList`) |
| `FolderPlus` | Create a folder in the folder shown | library's window (`LibraryDialog`) |
| `Folder` / `FolderOpen` | A folder of the library / the one shown | library's tree and list |
| `Pencil` / `Trash2` | Rename / delete (when empty) the folder shown | library's path bar |
| `X` | Close a tab, a dialog or a message; empty a field | tabs (`DocumentTab`), `UiDialog`, `UiMessage`, result's filter field (`ResultFilter`) |

#### Object navigator

| Icon | Meaning or action | Where |
|---|---|---|
| `Server` | Root of the data sources | tree |
| `Cable` | A data source (connection) | tree |
| `Database` | A database | tree; also the empty state of an editor (`App.vue`) |
| `Layers2` | A schema of a catalog (DuckDB), the catalog being a database | tree |
| `Notebook` | Root of the notebooks | tree |
| `NotebookPen` | Create a notebook (not available yet) | notebooks' menu |
| `Folder` / `FolderOpen` | A closed / open folder (tables, views...) | tree |
| `Table` | A table | tree |
| `Eye` | A view | tree |
| `Rows3` | Show the content of a table or a view (`SELECT`) | line's button |
| `ScrollText` | A procedure | tree |
| `SquareFunction` | A function | tree |
| `CalendarClock` | An event | tree |
| `ArrowUp01` | A sequence (DuckDB) | tree |
| `Parentheses` | A macro (DuckDB) | tree |
| `Table2` | A table macro (DuckDB) | tree |
| `Blocks` | A type of the user (DuckDB) | tree |
| `Columns3` | A column outside any key | tree |
| `ListOrdered` | An index | tree |
| `Link` | A foreign key; column of a foreign key, in place of `Columns3` | tree |
| `Zap` | A trigger | tree |
| `KeyRound` | Column of the primary key, in place of `Columns3` (and of `Link` if it is part of a foreign key too) | tree |
| `DatabaseZap` | Use this database (`USE`) | line's button |
| `PlugZap` | Test a connection | source's menu; connections manager |
| `Unplug` | Close the session ("Déconnecter") | line's button; source's menu |
| `PencilRuler` | Write the operations on an index | line's button |
| `Pencil` | Edit a connection, in the connections manager | source's menu |
| `RefreshCw` | Reload the catalog of a connection, of all of them | source's menu; sources' menu |
| `Trash2` | Delete a connection; remove a database attached to a connection | source's menu; database's menu ("Retirer de la connexion…"); connections manager (`ConnectionFormFiles`, `ConnectionCheckFiles`) |
| `Unlink` | Detach a database for the session ("Détacher pour la session") | database's menu |
| `Save` | Copy a database in memory into a file ("Enregistrer dans un fichier…") | database's menu |
| `HardDriveDownload` | Import a remote database into a local file ("Importer dans un fichier…", "Importer…") | database's menu, form of a connection |
| `EllipsisVertical` | Menu of a line | line's button |

#### Connections manager

| Icon | Meaning or action | Where |
|---|---|---|
| `CopyPlus` | Duplicate a connection: a new one with its settings | card of the connection |
| `ChevronDown` / `ChevronRight` | Unfold / fold a family of sources | list |
| `Check` | Step of a creation passed | steps of a creation (`ConnectionManagerSteps`) |
| `ArrowLeft` / `ArrowRight` | Previous / next step of a creation, the arrow after the label of the next one | footer of the creation |
| `Server`, `ChartNoAxesColumn`, `HardDrive`, `FileSpreadsheet`, `Sheet`, `Braces`, `Layers` | Kinds of sources: database server, ClickHouse, database file (SQLite, DuckDB), CSV, Excel, JSON, Parquet | list, card, choice of the kind (`sourceTypes.ts`) |

#### Types of the grid's columns (`typeIcons.ts`)

| Mark | Type family or content |
|---|---|
| `123` (text) | integer |
| `.00` (text) | decimal |
| `Hash` | float |
| `CaseSensitive` | text |
| `Binary` | binary |
| `Calendar` / `Clock` / `CalendarClock` / `CalendarDays` | date / time / date and time / year |
| `Braces` | JSON, as a type or as the content of a text column |
| `CodeXml` | XML content of a text column |
| `Link` | web addresses in a text column |
| `ToggleRight` | bit |
| `List` / `ListChecks` | enum / set |
| `Shapes` | geometry |
| `SquareCheck` | boolean |
| `Fingerprint` | UUID |
| `Timer` | interval |
| `Brackets` / `Package` / `BookKey` | list / structure / map (DuckDB) |
| `Split` / `Variable` | union / variant (DuckDB) |
| `CircleDashed` | other types |

#### States and messages

| Icon | Meaning | Where |
|---|---|---|
| `LoaderCircle` (spinning) | Loading, action in progress | `UiButton` (`loading`), results, tree |
| `Database`, `DatabaseArrowDown`, `DatabaseBackup`, `DatabaseArrowUp`, `DatabaseCheck`, `DatabaseX` | Exchanges with the internal database: none, reading, changes waiting, writing, synced, failed | top bar (`SyncStatus`) |
| `Info`, `CircleCheckBig`, `CircleAlert`, `CircleX` | Message: information, success, warning, error | `tones.ts`, for `UiMessage`, `UiToaster` and the "Vérification" step |
| `Eye` / `EyeOff` | Show / hide the password | connections manager (`ConnectionFormServer`) |
| `Undo2` | Restore a database removed from a saved connection, until saving | connections manager (`ConnectionFormFiles`) |
| `FileCheck`, `FilePlus`, `MemoryStick` | Origin of a database held in files: existing file, new file, memory; fixes "L’ouvrir tel quel" and "Le créer" of the "Vérification" step | connections manager (`ConnectionFormFiles`, `ConnectionCheckFiles`) |
| `ChevronDown`, `Check` | Open a list; chosen item | `UiSelect` |
| `Sun`, `Monitor`, `Moon` | Color mode: light, system, dark | top bar (`UiChoiceSwitch`) |
| `User`, `Server`, `Settings` | Profile, connections, preferences | account menu |
| `Languages`, `Database`, `Code`, `Grid2x2`, `SquareTerminal` | Sections of the preferences: language, queries, SQL editor, Pivoteur, console | preferences window |

### Logos of the engines

`web/src/assets/engines/` holds the logos of the database engines and services, to illustrate the connectors, in two folders. `docs/IDEAS-ICONS.md` describes them and gathers the ideas for their use; `docs/IDEAS-ICONS.png` shows them all, engine by engine, on a light and a dark ground.

- `mini/`: one small icon per engine or service, named after it (`postgresql.svg`, `sql-server.svg`...).
- `press/<engine>/`: the official files of the engines Prisme serves or plans (MySQL, MariaDB, PostgreSQL, SQLite, DuckDB, ClickHouse), as their vendors publish them (2026-12-05), under their original names: SVG, PNG and the other formats offered (EPS, AI, ICO...), the archives unpacked. MySQL offers no SVG; MariaDB only logos with its name.

The icons of `mini/` were cleaned without any change to their drawing: identical rendering, pixel for pixel, at 16 and 512 px. The cleaning renames the ids of the Figma export after the logo (`postgresql-clip`, `sql-server-gradient-1`), so that two logos inlined in one page never share an id; it puts the definitions first, writes the colors in lowercase hexadecimal, drops the paint of the clipping shapes, writes the paths with their shortest separators, and indents by two spaces. Each logo is drawn on a 16 × 16 grid (`viewBox="0 0 16 16"`) in its own colors.

### Lengths in pixels

The interface is built in lengths relative to the root, `:root` being fixed: steps of Tailwind's `--spacing`, in `rem`, and `ch` or `em` of a font (rule 10 of [CLAUDE.md](../CLAUDE.md)). Only the strokes of `:root` stay in pixels. A few APIs of dependencies accept nothing but a number of pixels, though. They receive a theme variable converted by `cssPixels` (`web/src/utils/cssLength.ts`): the theme stays the only source of the length, read once, on loading. As `:root` is fixed, and the zoom of the browser does not change the ratio of a `rem` to a CSS pixel, the value stays exact for the whole session; only a change of the browser's default font size, with the page open, needs a reload.

| Dependency | API in pixels | Variables | Where |
|---|---|---|---|
| `reka-ui` 2.12.0 | `side-offset` of the menus and lists (a number, passed to Floating UI). | `--popup-offset` | `UiSelect.vue`, `UiDropdownMenu.vue`, `PivotLayoutPopover.vue` |
| `reka-ui` 2.12.0 | `estimate-size` of `TreeVirtualizer` (built on `@tanstack/vue-virtual`): height of a line of the tree, to turn the scroll position (in pixels) into the lines to draw. | `--row-height` | `NavigatorPanel.vue` |
| `reka-ui` 2.12.0 | `estimate-size` of `ListboxVirtualizer`, on the same library: height of a value of a list. | `--row-height` | `PivotFilterValues.vue` |

The pointer and the scroll position also give pixels. A column of the grid resized with the mouse converts its width into `rem` once, at the time of the drag (`resizedWidth` in `resultGrid.ts`). The result grid turns its scroll position into the rows to draw with the height of a row, read once (`--grid-row-height`, `drawnRange` in `resultGrid.ts`), and places these rows itself in CSS (`calc(var(--grid-row-height) * n)`). The pivot table of the Pivoteur does the same on both axes, with the height of a row of the grid and the widths of its columns of labels (`--grid-row-height`, `--pivot-label-width`, `--pivot-level-width`, in `PivotGrid.vue`). The default width of each of its columns of values is a number of steps of `--spacing`, computed from the lengths of its texts with the width of a character, the room beside the text and the bounds of the estimate of the result grid (`--grid-char-width`, an `em` of the font of the table, which is that of the root, `--grid-cell-room`, `--grid-column-min-width`, `--grid-estimated-max-width`; `defaultSteps` in `pivotWidths.ts`). A width given to one of its columns is a number of steps of `--spacing`: a drag or a fit converts the pixels into steps with the length of a step and the bounds of the grid, read once (`--spacing`, `--grid-column-min-width`, `--grid-fitted-max-width`), and the table draws them in CSS (`calc(var(--spacing) * n)`).

In the code, each of these places carries a comment that starts with "Fixed size" and refers to this section.

These are workarounds too (see "Workarounds"). Before each release, after the update of the dependencies, each API is checked again (process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"): once one accepts a CSS length or a relative unit, the theme variable goes to it directly, and its `cssPixels` goes away, with its row here.

### Splitters

The panels of the layout (object navigator, editors, console, data explorer), of the view of an editor (editor, results, Pivoteur) and the sections of the Pivoteur (columns of the result, zones, table) stand in splitters of Prisme (`web/src/components/split/`): a group (`SplitGroup`) lays its panels (`SplitPanel`) out as a flexbox, with lines between them (`SplitHandle`). A panel takes its default size, a theme length given as it is (`var(--side-panel-width)`), or the size the user gave it, in CSS pixels. The browser shares the room alone, without any smallest size (`min-inline-size` and `min-block-size` at `0`), so that the panels always fit in the window: a window too small shrinks the panel that fills first (the editors), then the others; nothing is clipped, and the page never scrolls. A content that does not fit in its panel scrolls in it (`overflow: auto`). The smallest size of a panel (`minSize`) is a threshold of the drag, below; the editor, the results and the Pivoteur also hold it in the browser (`holdMinSize`, `--view-min-height`: the height that shows two rows of the result grid, 52 steps), so that a window too small makes the view of the editor scroll in its panel instead of crushing them, and that none of them shows under its smallest size. One panel of a group fills the room the others leave; a panel without a default size nor a size kept shares that room with it in equal parts, and keeps the size it shows once a line moves; a group without a panel that fills leaves the room free, to an element marked `data-split-room` (the view of an editor, whose three panels can all fold). In the view of an editor (`editorLayout.ts`), the highest open panel fills, so that the folded ones stay against it, and a line stands only between two open panels, where it resizes the panel under it; a folded panel has no line, and opens from the activity bar. The strategy of a group (`strategy` of `SplitGroup`, `SplitStrategy`) says where the room a line gives or takes goes: to the panel that fills alone (`fill`, by default: the side panels, the console, the sections of the Pivoteur), or to all the open panels beyond the line, in proportion to their sizes at the start of the drag (`proportional`, `shareSizes`: the view of an editor, where raising the Pivoteur shrinks the editor and the results together); each of them stops at its smallest size, the others taking the rest, and the panels that do not fill keep the size they show at the release. The code computes only during a drag or a key on a line (`dragSizes` in `splitLayout.ts`, tested by Vitest), from the lengths it measures then; the browser lays the group out the rest of the time, shown or hidden alike.

- **Drag**: the line follows the pointer (pointer events captured by the handle), and its position is kept as it is at the release, in CSS pixels, without rounding. Below its smallest size, a panel folds past half the way to its folded size (a panel of the layout then closes, its folded size being `0px`); it takes its room from the panel that fills, down to that one's smallest size. A panel that fills and folds (the editor, above the results or the Pivoteur) folds the same way, past half the way below its smallest size; the panel of the line keeps then the size it had. Home and End stop at the smallest and largest sizes, without folding either panel. A panel open under its smallest size (shrunk by the window) never jumps to it as the line starts moving: the size it shows stands for its smallest size during the drag.
- **Keyboard** (pattern "window splitter" of WAI-ARIA, role `separator` with its `aria-value*` in pixels): the arrows move the line by four steps of `--spacing`, Home and End to the smallest and largest size, Enter does what a double click does (give back the default width of a section of the Pivoteur; the lines of the panels have no action of their own).
- **Animation**: a panel that folds or unfolds, and those that take or give its room, change size in a transition of the three parts of `flex`, with Tailwind's default duration and curve (`--default-transition-duration`, `--default-transition-timing-function`); the room marked `data-split-room` follows it, always mounted, its growth going from 0 to 1 while the last panel's goes from 1 to 0. The content shows or hides at once. During the drag of a line, the group is marked `data-resizing` and nothing animates, so that the line stays under the pointer, except while a panel folds or unfolds (`data-folding` on the panel and on the group, from the change to the end of its transition): all the panels of the group then animate, their held smallest size included, and the line glides to its place; with reduced motion asked (`prefers-reduced-motion`), nothing animates either.
- **Box of the zone grabbed while a panel folds or unfolds** (ticket 56): each line holds a transparent box, `.split-hit`, that widens the zone the pointer grabs to `--split-hit-margin` on each side of the line (2 steps, `--split-hit-margin-coarse`, 5 steps, for a coarse pointer); absolute, above the panels beside, it overflows the line on both sides and adds to the scrollable overflow of the panel around the group. A panel that opens starts at `0px`: for the first frame, its line stands against the edge of the group, and half of the box comes out of it. On the right of the data explorer, the panel that holds the columns of the layout (`overflow: auto`) then showed a horizontal scrollbar as wide as the window for a frame, which took 5 px from the height of the navigator, the editors and the explorer and gave them back: a jolt at each opening. Under the console, the page showed a vertical scrollbar for two frames. On the left of the object navigator, the box goes into negative coordinates, which make no scrollbar: no jolt there. Measured on 2026-12-05 in Chrome, frame by frame (`requestAnimationFrame`, the window in front: a hidden window draws no frame, and the transition does not run). Solution, in CSS only (`SplitHandle.vue`, end of its style): `[data-folding] > .split-handle .split-hit { display: none }`. The box leaves while a panel of its group folds or unfolds, `data-folding` being set on the group before the first frame; the line cannot be grabbed for that time, and a drag under way goes on, its pointer captured. Only the lines of the group that animates: they are children of the group's element (tested in `SplitPanel.spec.ts`). Clipping the group (`overflow: clip`) would also hold the box in, but would cut it at every edge, always.
- **Saved**: the sizes and folds of the layout in the display of the editor (`panels`, see "Saved display"), the widths of the sections in the configuration of the Pivoteur of the tab (`fields_px`, `zones_px`; a width saved in steps before, `fields_width`, `zones_width`, is read in pixels and replaced by the next one set).

Measured on 2026-11-11 in Chrome 156 started with `--force-device-scale-factor` at 1, 1.25 and 1.5 (method at the end of "Lines"), on the lines of the navigator, the console and the explorer: each line one pixel of a single color at rest, after each of 40 steps of a drag by one device pixel, after the release (no jump) and after 12 resizes of the window; the band of the hover and the grip symmetric on the line (3 + 1 + 3 pixels and 2 + 3 + 2 at 1.25, 4 + 1 + 4 and 2 + 5 + 2 at 1.5).

The splitter of Reka UI held the layout from 2026-10-25 to 2026-11-11. Its model (sizes in percent of a group always full) cost six workarounds and four tickets drafted, which left with it (`docs/QUESTIONS.md`, question 34).

 are special: a literal one is written `{'@'}`.
- **Every language is complete**: a text added or changed is written in the five languages in the same commit. `npm run test:unit` refuses a key that English lacks, a key that another language lacks (a `partial` language excepted), parameters that differ from English, a key of the code that no file holds, a key that is not a literal, and a message of English that nothing uses.
- **The language shown**: the choice of the user, otherwise the first language of the browser that Prisme has, otherwise English; the messages a `partial` language lacks fall back to English.
- **No text written in a template**: ESLint refuses it (`@intlify/vue-i18n/no-raw-text`) in every `.vue` file of `src` (`EXTRACTED_FILES` of `eslint.config.ts`).

### Lines

A line of the interface (border of a panel, of a field, of the grid, line of a splitter) is one CSS pixel thick (`--line-width`). At a display scale that is not whole (Windows at 125% or 150%, zoom of the browser), a CSS pixel covers a pixel and a quarter or a half of the screen. The browser then treats two ways of drawing a line differently:

- **Border** (or outline): its width is rounded to whole pixels of the screen. The line is one pixel thick wherever it falls.
- **Box one line wide, filled by its background** (`inline-size: var(--line-width)`, `w-px`): its edges are rounded to the pixels of the screen one by one, so the box is painted one or two pixels thick according to its position. A splitter's position changes with the size of the window: the line looks thicker for some sizes, thin for others.

So a line is always a border. The splitters of Prisme (`web/src/components/split/`) draw theirs with the handle's border. Their band of the hover and their grip are the outlines of a box that covers exactly the line (a border as wide as it, in a box of no width): the browser rounds the width of an outline to whole pixels of the screen, as that of a border, and draws it around the pixels of the line, so that the band and the grip keep as many pixels on each side of the line wherever it falls. Until 2026-11-04 they were boxes placed around the line by a `calc()`, whose edges the browser rounded on their own: while a splitter was dragged, the band and the grip slid by a pixel to a side at some positions, at every scale but 200%. A first fix, on 2026-10-14, rounded the position of the line to whole pixels (`round()` in CSS); it lived in a component replaced by the splitters of Reka UI on 2026-10-25, and the problem came back with them. Since 2026-11-11, the splitters are Prisme's own (see "Splitters"). `web/src/__tests__/lines.spec.ts` now fails on any box sized to the thickness of a line, in a `<style>` block or in a class.

The column resize handles of the result grid and of the Pivoteur (`.grid-resizer`, `.pivot-resizer`) follow the same rule: each one is a box of no width set where the line that closes its column starts (`inset-inline-start: 100%` of its header, or the edge of a column of labels), whose pseudo-element covers exactly that line and draws the band with its outline; another pseudo-element, wider and invisible, is the width grabbed by the pointer. Until 2026-11-04 the band was the content box of a handle centered by a `calc()` on the inner edge of the header, half a line before the line itself.

One limit remains, measured on 2026-11-04: when the grid moves by a fraction of a device pixel after it was drawn (a panel beside it resized), Chrome moves its sticky header row (`position: sticky`: the header rows of both grids) by whole device pixels without repainting its cells, which keep the pixel phase of their last paint. The vertical lines of the header then stand one pixel beside those of the body, though their layout positions are equal, and the band of a column handle, which follows the body, is off center on the header's line by one pixel. A reload, or a repaint of the header cells, puts them back in phase; a header row that is not sticky has no shift. A page of its own reproduces it at every scale, 100 % included, in Chrome 156, as well as for any row on a layer of its own (`will-change: transform`). Prisme keeps the limit, with no workaround, until Chromium fixes it. Ticket drafted, not posted yet: [chromium-sticky-row-pixel-shift.md](upstream/chromium-sticky-row-pixel-shift.md); its page tells whether a new version of Chrome fixed it.

To check a change on screen, the scale must be a real one: `Emulation.setDeviceMetricsOverride` of the Chrome DevTools Protocol scales the rendering without rounding the edges the same way, and does not show the problem. Start Chrome with `--force-device-scale-factor=1.5`, resize the window one pixel at a time, and read the pixels across each line in a screenshot: one inked pixel at every size, never two, and for a splitter, as many pixels of band and of grip on each side of its line at every position of a drag.

## Pivoteur

The Pivoteur is the pivot table under the results of an editor. Its specification, in French, is the "Cahier des charges du Pivoteur de Prisme" (<https://claude.ai/artifact/UvfFRfmTaFLZ1d7kDPkDSD>): the code cites its references (F-27, C-11, N-05, D25). Its steps are in [ROADMAP-PIVOTER.md](ROADMAP-PIVOTER.md). The behaviours of the SQL engines it relies on are in [SQL-COMPARISON.md](SQL-COMPARISON.md), its measures in [PERFORMANCES.md](PERFORMANCES.md), chapters 9 to 13.

The first slice of its lot 1 works on the columns of the result, without the dialect: a level is a column, by its index, with a precision for its dates; a measure is an aggregate of a column, `COUNT(DISTINCT)`, `MIN`, `MAX` and `GROUP_CONCAT` with a precision for its dates too. The expressions come with the next slices.

The engine runs in the page, in Rust compiled to WebAssembly, in a Worker, on the rows the page already holds. It sends no query. The server only stores the configuration, and sends the metadata of the columns.

| Part | Role |
|---|---|
| `crates/store` (package `prisme-store`) | Rows of a result in columns: the text of each cell, then the forms derived from it, built once when a reader needs them (dictionary, exact numbers, floats). |
| `crates/pivot` (package `prisme-pivot`) | The engine: groups (`groups.rs`), measures (`measures.rs`), precisions of the dates (`dates.rs`), filters (`filters.rs`), layout of the table (`table.rs`). It does not depend on its target: its tests run natively. |
| `crates/web-engine` (package `prisme-web-engine`, library `web_engine`, compiled file `web-engine-*.wasm`) | The WebAssembly side, without `wasm-bindgen`: its functions take and return numbers and addresses in the memory of the module. Those that answer with data write JSON (`json.rs`) and return its length; `output_address` gives its address. A refused call answers `{"error": {"kind", …}}`. |
| `crates/server/src/tab_pivot.rs` | Types of the saved configuration (`TabPivot`, generated for the interface by `ts-rs`) and `carry_over`. |
| `web/src/components/pivot/pivotWorker.ts` | The Worker: loads the module, runs the messages of the page. |
| `web/src/components/pivot/pivotEngine.ts` | The engine as the Worker drives it, and the messages exchanged with the page. |
| `web/src/components/pivot/pivotTransfer.ts` | Copy of a block of rows into the memory of the module. |
| `web/src/components/pivot/pivotClient.ts` | Page side of the Worker: one Worker per result, fed once, then asked for tables and windows. |
| `web/src/components/pivot/pivotConfig.ts`, `pivot/config/` | The configuration, in pure functions: fitting to a new result (`fittedConfig`) and hidden elements in `pivotConfig.ts`; default aggregate and precisions (`config/measures.ts`: `defaultAggregate`, `precisionChoices`), filters (`config/filters.ts`), request and order to the engine (`config/engine.ts`: `engineRequest`, `engineOrder`), sorts, totals and widths (`config/layout.ts`: `withLevelSort`, `withValueSort`), expressions and labels (`config/labels.ts`), placing and naming (`config/edits.ts`). |
| `web/src/components/pivot/pivotLayout.ts` | Header cells, corner and line labels of a window, in the form of the lines (`labelCells`), marks of the sort buttons. |
| `web/src/components/pivot/PivotPanel.vue` | The panel, under the results of `EditorView.vue`: follows the tab shown, computes, saves. |
| `web/src/components/pivot/PivotSections.vue` | The columns of the result and the zones, by drag and drop and menus, in two sections whose widths the tab keeps (`fields_px`, `zones_px`, in CSS pixels). |
| `web/src/components/pivot/pivotFilterMenu.ts` | Groups of the menu of a filter: aggregate and level of a filter on a measure, precision, condition, and the line of what the condition compares to; the line whose submenu the drop of a filter opens (`operandLine`). |
| `web/src/components/pivot/PivotFilterOperandSubmenu.vue`, `PivotFilterListSubmenu.vue` | The value or the bounds of a filter, refused when they cannot compare, and the list of the values of its column (`PivotFilterValues.vue`), each in its submenu of the menu of the filter. |
| `web/src/components/pivot/pivotMenus.ts` | Groups of the menu of an element that hold values and submenus: settings of a `GROUP_CONCAT` (`concatGroup`), display of a share of a total and its digits (`shareGroup`). |
| `web/src/components/pivot/PivotConcatOrderSubmenu.vue`, `PivotConcatSeparatorSubmenu.vue`, `PivotConcatWindowSubmenu.vue` | The fields of the settings of a `GROUP_CONCAT`, each in its submenu of the menu of the measure: keys of the order, separator with the usual ones, `LIMIT` and `OFFSET`. What is typed applies at Enter, on leaving the field or when the submenu closes, except by Escape (`useSubmenuDrafts`, `web/src/components/ui/submenuDrafts.ts`). |
| `web/src/components/pivot/PivotLayoutPopover.vue` | The layout of the table, in a popover of Reka UI under its button in the header of the panel: form of the lines, repetition of their labels, totals and subtotals of each axis. |
| `web/src/components/pivot/PivotFilterValues.vue` | The list of the values of a column or of the periods of a precision, in the submenu of a filter: listbox of Reka UI, drawn in sight (`ListboxVirtualizer`). |
| `web/src/components/pivot/pivotChoices.ts` | The aggregates, the precisions, the conditions of a filter, the displays of a measure and the usual separators, with their icon, shared by the menus of the elements. |
| `web/src/components/pivot/PivotGrid.vue` | The table, windowed on both axes (`drawnRange`, `columnRange`), with the resize handles of its columns. |
| `web/src/components/pivot/pivotWidths.ts` | Widths of the columns of the table: columns given a width, by their position (`widenedColumns`), room before a column, column at a distance, tracks of a window, width of a drag or of a fit. |

The stages of a table:

1. While the panel is open, the client starts a Worker as soon as the result has its columns (`begin`), then copies its rows into the module as they arrive (`follow`), block by block, with a pause between two blocks so that the page keeps answering. The module appends them to its store, and takes them in before a table (`grow`): a table asked again adds only the rows taken in since to its states (`Engine::update`). During the reception, the panel computes again once the previous computation has ended, at most once per delay (`pivot_refresh_ms`, a setting of the user, 1,000 ms by default); at the end of the query, it copies the last rows, computes a last time, then ends the copy (`end`, then `finish` in the module), which seals the store. The table carries the rows it is computed on (`PivotTable.received`), which the status bar shows as partial until the end. A folded panel computes nothing, and stops its Worker.
2. The page ranks the values of each level in the order of the grid (`compareCells`), once per column; the module ranks the periods of a level with a precision, in the order of time.
3. Each change of the configuration or of the filter of the grid gives a request (`engineRequest`). The panel computes again only when the request changes (`sameRequest`): a name changes only the labels. A level is sent as two numbers, its column and its precision (0 none, 1 year, 2 quarter, 3 month, 4 week, 5 date, 6 hour, 7 minute, 8 second, 9 millisecond, 10 microsecond), a measure as three, its kind, its column and its precision, which only `COUNT(DISTINCT)`, `MIN`, `MAX` and `GROUP_CONCAT` take (`Measure::level`): they then read the dictionary and the ranks of the periods, as a level does. A `GROUP_CONCAT` (kind 9) follows with its settings: `DISTINCT` (0 or 1), the number of keys then the column and the direction of each one (1 for descending), the separator (its length in bytes then one word per byte), `OFFSET`, `LIMIT` (`0xFFFFFFFF` without one), and the longest text in bytes, a setting of the user (`concat_max_bytes`) that `PivotPanel.vue` passes to `engineRequest`. After the measures come two words per measure for its display (`ShowAs`): 0 for its values as they are, 1 for a share of the row total, 2 for a share of the column total, then the digits after the point of a share (0 to 6; 0 for the values). A filter on a measure has none: it reads the values.
4. The table stays in the module. The page reads the windows it shows; a window names its table by the id of the message that computed it, and a window asked for a replaced table is refused (`stale`). A computation carries the area the grid draws (`area`, which `PivotGrid.vue` gives through `drawn`), and its answer the window of that area: the new table and its values are drawn in the same render, without a blank between two tables, during the reception as after a change of the configuration. The grid reads only the area that this window does not cover.
5. A sort gives an order (`engineOrder`) and a setting of the layout gives a layout (`engineLayout`), both sent with the request. The engine compares the words of each: the same request skips the computation, and `lay_out` of the module lays the table out again (`Table::lay_out`), reading the states already there, and gives its new shape. Each answer gives a new id, and comes with the window of the area drawn, as a computation does.
6. An error of calculation (`invalid_number`, `too_large`, `invalid_date`, `overflow`) empties the table and shows its message, with the value in cause. Any other refusal of the engine (`not_numeric`, `share`...) shows its message above the table, which keeps its last computation.

An order holds, per axis, the direction of each level and the values that rank its nodes, named by their path of labels and a measure: a shorter path reads a subtotal, an empty one the grand total. Naming a node by its labels lets the sort survive a new computation, whose nodes have other numbers: a path the table no longer holds, after a filter, ranks nothing, and ranks again once it comes back. Within one parent, the nodes compare by those values, then by their labels; the total stays last. An empty cell or NULL comes first in ascending order; a `MIN` or `MAX` compares as the measure compares, by value for numbers, by code points for texts. Words of an axis: the number of levels and a word per level, then 0, or 1, the measure, the direction, the number of steps, and each step (`0xFFFFFFFF` for NULL, or its length in bytes then one word per byte).

A sort by values lasts as long as the levels of the other axis, and follows its measure (`withFollowedTargets`). The fields `descending`, `sort_lines` and `sort_columns` of the saved configuration are optional, written only when set: a configuration saved earlier reads as it is.

A layout holds the form of the lines and, per axis, its grand total and the subtotal of each level. The engine computes every subtotal whatever the layout, which only chooses the nodes listed: in compact and outline forms, a group stands above its members and stays without its subtotal, its cells empty (`Table::value`); in tabular form, its line comes below its members and leaves without its subtotal; a column leaves without its subtotal. A sort by the values of a node out of sight keeps ranking: the node is still in the table. The labels that tabular form does not repeat depend on the previous line, which can stand outside the window, so each line of a window gives the levels it shares with it (`shared`). The repetition of the labels stays in the page (`labelCells`), and reads nothing again. The fields `form`, `repeat_labels`, `without_row_total` and `without_column_total` of the configuration and `without_subtotal` of a level are optional, written only when set; a level carries its setting, which follows it wherever it goes (F-36). The columns of labels stay on the left of what scrolls while they leave half of the visible width to the values (`frozen` in `PivotGrid.vue`).

A column of values takes its default width or a width given by the user, in whole steps of `--spacing`, named by the path of labels of its node and its measure, as a sort names its values (`column_widths` of the configuration, `PivotColumnWidth`); measure 0 names the column of a node in a table without measures. The labels take a width per level (`width` of a level), or a single one in compact form (`labels_width`). The page sends the named columns with each request (`targets` of `compute`), and `columns_at` of the module answers their positions in the table laid out (`Table::column_at`), `null` for a column the table does not show; words: their number, then for each one its measure, the number of steps and each step. The grid places the columns out of sight by these positions (`pivotWidths.ts`), and learns the position of a column resized since the table was computed: a width draws the table again, without a message to the Worker. A width of a column lasts as long as the levels of the columns, and follows its measure (`withFollowedTargets`); that of a level follows the level. These fields are optional, written only when set.

The default width of a column of values fits its longest text, as the result grid estimates its own columns (`estimatedWidth` in `resultGrid.ts`): its values on every line the layout shows, those out of sight included, and its header with the room of its sort button (`SORT_ROOM`), the label of its measure when the measures head the columns, else the value of its node on the last level of the columns, or `Total`. `text_lengths` of the module gives, for each column of the table laid out, the length of these texts in characters (`Table::text_lengths`), a NULL counting the length of `NULL` and a total that of `Total`, which the page passes; the Worker sends them with the table (`lengths` of the answer `table`), and asks them again after a new layout. The engine reads every group once per table, by node of the columns and depth of the rows, and keeps what it read with the table: a layout shows the values of some depths of the rows, and only combines theirs. The text of a count or of an exact number grows with its magnitude, so the smallest and the largest value of a column give its longest text; a `MIN` or `MAX` of texts reads its cells until its column reaches the longest text of its level (`Engine::longest_text`), and a float is measured without being written (`float_length` of `prisme-store`). `bench/widths` measures this reading (see "Benchmarks").

**Configuration.** Saved as JSON in `result_tabs.pivot` (migration `0023_result_tabs_pivot.sql`, type `TabPivot`) by `PUT /api/results/{id}/pivot` on each change, and read with the tabs of the editor. `TabPivot` keeps the names of the columns it was made for (`fields`): its indexes read them, and a new result is compared to them. A new run replaces the unpinned tabs of an editor: only the server sees the tabs that leave and those that replace them at the same time, so `carry_over` gives each new tab the configuration of the tab of the same text at the same rank, else of the same text, else of the same rank. The page then fits it to the columns of its result (`fittedConfig`): an element follows its column by name, the element of a lost column leaves, except `COUNT(*)`, and a column that holds no dates any more loses its precision, in a level, a measure or a filter.

**GROUP_CONCAT.** `join` in `crates/pivot/src/measures.rs` reads the rows of the table once: it ranks their positions by the keys, a stable sort in which a key compares the ranks of its column as `MIN` and `MAX` do, NULL first; then each row joins its value in its group and in the group of each coarser set of the merges (`coarser_groups`), so that a total reads the rows of its whole group in the order of the keys. `DISTINCT` keeps a pair of group and code once. A group stops joining once its text is full (`Joining`), and only counts the values it leaves out: the text, its mark `…(N)` included, stays within the longest text. A filter does not read this measure yet (`filterable` on the page, `operand` of the engine); a sort compares its texts by code points (`SortKey::Text`). Its behaviours are measured by `agg.group_concat_*` and `agg.cut_bytes` ([SQL-COMPARISON.md](SQL-COMPARISON.md), section 3.6).

**Shares of a total.** A measure shown as a share (`ShowAs`, F-48) is computed with the others, then `State::shares` in `crates/pivot/src/measures.rs` turns its state into `State::Shares`: each group divided by the group of its total, `Groups::find(row, 0)` for the row total, `Groups::find(0, column)` for the column total, which every table computes, whatever its layout shows. Counts and exact numbers divide in integers, the quotient first, then the remainder scaled to the digits, rounded away from zero (`exact_share`), as `average` does; a remainder beyond 10^30 does not hold on 128 bits and gives `overflow`. Floats divide as `DOUBLE` and round with `f64::round`; a share that is not finite gives NULL. A total of 0 or NULL gives NULL (`div.by_zero`, [SQL-COMPARISON.md](SQL-COMPARISON.md), section 3.4). The text of a share (`Value::Share`) is that of an exact number followed by U+202F and `%`, so `Value::length`, the longest texts of the widths and the sort keys (`SortKey::Exact`) read the shares and not the values. A filter on a measure reads `Filter::Measure`, which carries no display. `MIN`, `MAX` and `GROUP_CONCAT` take no share (`share` refusal; `takesShare` on the page), nor more than 6 digits (`MAX_SHARE_DECIMALS`). The saved measure holds `share: { of: "row" | "column", decimals }`, absent for the values as they are.

**Hidden elements.** A level, a measure or a filter saved with `hidden: true` (absent when shown) stays in its zone, and the engine never sees it: `PivotPanel.vue` builds the request, the order, the layout and the widths from `shownConfig`, the configuration without its hidden elements. The engine needs no change. Hiding an element (`withHidden`) leaves the sorts and the widths of the configuration as they are, unlike a removal (`withFollowedTargets`); `shownConfig` names the measures of `sort_lines` and `column_widths` by their position among the measures shown, and drops those of a hidden measure, which come back with it. Their paths stay as they are: a path the table no longer holds, under a hidden level, matches no node (`Table::node_at`), as after a filter. `sort_columns` ranks by the first measure shown, and goes while every measure is hidden. The table names its levels and measures by their position among those shown: a sort or a width set on it goes back to its element through `storedIndex`.

**Filters.** `crates/pivot/src/filters.rs` computes in the order of F-19: the filter of the grid has chosen the rows, the filters on cells keep some of them, then the levels and the measures of the table check their dates, then each filter on a measure computes its groups on these same rows, and a row stays when every filter accepts its group. A filter on cells decides once per distinct value, on the codes of the dictionary of its column or of its precision. Those that read a cell as it is come first (a list, `IS NULL`) and stop nothing, which lets them leave out a cell the others cannot read; a comparison or a precision stops on such a cell only when a row still there holds it. A date, an instant, an hour or a period compares as its text once its form is checked (`comparable`, `is_label` in `dates.rs`), the order of the text being the order of time; numbers compare by value, any other text by code points. `Family` gives the engine the temporal families for that purpose. The table is computed from what remains, with the code of a table without a filter, so its totals count the groups that remain, unlike `GROUP BY ROLLUP … HAVING` ([SQL-COMPARISON.md](SQL-COMPARISON.md), section 3.6). A filter is sent after the measures, up to the end of the words of the request; the engine names a filter by its rank among those that have an effect (`activeFilters`): one that lacks a value is not sent. A level of a filter on a measure is saved by its column: a column that leaves the axes goes back to the default level, and comes back to its level with it. A saved filter holds the values of each condition at once (`values`, `operand`, `upper`), so that changing its condition gives them back. `engineRequest` sends only those of its condition, without `NULL` under `NOT IN`, where it would keep no row: the engine keeps the semantics of ANSI SQL if one is sent. The field `filters` of the saved configuration reads empty when absent, and is always written. A filter saved before the conditions (`kind` `values`, field `comparison`) reads as `in_list` or by its comparison (`crates/server/src/tab_pivot.rs`).

The operand of a filter on a measure is checked twice: by the interface, for the kind of the values (`operandRefusal`), and by the engine (`filter_operand`), which also receives the operands a change of aggregate has made wrong; the element is then marked (F-22). `MIN` and `MAX` at a precision compare the label of a period (`is_label`), `COUNT(DISTINCT)` at a precision a number. A list compares by the text of the cells, as the levels group them: a date outside of the calendar is a value it can keep or leave out, which stops the computation under a precision only when a row that remains holds it. A column of numbers is read whole, once (`Exact::of`, `Approx::of`): a cell beyond 128 bits, or that is no number, stops the computation of the measure that reads it, even in a row a filter leaves out.

**Keys of the columns.** `ColumnTypeInfo.origin` (`ColumnOrigin`) names the table and the column a column of a result reads, and flags a primary key, from the metadata of the protocol ([SQL-COMPARISON.md](SQL-COMPARISON.md), section 3.15); it is saved with the type of the column. A foreign key has no flag there: it comes from the catalog of the connection (`isForeignKey`, `web/src/stores/catalog.ts`), read while the panel is open, without waiting for it. The primary key wins over the foreign key.

**Dates.** A date is read in the text of its cell, by the civil calendar (`crates/pivot/src/dates.rs`). A cell outside of the calendar (a date without a day in it, a year outside of 0001 to 9999, any other text) stops the computation when a row taken into account holds it; the page reads the value in its own rows for its message, and empties the table, as for every error of calculation. The servers read such dates each in their own way ([SQL-COMPARISON.md](SQL-COMPARISON.md), section 3.12). A cell that holds no date stops the computation (`invalid_date`).

**Tests.** `cargo test -p prisme-store`, `-p prisme-pivot` (the example of the specification, `crates/pivot/src/tests.rs`) and `-p prisme-web-engine` run natively. In `web/`, the specs `pivotConfig`, `pivotLayout`, `pivotClient`, `pivotEngine`, `pivotMenus`, `pivotFilterMenu`, `PivotSections.component`, `PivotConcatSubmenus.component`, `PivotFilterSubmenus.component`, `PivotLayoutPopover.component` and `PivotFilterValues.component` run with the other Vitest tests. `node bench/pivot/run.mjs` measures the engine (see "Benchmarks"). After a change of `crates/store`, `crates/pivot` or `crates/web-engine`, see "Working on the interface" for its rebuild.

## Building the single executable

Compile the interface, then Prisme:

```
cd web
npm run build        # writes the compiled interface to web/dist
cd ..
cargo build --release
```

`target/release/prisme.exe` then contains `web/dist` and runs on its own, without Node.js. On Windows, the C runtime is linked statically (`.cargo/config.toml`): the executable does not need the Visual C++ Redistributable.

DuckDB is compiled in by the Cargo feature `duckdb`, on by default (`crates/server`, `crates/connectors`). Its first build compiles the C++ of DuckDB, about ten minutes; the next builds reuse it (see "Build times"). `cargo build --no-default-features` builds Prisme without it: the engine DuckDB stays listed, and its sessions are refused as not supported.

## Update of Prisme

Prisme tells when a newer version is published, downloads it, installs it and restarts on it, from the interface. The decisions and the steps are in [ROADMAP-UPDATE.md](ROADMAP-UPDATE.md); the code is `crates/server/src/updater/` (backend) and `web/src/components/update/`, `web/src/stores/update.ts`, `web/src/api/update.ts` (interface).

- **Source**: the releases of `sfaut/prisme` on the GitHub API, without a token (`github.rs`). A check runs at the start, then every 24 hours; after a failure, within the hour. `--no-update-check` turns it off for the run, whatever the settings. The state of the last check lives in memory (`Updater`, held by `AppState.updates`): `GET /api/update` only reads it, so that the page can ask often without any request to GitHub.
- **Assets**: the executable of the release named `prisme-vX.Y.Z-<platform>` (`linux-x86_64`, `macos-universal`, `windows-x86_64.exe`), checked against `SHA256SUMS`, which the CI attaches to every release (`.github/workflows/ci.yaml`, job `release`). A release without `SHA256SUMS` is never installed.
- **Routes**: `GET /api/update` (state: last check, version available with its notes and breaking changes, installation), `POST /api/update/check`, `/download`, `/install` (`{ force }`) and `/revert`, `GET /api/update/versions` (history: the versions newer than the executable from GitHub, the others from the `docs/CHANGELOG.md` embedded in the executable), `GET` / `PUT /api/update/settings`.
- **Notes**: Markdown is rendered on the server by the crate `markdown` (`notes.rs`); the interface inserts the HTML in a single place, `ReleaseNotes.vue`. A line `Breaking:` of the notes of a version between the executable and the version available shows in the block "Changements importants" of the popover.
- **Settings** (columns of `users`, migration 0068): `update_check` (on by default), `update_mode` (`warn`, `offer` by default, `auto`), `update_ignored_version`, `update_seen_version` (the last version whose notes were shown: when it differs from the running one, the preferences open once on "Versions").
- **Installation** (`install.rs`): download into `<data folder>/updates/vX.Y.Z/`, size and SHA-256 checks, then wait until no statement, transaction or export runs (`activity.rs`; the user can force it), copy of the internal database into `updates/previous/` (`VACUUM INTO`), the new executable staged as `<executable>.new`, the running one kept as `<executable>.old`, then the restart (`restart.rs`): the new executable starts with the same arguments, Prisme waits up to 30 seconds for its `GET /api/health`, and otherwise puts the old one back and restarts it. "Go back" (`POST /api/update/revert`) does the same in the other direction. At the start, a database whose schema is newer than the executable (a return to an older version) is put aside as `prisme.db.newer` and the copy of `updates/previous/` takes its place (`restore_if_newer`).
- **Not installed by Prisme**: in a container, in a folder that Prisme cannot write, or on a platform without an executable: the popover says why (`platform.rs`) and only warns.
- **Interface**: the store polls the state every 10 s while the page is visible (500 ms during a download or an installation), and at once when the page becomes visible again. A server that stops answering during an installation shows the veil `UpdateRestart.vue` in every tab; the page reloads when the server answers with another version.
- **Tests**: the install flow never replaces the executable of the tests; a real installation (two executables, restart, return) is a check by hand.

## Build times

The C++ of DuckDB weighs on every build: what keeps it compiled once, measured in `docs/PERFORMANCES.md`, section 19.

- **Profiles** (root `Cargo.toml`): DuckDB is compiled as in release in every profile (optimized, without debug information nor its assertions), the crates of the workspace keep line tables only, the dependencies no debug information. The build script of DuckDB then has a single fingerprint for `cargo build`, `cargo run`, `cargo test`, `cargo clippy` and any `-p`: none of them compiles it again after another.
- **Compiler cache**: sccache keeps the objects of the Rust crates and of the C / C++ of the `-sys` crates out of the target folders. A new target folder, a `cargo clean`, a release after a debug build, a new version of Rust or of a dependency of the build script reuse the objects of DuckDB instead of compiling them again (cold build of the test binaries: 13 minutes, 2.5 minutes from the cache). Settings of the computer, outside the repository, as sccache is optional:

  ```toml
  # ~/.cargo/config.toml
  [build]
  rustc-wrapper = "sccache"
  ```

  ```toml
  # %APPDATA%\Mozilla\sccache\config\config
  # Folders stripped from the paths before hashing, the longest first: the
  # target folders of the repository share their objects.
  basedirs = [
      'C:\dev\projects\app-prisme\target\claude', # the target folder of Claude Code
      'C:\dev\projects\app-prisme\target',
      'C:\dev\projects',
  ]

  [cache.disk]
  size = 21474836480 # 20 GiB
  ```

  `sccache --show-stats` tells the hits and misses; a change of the settings takes effect once the server restarts (`sccache --stop-server`).
- **Target folders**: each folder holds its own build. A second folder only for an executable to run beside a running Prisme, which locks `target/debug/prisme.exe` (`cargo test` and `cargo clippy` do not link it). A command run with `RUSTC_BOOTSTRAP=1` (an unstable option of Cargo) changes the fingerprints of the crates that read it (`proc-macro2`): it goes to a folder of its own.
- **Without DuckDB**: `--no-default-features` remains the fastest build when a change does not touch it.

## Development servers

`compose.yaml` defines the database servers of development, in Docker: for MySQL, MariaDB and ClickHouse, the oldest version Prisme supports (section 2.10 of [ROADMAP-V1.md](ROADMAP-V1.md)), the latest LTS and the latest version; for PostgreSQL, which has no LTS, the oldest version and the latest one. The tests on real servers and the CI connect to them; the screenshots of the design brief and the checks by hand use them too.

| Service | Port | Version |
|---|---|---|
| `mysql-oldest` | 3311 | 8.0.11, the oldest version Prisme supports |
| `mysql-lts` | 3312 | the latest LTS |
| `mysql-latest` | 3313 | the latest version |
| `mariadb-oldest` | 3321 | 10.6.3, the oldest version Prisme supports |
| `mariadb-lts` | 3322 | the latest LTS |
| `mariadb-latest` | 3323 | the latest version |
| `postgresql-oldest` | 5431 | 12.0, the oldest version Prisme supports |
| `postgresql-latest` | 5433 | the latest version |
| `clickhouse-oldest` | 8121, 8441 over TLS | 25.3.1.2703, the oldest version Prisme supports |
| `clickhouse-lts` | 8122, 8442 over TLS | the latest LTS |
| `clickhouse-latest` | 8124, 8444 over TLS | the latest version |

Each container bears the name of its service, prefixed with `prisme-` (`prisme-mariadb-lts`). The exact versions are those of the images, in `compose.yaml`.

```
docker compose up --detach --wait                # starts them; ready when the command returns
docker compose up --detach --wait mariadb-lts    # starts one, named by its service
docker compose stop                              # stops them, their data kept
docker compose ps                                # their state
```

The servers only listen on `127.0.0.1`. Accounts: `root` (`postgres` for PostgreSQL, `default` for ClickHouse) and `reader`, both without a password; `reader` reads every database and writes nothing. On the first start of a server, the scripts of `servers/` load its data: the databases `shop` and `crm` on MariaDB (`mariadb.sql`), `billing` on MySQL (`mysql.sql`), `warehouse` on PostgreSQL (`postgresql.sql`, its schemas `inventory` and `sales`, with the kinds of objects and the types the navigator and the grid show), `analytics` on ClickHouse (`clickhouse/demo.sql`), and the `reader` account (`reader.sql`, `postgresql-reader.sql`, `clickhouse/users.xml`). The PostgreSQL servers offer TLS with the certificate of their image, signed by no authority: `verify-ca` and `verify-full` refuse it. Those of ClickHouse have a certificate for the name `localhost` alone, made before their first start by the service `clickhouse-certificate` (`servers/clickhouse/certificate.sh`) in `servers/tls/`, which Git ignores: `verify-ca` and `verify-full` accept it with the authority `servers/tls/authority.pem`, whose key is not kept. The tests create their own databases (`test_*`), then drop them.

A container is named after its role: when a new LTS or a new version comes out, only its image changes in `compose.yaml`. The container keeps its name and its port, so the connections saved in Prisme keep working. It is created again, on an empty data folder, so that the scripts of `servers/` run on the new version. The same two commands reload a server after a change of these scripts:

```
docker compose rm --stop --force --volumes mariadb-lts
docker compose up --detach --wait mariadb-lts
```

### Containers of the version research

Comparing versions (support of a function or of a syntax, the version a behaviour changed) uses other containers, one per exact version: `prisme-probe-<engine>-<version>`, named after the full name of the engine (`prisme-probe-mariadb-10.11.19`, `prisme-probe-postgresql-18.7`, though the image of PostgreSQL is `postgres`), with a suffix for a server initialised with other settings (`prisme-probe-mysql-8.4.11-lctn1`: `lower_case_table_names = 1`, which only applies at the initialisation). Each one is created once, then kept stopped: a measurement starts the servers it needs, by groups of 5 at most, then stops them. A version that has its container never gets a second one, and development creates no other containers. The containers of PostgreSQL created for `bench/postgresql` publish their port on `127.0.0.1` only, `54` followed by their major version (`prisme-probe-postgresql-15.20` on 5415), the account `postgres` without a password (`POSTGRES_HOST_AUTH_METHOD=trust`), as a Rust client reaches no container through `docker exec`: `docker create --name prisme-probe-postgresql-15.20 --env POSTGRES_HOST_AUTH_METHOD=trust --publish 127.0.0.1:5415:5432 postgres:15.20`. The variant with PostGIS takes `55` followed by its major version: `docker create --name prisme-probe-postgresql-18.7-postgis --env POSTGRES_HOST_AUTH_METHOD=trust --publish 127.0.0.1:5518:5432 postgis/postgis:18-3.7`. PgBouncer has a container of its own on 127.0.0.1:6432, in transaction mode, in front of `prisme-probe-postgresql-18.7`: `docker create --name prisme-probe-pgbouncer-1.26.1 --env DB_HOST=host.docker.internal --env DB_PORT=5418 --env DB_USER=postgres --env AUTH_TYPE=trust --env POOL_MODE=transaction --env ADMIN_USERS=postgres --env MAX_PREPARED_STATEMENTS=0 --publish 127.0.0.1:6432:5432 edoburu/pgbouncer:v1.26.1-p0`; once started, its account and the IPv4 address of the server are written in it, as its resolver fails on `host.docker.internal` (Git Bash: `MSYS_NO_PATHCONV=1`): `docker exec --user root prisme-probe-pgbouncer-1.26.1 sh -c 'printf "\"postgres\" \"\"\\n" > /etc/pgbouncer/userlist.txt; sed -i "s/^\* = host=[^ ]* port=[0-9]*/* = host=<address> port=5432/" /etc/pgbouncer/pgbouncer.ini; kill -HUP 1'`, the address given by `docker inspect --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' prisme-probe-postgresql-18.7`. Both survive a restart of the container; the address of the server may change when the containers start in another order, and is then written again.

## Tests

### Backend

```
cargo test                           # all fast tests, without Docker
cargo test -p prisme-server          # the tests of one crate
cargo test connections               # the tests whose name contains "connections"
cargo test -- --include-ignored      # also the tests on the development servers, started first
cargo clippy --all-targets           # static analysis, must stay free of warnings
cargo fmt                            # formatting
```

- **Unit tests** sit at the bottom of each `.rs` file, in a `#[cfg(test)] mod tests` block. They also cover the API: HTTP requests go to the application in memory, on an in-memory internal database, without opening a port.
- **Integration tests** sit in the `tests/` folder of each crate, in a single binary per crate (`tests/integration/main.rs`, one module per subject): each test binary links the whole crate, DuckDB included, and one link costs less than several (`docs/PERFORMANCES.md`, section 19). A new subject is a module of that binary, not a new file at the root of `tests/`.
- **Contract suite** (`crates/connectors/tests/integration/contract/`): the tests of the contracts of the connectors (`crates/connectors/src/api.rs`), written once against the traits and run on every engine, through the `Fixture` of each one (`mysql.rs`: the six development servers, ignored by default as the tests on real servers; `sqlite.rs` and `duckdb.rs`: a main database and one attached, empty files of a temporary folder; `duckdb.rs` behind the feature `duckdb`). Each capability an engine declares (`Capabilities`) is checked against what its sessions do, both ways: what it claims works (transactions, stop of a statement and end of a session, parallel sessions, notices, rows estimates, kinds of objects, levels of the namespaces, change of namespace, attachments and the rules of its files), what it denies is refused with `Unsupported`. An engine joins it with its fixture (a source of its own per test, a long statement, a statement that leaves a notice, one that computes the statistics of a table) and a line of `contract_tests!` (`contract.rs`).
- **SQLite** needs no server: its tests (connector, contract suite, query sessions, the CTE of a result read back by `sqlite_reads_back_the_cte` in `crates/connectors/tests/integration/cte.rs`) run in memory and on files of a temporary folder, with a plain `cargo test`.
- **Tests on real servers** (connector, query sessions, exports) connect to the development servers (see "Development servers", and `crates/connectors/src/test_servers.rs`): each one runs on every server of the engines it concerns, in a database of its own, created for it, then dropped. They are ignored by default: start the servers (`docker compose up --detach --wait`), then add `-- --include-ignored`. A server that does not answer fails its tests, with that command. The servers and their accounts (`src/test_servers.rs`) are compiled only under the feature `test-servers` of `prisme-connectors`, which the dev-dependencies of `prisme-connectors` and `prisme-server` turn on: `cargo test` and `cargo clippy --all-targets` have it, a plain `cargo build` or `cargo clippy` checks the build without it.

`cargo test` also regenerates the TypeScript types of `web/src/api/generated/` from the Rust structures (`ts-rs`). After changing a structure exchanged with the interface, run `cargo test`, then `npm run type-check`, and commit the generated types with the Rust change.

`cargo test` also writes the matrix of the capabilities of the engines, [CAPABILITIES.md](CAPABILITIES.md) (`crates/connectors/tests/integration/capabilities.rs`), from the `Capabilities` each driver declares: commit it with the change of a capability. A new field of `Capabilities` or of `FilesRules` does not build until the matrix shows it. The CI fails on generated types or a matrix left out of date.

The ignored test `type_families::` (`crates/connectors/tests/integration/type_families.rs`) writes the inventory of the types of every engine, [TYPE-FAMILIES.md](TYPE-FAMILIES.md): the name and the family (`TypeFamily`) Prisme gives the column of each type, on every server of `compose.yaml` and on SQLite and DuckDB embedded. It runs on the development servers (`cargo test -p prisme-connectors --test integration -- --include-ignored type_families::`): commit the file with the change of a family, and run it again with a new version of an engine.

`cargo test` also checks the inventory of the dependencies, [DEPENDENCIES.md](DEPENDENCIES.md), against the manifests (`crates/server/tests/integration/dependencies.rs`): a dependency added, removed or pinned fails it until its entry follows.

### Interface

In `web/`:

```
npm run test:unit -- --run           # Vitest tests (without --run: run again on every change)
npm run type-check                   # type checking, templates included (vue-tsc)
npm run lint                         # Oxlint and ESLint
npm run format                       # formatting (Prettier): web/src, bench and design/capture, with .prettierrc.json of the root
```

## Benchmarks

### Engine of the Pivoteur

`bench/pivot/` measures where and in what the engine of the Pivoteur (the local pivot table, see `docs/ROADMAP-PIVOTER.md`) should run: in the server (Rust), or in the page, in Rust compiled to WebAssembly or in TypeScript (both run by V8). From the root of the repository; the command adds the WebAssembly target to the toolchain when it is missing:

```
node bench/pivot/run.mjs             # 10,000,000 rows (several minutes, up to 8 GB of memory)
node bench/pivot/run.mjs 1000000     # fewer rows, for a quick run
```

The command builds the Rust sides (workspace `bench/pivot/`, standard library only, release profile of Prisme), then runs, one after the other, in processes of their own:

- the native side (`native/`): the engine (`engine/`) in the server, on the rows as the server keeps them;
- the WebAssembly side (`wasm/`, target `wasm32-unknown-unknown`, driven by `js/wasm.mjs` under Node): the same engine in the page, on one thread; the rows stay in JavaScript, as the grid holds them, and each column is copied once into the memory of the module (`js/transfer.mjs`), which reads only its own memory; the module keeps the default features of the target, SIMD (`simd128`) having given no measurable gain;
- the JavaScript side (`js/bench.mjs`, under Node): the engine written again in JavaScript, with the same shape, phase by phase.

Each generates the same rows (Mulberry32 generator, seed 42, `js/common.mjs` for both JavaScript drivers), as text cells, the way they arrive: `pays` (10 values), `region` (50), `categorie` (20), `produit` (1,000), `canal` (4), `d` (datetime, 2024 to 2026), `qte` (integer, 5 % of NULL), `montant` (decimal with 2 digits), `remise` (float), `client` (100,000 values). Each side then:

1. prepares the typed columns once (dictionaries of the texts, exact numbers scaled to integers); the first pass is measured, as the preparation runs once per result; the WebAssembly side measures the copy of the cells apart;
2. computes the pivot, best of 3 passes: rows `pays`, `region`, `categorie`, `produit` (profile "high") or `canal` in place of `produit` (profile "low"); columns `YEAR(d)`, `MONTH(d)`; 12 measures (`COUNT(*)`, `COUNT`, `SUM`, `AVG`, `MIN`, `MAX` on integers, decimals, a float, datetimes and texts); every subtotal and total (15 grouping sets);
3. native side only: the same computation with the levels and the measures spread over threads, then the JSON of the whole pivot, which the server would send to the page.

The command checks that every side gives the same pivot as the native one (groups, sizes of the grouping sets, checksums of the states, grand total), and exits with 1 otherwise. It prints a summary table and writes the full results, with the machine, to `target/pivot-bench/results-<rows>.json`.

### Parser of the Pivoteur

`bench/parser/` measures `sqlparser` compiled to WebAssembly, as the Worker of the Pivoteur would run it on the expressions of its virtual columns and measures: size of the module, raw and compressed, time to compile and instantiate it, time of a parse. From the root of the repository; the command adds the WebAssembly target to the toolchain when missing:

```
node bench/parser/run.mjs
```

The command builds the module (package `parser-wasm`, `sqlparser` at the version and with the features of Prisme, generic dialect) twice, in the release profile of Prisme and in the `lto` profile of `bench/parser/Cargo.toml` (optimizations across crates). It then measures each module under Node in a process of its own (`bench/parser/measure.mjs`), so that its first parse starts cold: compilation, instantiation, first parse, first parse in a second module compiled from the same bytes, then each expression, best of 5 rounds of 1,000 parses. It checks that every module accepts the expressions of the Pivoteur and refuses the wrong texts, and exits with 1 otherwise. It prints a summary table and writes the results, with the machine, to `target/parser-bench/results.json`.

### Widths of the Pivoteur

`bench/widths/` measures what the default widths of the columns of values of the Pivoteur cost (`Table::text_lengths`, see "Pivoteur"): the engine of Prisme itself (`prisme-pivot`), native, on one thread, the side of chapter 9 of `docs/PERFORMANCES.md` closest to the Worker. From the root of the repository:

```
cargo run --release --manifest-path bench/widths/Cargo.toml --target-dir target/widths-bench              # 1,000,000 rows
cargo run --release --manifest-path bench/widths/Cargo.toml --target-dir target/widths-bench -- 10000000  # more rows (about a minute)
```

The rows and the two pivots are those of `bench/pivot` ("high" and "low", 12 measures, every subtotal and total), generated the same way. For each pivot, best of 3 passes: the computation of the table, the first reading of the lengths of its texts, each pass on a table of its own, then a new layout of the table, and the next reading, which reuses what the first one kept. The command prints a Markdown table, each reading with its share of the step it follows.

### Translation of the interface

`bench/i18n/` measures what `vue-i18n` and a language cost in the bundle (`docs/PERFORMANCES.md`, section 21), and lists the texts written in the components (`docs/ROADMAP-I18N.md`, step 0). From the root of the repository:

```
node bench/i18n/run.mjs [KEYS]       # builds two entries in a temporary folder (network: installs Vite and vue-i18n), 1,100 messages by default
node bench/i18n/inventory.cjs web    # texts of the templates and of the scripts, by area
```

### Streaming of the rows to the Pivoteur

`bench/streaming/` measures what it costs to keep a table of the Pivoteur up to date while the rows of a result arrive (section 5 of `docs/ROADMAP-PIVOTER.md`). From the root of the repository; the command adds the WebAssembly target to the toolchain when it is missing:

```
node bench/streaming/run.mjs                     # 1,000,000 rows by slices of 100,000, 3 passes (a few minutes)
node bench/streaming/run.mjs 10000000 100000 1   # 10,000,000 rows, one pass (a quarter of an hour)
```

The rows and the two tables are those of `bench/widths`. The rows arrive by slices into a store (`prisme-store`), and each table is kept up to date in two ways, on one thread. The first one is the engine of Prisme as it is (`prisme-pivot`), measured at a tenth, at half and at the end of the reception: a new engine on all the rows received, whose first table builds the caches of its columns, then a second table on the same engine. The second one is a prototype of incremental aggregates (`Incremental` in `bench/streaming/src/lib.rs`), in the shape of the engine: each slice is read column by column, aggregated into states of its own, then merged into the states kept, each grouping set from its source in the chain of merges. The prototype checks itself at the end: the states it kept up to date equal those of one pass on all the rows, and it found as many finest groups as the engine. Then the engine of Prisme follows the reception itself (`src/engine.rs`): each slice is appended to its store, taken in (`Engine::grow`, which extends the caches of the columns), then added to the state of the last table (`Engine::update`), both timed apart; at the end, the table updated slice by slice must equal, cell by cell, the table the engine computes from all the rows. The same library runs natively (`src/main.rs`) and compiled to WebAssembly, driven by Node (`wasm.mjs`). Then `post.mjs` measures what sending the rows to a Worker by blocks costs the main thread of the page (structured clone, between `worker_threads`). Each side of the engine runs several times, and each duration keeps its fastest run. The command prints a summary and writes the results to `target/streaming-bench/results-<rows>.json`; its exit code is 1 if the prototype or the engine does not check itself.

`streaming-memory`, another binary of the same benchmark, measures the memory of the engine of Prisme following the reception, natively: an allocator counts the bytes held and their peak. For each checkpoint and each table, it prints the bytes held before the slice, the peaks of `Engine::grow` and of `Engine::update`, and the bytes held with the table; then those of the engine sealed at the end of the reception (`Engine::seal`), its table dropped. The structures of the engine take the same bytes in WebAssembly, but for their pointers and lengths, and a WebAssembly module holds 4 GB at most:

```
cargo run --release --manifest-path bench/streaming/Cargo.toml --target-dir target/streaming-bench --bin streaming-memory -- 2000000 100000
```

### Saved results

`bench/reload/run.mjs` measures what a result of many rows costs on its way into a result tab, and when the page reads it again, on the real server: Prisme built in release, started on a throwaway data folder (`target/reload-bench/`), queries on the latest MariaDB LTS of the development servers. From the root of the repository, the development servers started (`docker compose up --detach --wait`) and the interface built (`npm run build` in `web/`):

```
node bench/reload/run.mjs            # 1,000,000 then 10,000,000 rows (several minutes)
node bench/reload/run.mjs 100000     # fewer rows, for a quick run
```

For each number of rows, the command runs a query of that many rows in the session of an editor (`seq_1_to_<rows>` of the sequence engine of MariaDB, columns like those of the benchmark of the Pivoteur, with its own `LIMIT`). It notes the time of the rows received, then that of the end of the save of the result, which the server ends before sending `done`, and whether the save succeeded. It then reads the saved tabs again, as the page does on opening: their list (`GET /api/editors/{id}/results`, its answer also read from the log of the server, `--verbose`), then the chunks of their rows one by one (`GET /api/results/{id}/chunks/{position}`), the download and the parsing of each one added up. Last, it reattaches a WebSocket to the session, as a page reloaded after the end of the query, and notes the time until the last of the rows sent again (`resumed_rows`). The results go to `target/reload-bench/results.json`, with the log of each server. With `--verbose`, the server also saves each line of its log in the internal database, under the lock of the chunks: the rows received come in about 15 % slower at 10 million rows (`docs/PERFORMANCES.md`, section 10.7).

### Store of the results

`bench/store/run.mjs` measures where the time of the reception of a large result goes, and the round trip of the visible rows between the page and a Worker that would hold the rows (single store of the results, `docs/QUESTIONS.md`, section 2). It starts Prisme as the benchmark of the saved results does, and Chrome without a window, driven over the DevTools protocol by `bench/store/cdp.mjs`, with nothing to install but the browser (Chrome or Edge at their usual place, or the one named by `CHROME`). From the root of the repository, the development servers started (`docker compose up --detach --wait`) and the interface built (`npm run build` in `web/`):

```
node bench/store/run.mjs             # 1,000,000 rows (a few minutes)
node bench/store/run.mjs 100000      # fewer rows, for a quick run
node bench/store/run.mjs --interface # the database alone and the interface only
```

The same query of that many rows runs five times: by the client of MariaDB in its container, the rows thrown away (the database alone); in the interface of Prisme, written in an editor and run by Ctrl+Enter once the interface is quiet; in a page that throws the rows away without parsing them (the server and the transport); in a page that handles them as `querySession.ts` does, without the interface; in a Worker that keeps them in columns (UTF-8 bytes, offsets, validities, the layout of `bench/pivot/js/transfer.mjs`), while the page asks it, at each frame, for a window of visible rows. The code run in the browser is in `bench/store/browser.mjs`. Each step notes the instants of the query sent, of the last rows and of `done`, the processor time of Prisme until the last rows and during the save (sampled every 100 ms, Windows only), that of MariaDB, the work of the main thread of the page and its long tasks, and its memory. The command prints a summary table and writes the results to `target/store-bench/results-<rows>.json`, with the log of the server. With `--interface`, only the database alone and the interface run, to compare changes of the interface; their results go to `results-<rows>-interface.json`.

To compare builds of Prisme, each one is copied aside once built (`npm run build` in `web/`, then `cargo build --release`), then named by the `PRISME_EXECUTABLE` variable: every benchmark of the server (`bench/prisme.mjs`) then runs it in place of `target/release/prisme`, without building. The builds are measured in turns, several times each: on a laptop, the same measure varies by a third from one run to the next.

`node bench/store/trace.mjs [rows]` (200,000 rows by default: the trace slows the page down) says on what the main thread of the interface spends its time during the same reception: it records a trace of Chrome from Ctrl+Enter to the drawing after `done`, and prints the own time of each kind of event of the main thread (scripts, microtasks of Vue, layout, painting, layers). The trace goes to `target/store-bench/trace-<rows>.json`, which the Performance panel of DevTools opens.

`node bench/store/profile.mjs [rows]` (1,000,000 rows by default) says which functions hold the main thread of the interface during the same reception. It builds the interface without minification into `target/store-bench/web-plain`, to keep the names of its functions, and gives its scripts and its stylesheet to the page in place of those embedded in Prisme (the scoped styles of Vue are named after the source of their component); the document, the API and the WebSocket stay those of the server. It samples the JavaScript of the page from Ctrl+Enter to the drawing after `done`, then prints the own time and the total time of the functions that take the most, and the composited layers of the page during the reception. The profile goes to `target/store-bench/profile-<rows>.cpuprofile`, which the Performance panel of DevTools opens. The sampling slows the reception down: the profile gives the shares, `run.mjs` the durations.

The driving of the interface is shared by the three commands (`bench/store/interface.mjs`).

### Batches of rows

`bench/batches/run.mjs` measures how the rows of a result go from the server to the page, by which messages, and how soon the page shows them, for results that arrive fast, slowly or heavy. It starts Prisme as the benchmark of the saved results does, without its log: `--verbose` saves a line per message in the internal database, which would weigh on the comparison of the batches. From the root of the repository, the development servers started (`docker compose up --detach --wait`) and the interface built (`npm run build` in `web/`):

```
node bench/batches/run.mjs                    # every scenario, client under Node
node bench/batches/run.mjs --interface        # also in the interface, in Chrome without a window
node bench/batches/run.mjs --label=new slow   # one scenario, results under a name
```

Five scenarios, each a query on MariaDB with its own `LIMIT`: `fast` (1 million rows of 10 short columns, the query of the other benchmarks), `slow` (600 rows of 1 KB, one every 5 ms), `slow-small` (600 rows of a few bytes, one every 5 ms), `rare` (2,000 rows of 200 bytes found along a scan of 50 million rows) and `heavy` (2,000 rows of 100 KB). For each one, a client under Node notes the time, the rows and the bytes of each `rows` message from the sending of the query. With `--interface`, the interface of Prisme runs it too, driven as by `bench/store`, on an editor of its own: it notes the same messages as the page receives them, the first row drawn in the grid, the long tasks and the work of the main thread. The command prints one line per scenario (number of messages, rows and kilobytes per message, first and last message, longest silence between two messages, end) and writes the results to `target/batch-bench/<label>.json` (`release` by default), with the log of the server. Builds compare as for `bench/store`, named by `PRISME_EXECUTABLE`, in rounds.

## Comparison of the SQL engines

`bench/sql/run.mjs` measures how the SQL engines answer the same expressions, for the reference `docs/SQL-COMPARISON.md`, whose section 2 describes the cases and their results. From the root of the repository, the development servers started (`docker compose up --detach --wait`):

```
node bench/sql/run.mjs
```

The command runs each case of `bench/sql/cases.mjs` alone, on every engine:

- MySQL and MariaDB: the six servers of `compose.yaml`, through the client of each container;
- PostgreSQL: the container of the version research `prisme-probe-postgresql-<version>`, which the command starts when it is stopped, then stops again. It is created once, without a published port nor a password, and reached only by `docker exec`: `docker create --name prisme-probe-postgresql-18.6 --env POSTGRES_HOST_AUTH_METHOD=trust postgres:latest` (the image `postgres:latest` of 2026-10-06 is PostgreSQL 18.6);
- DuckDB: `@duckdb/node-api`, at the version named in `run.mjs`, which the first run installs into `target/sql-comparison/`, outside the dependencies of Prisme;
- SQLite: the one of the Node that runs the command (`node:sqlite`), in memory.

It prints the table of the values, one column per server, and writes the values, the types, the warnings and the errors to `target/sql-comparison/results.json`.

`bench/sql/progress.mjs` measures, on the same six servers, what a second connection of the same account reads of the progress of a running statement (`docs/SQL-COMPARISON.md`, section 3.19): it runs long statements through an account with rights on its own database only, and reads `PROCESSLIST` and `performance_schema` every 300 ms through another connection, open until the statement ends; it drops its database and its account at the end.

```
node bench/sql/progress.mjs
```

`bench/sql/progress-postgresql.mjs` does the same on the two PostgreSQL servers: it reads `pg_stat_activity` (what the statement waits for) and each view `pg_stat_progress_*` of the server (its phase and its counters).

```
node bench/sql/progress-postgresql.mjs
```

### PostgreSQL through Prisme

`bench/postgresql/` measures PostgreSQL through `tokio-postgres`, and through a first client over `postgres-protocol` (`src/protocol.rs`), the way its connector took (`docs/ROADMAP-POSTGRESQL.md`, step 0, decision 3), on the containers of the version research `prisme-probe-postgresql-<version>` of the versions it names (`SERVERS`), started first: the identity and the settings of each server, the text of each type through the simple protocol, the columns a `prepare` describes, the transaction state, the cancellation and the end of a session, the counts of the writes, the notices, the fields of the errors, a read-only session. It prints one Markdown table per measure, one column per version; its results are in `docs/SQL-COMPARISON.md`, section 8. From the root of the repository:

```
cargo run --release --manifest-path bench/postgresql/Cargo.toml --target-dir target/postgresql-measures
```

An argument runs one measure only: `identity`, `values`, `columns`, `transactions`, `cancellation`, `outcomes`, `notices`, `errors`, `read-only`, `protocols` (a prototype of a client of Prisme over `postgres-protocol`, `src/protocol.rs`, against `prepare` then the simple protocol: values, statements, times, `money`), `connections` (TLS, authentication and cancellation through the prototype, on servers made ready once by `bash bench/postgresql/servers.sh`: TLS on, a certificate of the measure in `target/postgresql-measures/tls/`, accounts `measures_scram`, `measures_md5`, `measures_password`, `measures_tls`, `measures_ghost`), `corpus` (168 statements read by the `PostgreSqlDialect` of `sqlparser` and run on every server, on the objects of a schema `corpus` it creates and drops), `keywords` (`pg_get_keywords()` on every server, and the places of a query where `sqlparser` and the most recent server disagree on a keyword), `catalogs` (the columns of the system catalogs the navigator reads, version by version), `inventory` (a database `measures_catalog` holding an object of every kind, created, read kind by kind and dropped on every server), `postgis` (the objects of PostGIS and the text of its types, on `prisme-probe-postgresql-18.7-postgis`), `encodings` (databases in `LATIN1` and `SQL_ASCII`, created and dropped on every server, and a session that changes its `client_encoding`, read three ways), `pgbouncer` (through `prisme-probe-pgbouncer-1.26.1` in transaction mode, in front of the server 18.7: session settings, temporary tables, prepared statements, transaction state, notices, cancellation). The program creates its own tables and types (`measures_*`) in the database `postgres` of each server.

### ClickHouse through Prisme

`bench/clickhouse/` measures ClickHouse through its HTTP interface (`src/http.rs`, over `reqwest`) and through a prototype of its native protocol (`src/native.rs`), on the containers of the version research `prisme-probe-clickhouse-<version>` of the versions it names (`SERVERS`), started first. Its results are in `docs/SQL-COMPARISON.md`, section 9, and its times in `docs/PERFORMANCES.md`, section 22. From the root of the repository:

```
cargo run --release --manifest-path bench/clickhouse/Cargo.toml --target-dir target/clickhouse-measures
```

A first argument runs one measure only (`all`, every one): `protocols`, `identity`, `values`, `sessions`, `errors`, `cancellation`, `read-only`, `writes`, `progress`, `corpus` (the statements of `tests/fixtures/clickhouse/commands.sql`, read by the `ClickHouseDialect` of `sqlparser` and by the server), `catalog`, `connections` (TLS and accounts, on servers made ready once by `bash bench/clickhouse/servers.sh`). A second argument, a version, measures one server only, so that several can be measured side by side; `protocols`, which measures times, runs alone.

The containers have the account `default`, password `probe`, and publish their ports on `127.0.0.1` only, named after the version (`2603` for 26.3): `1` before it for HTTP (12603), `2` for the native protocol, `3` and `4` for the same over TLS. One is created by:

```
docker run --detach --name prisme-probe-clickhouse-26.3.83.10 --ulimit nofile=262144:262144 -e CLICKHOUSE_PASSWORD=probe -e CLICKHOUSE_DEFAULT_ACCESS_MANAGEMENT=1 -p 127.0.0.1:12603:8123 -p 127.0.0.1:22603:9000 -p 127.0.0.1:32603:8443 -p 127.0.0.1:42603:9440 clickhouse/clickhouse-server:26.3.83.10
```

### SQLite embedded in Prisme

`bench/sqlite/` measures the SQLite library that Prisme ships, through `rusqlite` at the version and with the features of Prisme, as the SQLite connector calls it: read-only inherited by an attachment, files created or not by an attachment, databases in memory shared between connections (`memdb`), text of the real numbers, values kept by `INT`, `NUMERIC` and `REAL` columns, interruption, transaction state after an error, `DETACH` while in use, paths on Windows, lexical rules of the texts (comments, quotes, end of a statement and of a trigger, `sqlite3_complete`), `LIMIT` after `VALUES`, pragmas, outcome of a write (`changes()`, `last_insert_rowid()`), opening of the databases of a connection (flags of a database in memory, `ATTACH` with parameters, `database_list`, `table_list`), literals of a CTE and of an `IN` clause, operations on an index. Its results are in `docs/SQL-COMPARISON.md`, section 6. From the root of the repository:

```
cargo run --release --manifest-path bench/sqlite/Cargo.toml --target-dir target/sqlite-measures
```

The program works in a temporary folder of its own, deleted at the end, and prints each measure with what SQLite answered.

### DuckDB embedded in Prisme

`bench/duckdb/` measures the DuckDB library that Prisme ships, through the crate `duckdb` at the version and with the features of `docs/ROADMAP-DUCKDB.md` (decision 5): clones of a connection, one file opened by two instances, empty and missing files, names of the catalogs, read-only instance, interruption, transactions after an error (and `txid_current()`, as `is_autocommit()` of the crate always answers true), outcome of each statement, errors, text of each type through Arrow against DuckDB's own, lexical rules, where a text ends a statement and the body of a trigger, keywords, folders allowed with the configuration locked, settings once locked, extensions (one `INSTALL httpfs` from the network), copy of a database in memory, progress of a query, and what the DuckDB dialect of `sqlparser` reads of DuckDB 2.0. Its argument `neo` measures the same library through `duckdb-neo`, the crate of the connector (`src/neo.rs`): the text of each value read from the data chunks, the types of statement and of result, the interruption step by step, a write given up before its end, the codes of the errors, the instances of one environment, read-only, the progress of a running query (`QueryProgressTracker`). Its results are in `docs/SQL-COMPARISON.md`, section 7. From the root of the repository:

```
cargo run --release --manifest-path bench/duckdb/Cargo.toml --target-dir target/duckdb-measures
```

The first build compiles DuckDB (27 minutes on 22 threads); the keywords of the library go to `target/duckdb-measures/keywords.tsv`, the names of its types to `types.tsv`, from which `crates/dialects/keywords/duckdb.yaml` is written. `duckdb-measures splitting` runs only the measures of where a text ends a statement, `duckdb-measures parser` only those of `sqlparser`, `duckdb-measures keywords` only the keywords and the names of the types (`target/duckdb-measures/keywords.tsv`, `types.tsv`), and `duckdb-measures dialect` only what the dialect of Prisme needs (limits, samples, `ASOF`, the catalog `temp`), and `duckdb-measures pragmas` only the pragmas, the settings and the table functions (which write, which run a text). `target/duckdb-measures/release/duckdb-measures.exe instances <n>` opens `n` instances instead, then waits 20 seconds, for their memory and their threads to be read from outside (`Get-Process`). The program works in a temporary folder of its own, deleted at the end, and prints each measure with what DuckDB answered.

## SQLite engine

SQLite is the library that Prisme embeds (`rusqlite` 0.43.0, `bundled`: SQLite 3.54.1), the first engine of the family of the sources held in files. Its connector is `crates/connectors/src/sqlite/`, its dialect the `Dialect::Sqlite` of `crates/dialects`. Each behaviour of the library that a rule below relies on is measured by `bench/sqlite` and recorded in `docs/SQL-COMPARISON.md`, section 6; the decisions are in `docs/ROADMAP-SQLITE.md`.

### Version

The version is that of the library shipped, read by `sqlite_version()` when a session opens: no oldest supported version (`docs/ROADMAP-V1.md`, section 2.10), no keyword limited to a version. `rusqlite` serves both the internal database and the sources: every crate takes the same version, as they share a single `libsqlite3-sys`. It is compiled without its memory statistics (`SQLITE_DEFAULT_MEMSTATUS=0`, set by `LIBSQLITE3_FLAGS` in `.cargo/config.toml`), as SQLite recommends: they take a global mutex on every allocation (`docs/PERFORMANCES.md`, section 19). The heap limits of SQLite, which need them, are only read by the pragmas `soft_heap_limit` and `hard_heap_limit`, never set.

### Source and locations

A connection is a main database (schema `main`) and 0 to 10 databases attached to it, each one a schema and a location (`connection_files`, `Settings::Files`). Ten is the limit of SQLite (`SQLITE_MAX_ATTACHED`), given by its rules (`FilesRules::attached_max`); an engine without limit gives none, and the form then attaches as many databases as asked. The schema `temp` is reserved, and two databases cannot share a schema, whatever its case. A location (`crates/connectors/src/location.rs`) is:

| Protocol | Typed | Opened |
|---|---|---|
| `file` | an absolute path, with `\` or `/` (`D:\data\v.db`, `D:/data/v.db`, `/srv/v.db`), or a `file:///` URL | as it is, read-write unless the session is read-only |
| `http`, `https` | a public URL, without an account | a copy downloaded into the cache of the data folder (`cache/locations/<user>/`), always read-only (`mode=ro`); downloaded again only when the server says the file changed (`ETag`, `Last-Modified`), within the limits of the preferences (**Bases distantes**) |
| `memory` | `:memory:` | a database in memory of the session (`memdb`, see "SQLite databases in memory") |

A protocol Prisme knows without serving it yet (`s3`, `ftp`...) is refused by a message that names it; a relative path, too. **Nouveau fichier** (new file) is only for `file`: the server asks the driver of the engine to create the database when the connection is saved (`Driver::create`): it reserves the file, refuses one that exists, and lets the engine write it (`FileEngine::initialize`: the empty file stays for SQLite, DuckDB writes its database there); the file is deleted again if the engine cannot write it or the connection is not saved (`crates/server/src/new_files.rs`).

### Opening a session

`crates/connectors/src/sqlite/databases.rs`. The connection:

1. computes the local form of each database on the async side (`files::plan`, shared with DuckDB): the path of a file, the copy of a remote file, found in the cache or downloaded, or the name of a database in memory;
2. opens the main database without `SQLITE_OPEN_CREATE`: a session never creates a file, and its attachments inherit the flag. A missing file, a file that is not a database or a file that cannot be read fails the opening, with its own failure (`ConnectFailure::FileNotFound`, `NotADatabase`, `FileUnreadable`, `Location` for a protocol or a download);
3. attaches the other databases, each by a URI that names its file system (`file:///D:/data/v.db?vfs=win32`, `vfs=unix` elsewhere; `file_uri`, `crates/dialects/src/sqlite/files.rs`), so that a file is read from the disk even on a main database in memory. A database that cannot be attached is left out: the session opens without it, and the identity of the source tells why (`SourceInfo::databases`, a state per database, the main one included). The interface shows it in a banner of the editor and in the **Vérification** (Check) step of the connections manager;
4. runs the SQL of the connection (**À la connexion**), whose statements may only change a setting of the connection: the pragmas of `SESSION_PRAGMAS` (`busy_timeout`, `cache_size`, `case_sensitive_like`, `defer_foreign_keys`, `foreign_keys`, `recursive_triggers`, `temp_store`), which the capabilities of the engine carry (`session_settings`) and the field states.

A read-only session (**Sessions en lecture seule**) opens its connection with `SQLITE_OPEN_READ_ONLY`, which its attachments inherit: the library refuses every write ("attempt to write a readonly database"), whatever the switches.

**Statistics of the query planner.** When the connection asks for it (**Mettre à jour les statistiques**, `FilesSettings::optimize`, off by default), the opening of a query session (`OpenOptions::refresh_statistics`, set by the server for the session's own connection only, not for its parallel connections, the navigator, the exports or a test) also runs `PRAGMA optimize=0x10002` on each file of the source, the form SQLite recommends when a connection that lasts opens: it analyzes the tables that need it, within a limit of rows it sets itself, and writes `sqlite_stat1`, where the catalog reads the row counts. `PRAGMA optimize` fails on a read-only connection, as the sessions are by default (`docs/SQL-COMPARISON.md`, section 6): each file is refreshed on a read-write connection of its own, opened for that alone, on a thread of its own, without delaying the session (`crates/connectors/src/sqlite/statistics.rs`). Only the statistics are written there. The databases in memory and the copies of the remote databases are left out; a failure (file read-only on the disk, locked beyond 5 seconds) only shows in the history of the queries, where the statement is traced.

Testing a connection (`probe`) opens it the same way, then reads the identity. A main database that cannot be opened gets its state, the other databases theirs, attached to a database in memory in its place; a session, though, does not open without its main database.

### Sessions and connections

- **A thread per connection** (`crates/connectors/src/blocking.rs`): the library blocks, so each connection lives on a thread of its own, which runs the orders of the async side one after the other. A result sends its rows through a bounded channel, which holds the thread while the reader is behind.
- **Several connections per session**: the editor's, one per query run in parallel, the navigator's, the exports'. Each one opens the databases of the session, with the same key (`OpenOptions::session_key`): the databases in memory (`memdb`) are shared, and the databases attached to the session's connection, from the navigator or by an `ATTACH` written in SQL, are attached by the other connections too (`crates/server/src/query_session/shared.rs`). A database private to its connection (`ATTACH ':memory:'`) cannot be: the session then runs its batches in sequence, on its own connection.
- **Current schema**: SQLite has no statement that changes it. A session stays on `main` (`switch_namespace` refused, **Utiliser cette base** absent); a name without a schema is searched in `temp`, then `main`, then the attached databases in the order of their attachment, and an object created without a schema goes into `main` (`temp` for a temporary one).
- **Attaching and detaching** from the navigator (`Attachments::attach`, `detach`; WebSocket messages `attach`, `detach`), without a switch: **Attacher une base…** in the **⋮** menu of the source (an existing file or a database in memory, for the session or in the connection), **Détacher pour la session** and **Retirer de la connexion…** in the menu of an attached database. A `DETACH` fails while a transaction or a read uses the database ("database other is locked").
- **Copy of a database into a file** (`Attachments::backup`, WebSocket message `backup`): **Enregistrer dans un fichier…** in the menu of a database in memory, through the backup API of SQLite; a file that exists is refused. No switch: the copy writes no database of the session, so a read-only session copies too.
- **Import of a remote database** (`POST /api/connections/{id}/imports`): **Importer dans un fichier…** in the menu of a remote database, and **Importer…** beside its location in the form of the connection, saved and unchanged. Both ask for the new file in the window shared with the copy (`ConnectionNewFileDialog`); once downloaded, the file is the location of the database in the connection and in the input of the form, and the sessions of the connection close.

### Values and types

`crates/connectors/src/sqlite/statement.rs`. The first row of a result is read before its columns are sent: a statement fails at its first step as at its preparation (a broken constraint, a read-only database), and a column without a declared type takes the type of its first value.

- **Type of a column**: its declared type (`column_decltype`). A name of a type of another engine gives its family, as the user declared it: `BOOLEAN` / `BOOL`, `UUID` / `GUID`, `JSON` / `JSONB`, `ENUM`, `INTERVAL`, `DATE`, `DATETIME` / `TIMESTAMP`, `TIME`, `BIT`, the geometries (`GEOMETRY`, `POINT`, `LINESTRING`, `POLYGON`, their `MULTI` forms, `GEOMETRYCOLLECTION`). Any other name follows the rules of the affinity of SQLite: a name holding `INT` is an integer; `CHAR`, `CLOB` or `TEXT` a text; `BLOB` binary data; `REAL`, `FLOA` or `DOUB` a floating-point number; else a decimal. The CTE of a result writes a value of a column of bits or of a geometry by its class (`FlavorSpec.valuesTyped`): an integer as a number, a text as a string, bytes in hexadecimal. Without a declared type (an expression), the storage class of the first value: `INTEGER`, `REAL`, `TEXT`, `BLOB`, or `Other` when it is `NULL`. The value of a cell keeps its own class: SQLite types values, not columns.
- **Origin of a column**: its database, its table and its column (`column_metadata`), for the navigator and the grid.
- **Text of a value**: an integer in decimal; a real number in plain decimal, with the fewest digits that read back the same value (`100`, `100000000000000000000`, `0.0000001`; SQLite itself writes `100.0` and `1.0e+20`; `crates/connectors/src/number_text.rs`, `docs/ROADMAP-SQLITE.md`, decision 14); a text as it is; a blob in hexadecimal (`0x...`), as MySQL shows its binary data.

### Outcome of a write

From `changes()` and `last_insert_rowid()`, once the statement ran. `changes()` keeps the count of the last write after a statement that writes nothing: it counts only when `total_changes()` grew. SQLite counts the rows a statement wrote itself, triggers left out: an `UPDATE` counts its rows found, changed or not; an upsert its rows inserted and updated together; a replacement its rows written, without those it deleted. The tab therefore tells the rows inserted, found or deleted (`sqlite::statement::outcome`), an upsert and a replacement their rows written together (**lignes concernées**, rows affected), and the row id of the row inserted when a statement inserted a single one. SQLite sends no warning: the engine has no notices (`notices` false), and the tab never shows any.

### Transactions

- Statements: `BEGIN [DEFERRED | IMMEDIATE | EXCLUSIVE] [TRANSACTION]`, `COMMIT` / `END`, `ROLLBACK`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`. `START TRANSACTION` is not SQLite: the library refuses it as a syntax error.
- State: read after each request by `is_autocommit()`, without a statement. A failed statement (a broken constraint, a syntax error) leaves the transaction open; `INSERT OR ROLLBACK` that fails rolls it back.
- An interruption inside a transaction rolls the whole transaction back: the rows written before the interrupted statement are gone.

### Cancellation

The canceller calls `sqlite3_interrupt` (`InterruptHandle` of `rusqlite`), from any thread: the running statement stops at once with "interrupted", and the connection stays usable. An interruption sent while no statement runs stops nothing; ending the session marks it ended too, so that the orders still waiting fail instead of running.

### Errors

An error of the library is an answer of the engine (`FailureCause::Engine`, `crates/connectors/src/sqlite/failure.rs`): its extended code, the name of that code and its message. The interface writes "SQLite a répondu (SQLITE_CONSTRAINT_UNIQUE, code 2067)". The other errors of `rusqlite` (a value it cannot convert, a statement it refuses) are the driver's, which the interface names "Le pilote de connexion (rusqlite) a signalé".

### Catalog

`crates/connectors/src/sqlite/catalog.rs`, read on the thread of the connection by the pragmas of the library:

- one level of namespaces, the schemas (`NamespaceLevel::Schema`): `main`, the attached databases, and `temp` once the connection created a temporary object. `temp` is a schema of the system, hidden when the connection hides its system schemas. Each schema of the navigator carries the protocol of its location (`file`, `https`), `memdb` or `memory` (see "SQLite databases in memory");
- tables, views, and tables of the system (`sqlite_schema`, `sqlite_sequence`, `sqlite_stat1`..., and the shadow tables of the virtual tables) in their own folder; no procedure, function nor event, which SQLite does not have;
- the row count of each table that `ANALYZE` measured, read in `sqlite_stat1` (`rows_estimate`): that of its last `ANALYZE`; a table never analyzed shows none;
- the comments of the tables, views, columns, indexes and triggers, read in the text of their `CREATE` (see "Comments of the objects");
- columns, indexes, foreign keys, references and triggers, in the neutral forms of MySQL: the primary key is an index named `PRIMARY`, even that of a rowid table; the column `INTEGER PRIMARY KEY` is `auto_increment`, as SQLite fills it; a foreign key, which SQLite does not name, is named by its number in its table (`fk_0`); the index of a constraint keeps the name SQLite gives it (`sqlite_autoindex_t_1`).

### Dialect

- **Lexical rules** (`crates/dialects/src/lib.rs`, read by the splitter and the editor): `--` opens a comment without a space after it, `#` opens none; a block comment does not nest; the backslash escapes nothing; a quote is doubled (`'it''s'`); names in double quotes, backticks or square brackets (`[a b]`); the body of a trigger (`BEGIN ... END;`) holds its `;` without a `DELIMITER` command.
- **Keywords**: `crates/dialects/keywords/sqlite.yaml`, the 147 keywords of the library, checked against `sqlite3_keyword_name` by the test `sqlite_keywords_are_those_of_the_library`.
- **Parser**: the `SQLiteDialect` of `sqlparser`, with the statements Prisme parses itself: `PRAGMA`, `DETACH`, `VACUUM`, `REINDEX`, and `CREATE VIRTUAL TABLE` with any module arguments (`crates/dialects/src/sqlite/statements.rs`).
- **Default limit** (`crates/dialects/src/limit.rs`): `LIMIT -1` and `LIMIT a, b` are limits written. A `LIMIT` belongs to a `SELECT`: a query whose last term is a `VALUES` takes none (`capped`), and Prisme stops reading it after the extra row.
- **Session settings**: the pragmas of the connection (`SESSION_PRAGMAS`), with a value, change like a `SET SESSION` of MySQL, in the editor and in the SQL of the connection.

### Writes and pragmas

The classification (`crates/dialects/src/classify.rs`) gives each statement its switches, as for MySQL (`docs/ROADMAP-V1.md`, section 2.4). What SQLite adds:

- two switches of its own: **ATTACH / DETACH** (an `ATTACH` or `DETACH` written in SQL, for the session, read-only sessions included; the file within the restrictions of "SQLite databases in memory") and **Maintenance** (`VACUUM`, `REINDEX`, `ANALYZE`, and the pragmas that write in the file: `optimize`, `wal_checkpoint`, `incremental_vacuum`, and the function `pragma_optimize()`);
- the switches SQLite does not need: `TRUNCATE`, `RENAME` of the tables, the functions, procedures and events. The settings show every switch for every engine, and the tooltip of each one names the engines it concerns (`GET /api/write-kinds`);
- `INSERT OR REPLACE` and `REPLACE` need `INSERT` and `DELETE`, `UPDATE OR REPLACE` needs `UPDATE` and `DELETE`, `ON CONFLICT DO UPDATE` needs `INSERT` and `UPDATE`; `CREATE VIRTUAL TABLE` needs `CREATE TABLE`; `CREATE INDEX` and `DROP INDEX` need `ALTER TABLE`, `REINDEX` needs **Maintenance**;
- a table of the schema `temp`, written `temp.t` or created by `CREATE TEMP TABLE`, is a temporary table, and an index named in `temp` an operation on a temporary table;
- pragmas: SQLite runs an unknown pragma without an error, and reads `name = value` and `name(value)` alike, so the text alone cannot tell a read from a setting. A closed list of the pragmas of the library gives each its role (`crates/dialects/src/sqlite/pragmas.rs`): a read without a value; a read with an argument (`table_info(t)`); a setting of the connection; a write in the file, under **Maintenance**. Any other assignment, and a pragma out of the list, are refused. The `pragma_*()` functions read in a `SELECT`;
- always refused: `VACUUM INTO` (a file written outside the switches), triggers (`CREATE TRIGGER`, whose body would write later under no switch), and an `ATTACH` of a computed name or a relative path.

CSV files are read by the module `csv` of the connector (`crates/connectors/src/sqlite/csv_table.rs`, `docs/ROADMAP-SQLITE.md`, decision 22), registered on every connection once its databases are attached: `CREATE VIRTUAL TABLE temp.t USING csv(filename = 'D:\data\t.csv', header = yes)`, with the parameters `filename`, `header`, `columns`, `schema`, `delimiter`, `quote` and `flexible` listed at the top of the module. Every value is a text, read-only; a value that is not UTF-8 fails the read. A row of another width than the table is read as the extension `csv` of SQLite reads it (`docs/SQL-COMPARISON.md`, section 6): a missing value is an empty text, the values beyond the width are ignored; `flexible = no` makes it fail the read instead (`ReaderBuilder::flexible` of the crate `csv`, kept with the table). With **Dossiers autorisés** (`FilesAccess::allowed_folders`), the module reads only the files of `files::Reach`: those of the allowed folders, by an absolute path without `..`, and those of the databases of the connection. It checks the path each time a table opens, so a table kept in a database file is checked too, whoever wrote it; one out of the allowed folders cannot be read, described nor dropped in such a session.

With **Dossiers autorisés**, an `ATTACH` reaches the same files (`docs/ROADMAP-SQLITE.md`, decision 23), written in SQL or asked from the navigator: an authorizer of SQLite (`restrict`, `crates/connectors/src/sqlite/databases.rs`) refuses the name of any other file, read as a path or as a URI of the default file system, and an `ATTACH` by an expression, whose name it cannot read; SQLite answers "not authorized". Prisme attaches the databases of the connection by a literal for the authorizer to read their names, and a database in memory (`':memory:'`, `memdb`) is always attached. The tests of the server give `files_connection` its folder as allowed folder, and turn the switch off for `memory_connection`, whose tests attach files of temporary folders.

### Interface

What the interface knows of SQLite (`web/src/api/flavors.ts`, `FLAVORS.sqlite`), besides its capabilities:

- **Editor**: operators `*+-%<>!=&|/~`, parameters `@`, `:`, `?`, `$`; no `_charset` cast nor unquoted bit literal; names in square brackets highlighted as names (`editorDialect`, `web/src/components/editor/sqlDialect.ts`).
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`, `inClause.ts`): rows written `(…)` without `ROW`, dates and times as texts (SQLite has no typed literal of a date), bytes in hexadecimal (`X'FF001A'`), names in double quotes, the backslash doubled nowhere. A CTE for another dialect follows that dialect's default lexical rules.
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX "s".new_index_name ON "t" (...)`, the schema on the index name; `REINDEX "s"."i"`; `DROP INDEX "s"."i"`, never for `PRIMARY` nor an index whose name starts with `sqlite_`. SQLite has no `ALTER INDEX`: no renaming.
- **Badge**: teal (`--badge-sqlite`, `web/src/assets/main.css`).
- **Connections manager**: the form of the sources held in files (`ConnectionFormFiles.vue`: main database, attached databases, SQL run at connection with the pragmas it accepts, schema `temp` in the navigator), and the **Vérification** step database by database (`ConnectionCheckFiles.vue`).

## SQLite databases in memory

Decided on 2026-11-23. The measures behind each point are in `docs/SQL-COMPARISON.md`, section 6.

### Why the main database in memory is a `memdb` database

A SQLite connection whose main database is **En mémoire** (or a `:memory:` database of its settings, or one attached from the navigator) holds a scratch database that lives with its session. A session opens several connections on the same source: the editor's, one per query run in parallel (Ctrl+Shift+Enter), the navigator's, the exports'. A database opened as `:memory:` belongs to its connection alone: a table created in the editor would be missing from the navigator, the parallel queries and the exports. The connector therefore opens these databases in the file system (VFS) `memdb` of SQLite, under a name of the session (`file:/prisme/<session key>/<schema>?vfs=memdb`, `crates/connectors/src/sqlite/databases.rs`): every connection of the session sees the same database, freed once the last one closes.

Two kinds of databases in memory follow, which the navigator tells apart by their badge (`docs/ROADMAP-SQLITE.md`, step 6):

| Badge | Database | Seen by |
|---|---|---|
| `memdb` | Main database **En mémoire**, `:memory:` database of the settings or attached from the navigator | Every connection of the session |
| `memory` | `ATTACH ':memory:'` written in SQL | Its connection alone: the batches of the session then run in sequence on it |

### Why `ATTACH` written in SQL has restrictions

SQLite opens an attached database in the file system of the main database, unless the `ATTACH` names another one. On a main database in `memdb`, `ATTACH 'D:\data\sales.db' AS sales` thus attaches an empty database in memory named after the path, and never reads the file: `SELECT * FROM sales.orders` answers "no such table", and a `CREATE TABLE sales.t` writes into memory, lost with the session. On a main database held in a file, the same `ATTACH` reads the file. The behaviour comes from the choice of `memdb`, which the user does not see; the same text works in SQLite alone (`sqlite3 :memory:`). Prisme answers for it.

The file of an `ATTACH` written in SQL is therefore (`crates/dialects/src/sqlite/files.rs`):

- a literal absolute path (`D:\data\sales.db`, `D:/data/sales.db`, `/srv/sales.db`), refused on a main database in memory;
- `':memory:'`;
- the URI of a file in the file system of the disk, its only parameter `vfs`, which names it: `vfs=win32` on Windows, `vfs=unix` on Linux and macOS (`file:///D:/data/sales.db?vfs=win32`, `file:/D:/data/sales.db?vfs=win32`, `file:D:/data/sales.db?vfs=win32`, `file://localhost/D:/data/sales.db?vfs=win32`). Naming the file system opens the file on the disk whatever the main database.

Refused, before anything runs:

- a computed name (`'/srv/' || 'sales.db'`) and a relative path, read from the folder where Prisme runs: the classification of the statement (`crates/dialects/src/classify.rs`), a write that no switch allows (`write_forbidden`);
- any other URI: `vfs=memdb` would name a database in memory of another session, of the same user or of another, and the parameters `mode` and `cache` would change the opening that the connector chose (read-only, no creation of a file). Same refusal;
- a path alone on a connection whose main database is in memory: the connector (`check_attached_paths`, `crates/connectors/src/sqlite/driver.rs`) gives `attach_path_in_memory`, whose message gives the URI to write for the system Prisme runs on (`file:///D:/data/sales.db?vfs=win32` on Windows, `file:///srv/sales.db?vfs=unix` elsewhere).

The attachments of the navigator and of the settings go through that URI already (`file_uri`, `crates/dialects/src/sqlite/files.rs`): only the `ATTACH` written in SQL meets these restrictions.

### Solutions considered

| Solution | Decision | Reason |
|---|---|---|
| One connection shared by the editor, the parallel queries, the navigator and the exports | Dropped | A SQLite connection runs one statement at a time: the parallel queries would run in sequence, the navigator and the exports would wait for a long query, and an interruption stops every statement of its connection. |
| `:memory:` on each connection | Dropped | Each connection would get a database of its own: a table created in the editor would be missing elsewhere. |
| Shared cache (`file::memory:?cache=shared`) instead of `memdb` | Dropped | SQLite discourages the shared cache, and its locks between the connections of a session were never measured; `memdb` gives the same sharing. |
| Prisme rewrites the path of the `ATTACH` into its URI, the editor unchanged | Dropped | The user types one text and Prisme runs another. |
| Prisme rewrites the text of the editor before running it | Dropped | The editor would hold a form tied to one system (`vfs=win32` fails on Linux), and its text would change under the user's eyes. |
| Let the path alone through, the limit documented | Dropped | It attaches an empty database without a word, against rule 2 of `CLAUDE.md` (never a silent approximation). |
| A badge on the main database alone, without a refusal | Dropped | It warns the user beforehand, but does not prevent the empty database. Kept alongside the refusal. |
| Refuse the path alone, the message giving the URI for the system, and a badge `memdb` / `memory` in the navigator | **Kept** | The user writes what runs, the refusal explains the cause and the fix, the badge shows the file system beforehand. |

## DuckDB engine

DuckDB is the second library that Prisme embeds (DuckDB 2.0.1, through its C interface v2: the crate `duckdb-neo` =0.20001.0, features `bundled-json`, `bundled-parquet`, `bundled-icu`), the second engine of the family of the sources held in files, behind the Cargo feature `duckdb`, on by default (`cargo build --no-default-features` builds without it: the engine exists, its sessions answer `Unsupported`). Its connector is `crates/connectors/src/duckdb/` (`duckdb.rs` for what holds without the library), its dialect the `Dialect::Duckdb` of `crates/dialects`. Each behaviour of the library that a rule below relies on is measured by `bench/duckdb` and recorded in `docs/SQL-COMPARISON.md`, section 7; the decisions are in `docs/ROADMAP-DUCKDB.md`, decision 38 for the choice of `duckdb-neo` over the crate `duckdb`.

### Version

The version is that of the library shipped, read by `SELECT version()` when a session opens: no oldest supported version, as for SQLite. `duckdb-neo` is in beta: its version is pinned (`=`) and reviewed with each version of DuckDB, its behaviours measured again by `bench/duckdb` (`neo`) before the connector relies on them. `crates/connectors/src/duckdb/library.rs` tests the lists of the dialect against the library (keywords, pragmas, settings of security, functions): a new version that changes one of them fails there.

### Source and locations

The same as SQLite (see "SQLite engine"): a main database and the databases attached to it, each at a location `file`, `http`, `https` or `memory`, a remote one a read-only copy in the cache. What differs:

- **Names of the catalogs**: each database is a catalog. The main one takes the name DuckDB gives its file, up to the first dot of its name (`D:\data\shop.duckdb` gives `shop`, `sales.2026.duckdb` gives `sales`), `_db` added to `main`, `temp` and `system`, `memory` in memory; the copy of a remote file keeps the name of the file of its URL. The form shows it, not editable (`Driver::namespace`). `main`, `system`, `temp` and `memory` are refused as names of attached databases, whatever their case. No limit of databases attached (`FilesRules::attached_max` is `None`).
- **Nouveau fichier**: the driver lets DuckDB write the database in the file it reserved (`FileEngine::initialize`): an empty file is not a DuckDB database.
- **Allowed folders** (**Dossiers autorisés**, `connection_file_options.allowed_folders_only`, `connection_allowed_folders`): a setting of the connection, on by default. The statements reach the files of the databases of the connection and of its allowed folders only, which DuckDB enforces itself (see "Opening a session").

### Opening a session

`crates/connectors/src/duckdb/databases.rs` and `instances.rs`. A session does not open its own instance of DuckDB: the instance belongs to a key, shared by every connection opened under it (see "Sessions and connections").

1. The local form of each database is computed as for SQLite (`files::plan`).
2. The instance of the key is taken from the registry (`instances.rs`), or opened: its settings first, before any file (a SQLite file opened by DuckDB would install its extension from the network), then its main database attached as its default catalog. Settings: `autoinstall_known_extensions = false`, `autoload_known_extensions = true`, `allow_community_extensions = false`, `allow_unsigned_extensions = false`; `extension_directory` (`duckdb/extensions` in the data folder, shared by the users) and `secret_directory` (`duckdb/secrets/<user>`), given by the server (`FilesAccess`); `access_mode = READ_ONLY` for a read-only session, whose attachments are read-only too.
3. The other databases are attached to the instance, each under its alias; a database another session of the key attached already, to the same file, is the same.
4. With **Dossiers autorisés**, the instance is restricted once, by the first session that finds its external access on (`Shared::restriction`, a lock: two sessions opened together would both find it on, and DuckDB refuses the second setting): the extension `excel` loaded, installed first under the switch **Extensions** (`folder_files.rs`, decision 52); the list of the extensions kept (`duckdb_extensions()` is refused afterwards); then `allowed_directories` (the allowed folders), `allowed_paths` (the files of the databases) and `enable_external_access = false`, for the life of the instance: DuckDB changes none of them once the access is off, and neither installs nor loads an extension then. Changing the allowed folders of a connection therefore opens its instance again.
5. The SQL of the connection (**À la connexion**) runs as for every engine: `SET GLOBAL` and `RESET GLOBAL` refused, any other `SET` accepted, though most settings of DuckDB are global to the instance (decision 46, see "Writes, pragmas and functions").

### Sessions and connections

- **One instance per key and mode** (`instances.rs`, decisions 8 and 42): the key of a main database held in a file is that file, as one instance of the process holds a file; that of a main database in memory is the key of its source (`OpenOptions::source_key`), shared by the editors of the connection. The mode (read-only or not) is part of the key. Every connection of a session (the editor's, the parallel ones, the navigator's, the exports') is a connection of that instance: the databases attached, in memory included, the extensions loaded, the secrets and the global settings (`threads`, `memory_limit`) are common to the editors of a connection; the temporary tables, the current namespace and `TimeZone` are those of each connection. The registry keeps a weak reference: an instance lives while a session holds it. A session in the other mode on a file an instance holds gets a clear error.
- **A thread per connection**, as for SQLite (`crates/connectors/src/blocking.rs`).
- **Current namespace**: a catalog and a schema (`NamespaceLevel::Catalog`, `Schema`), read by `current_database()` and `current_schema()`, changed by `USE catalog.schema` (`switch_namespace`, **Utiliser ce schéma**).
- **Attaching, detaching, copying**: as for SQLite, through the navigator (`Attachments::attach`, `detach`, `backup`). A copy into a file attaches the new file, runs `COPY FROM DATABASE`, then detaches it (decision 22).

### Values and types

`crates/connectors/src/duckdb/values.rs` and `statement.rs`. A result comes as the data chunks of DuckDB, read column by column through the C interface v2: every type in its native form, `VARIANT`, `UHUGEINT` and `TIMETZ` included, which the batches of Arrow of the crate `duckdb` lose or cannot read.

- **Text of a value**: the one DuckDB writes (`duckdb_v2_value_to_string`), the same as `CAST (... AS VARCHAR)` for every type measured but `TIMESTAMPTZ`, cast to `VARCHAR` by the connection in the time zone of the session, unless the user asks for UTC (a setting of the user, `ZonedText`, decision 41); the time zone of the session is a setting of the user too (migration `0054_users_time_zone.sql`). A floating-point number in plain decimal (`number_text`); a `BLOB` in hexadecimal (`columns::hex`), from its bytes (`BlobValue`), where DuckDB writes `\xFF`; nested values (`LIST`, `STRUCT`, `MAP`, `UNION`) as DuckDB writes them.
- **Type of a column**: its logical type, named as DuckDB names it (`DECIMAL(38,9)`, `STRUCT(a INTEGER, b VARCHAR)`), in the families `Boolean`, `Uuid`, `Interval`, `List`, `Struct`, `Map`, `Union`, `Variant` besides those of MySQL, each with its icon in the grid. DuckDB gives no origin of a result column.
- **Reading**: the head of a result (its columns and first row) comes back at once, then the rows one data chunk after the other through a bounded channel. A statement whose result is a count of rows or nothing runs to its end (`drain`) before its head is sent. When the reader goes away (limit of rows, editor closed), a read is dropped; any other statement is drained to its end, never dropped: DuckDB 2.0 aborts a write given up before its end, and the transaction around it (decision 36).

### Outcome of a write

`crates/connectors/src/duckdb/outcome.rs`: the count of rows changed that DuckDB returns as the result of `INSERT`, `UPDATE`, `DELETE`, `COPY ... TO` (`ResultType::ChangedRows`). A write with `RETURNING` gives its rows instead, and no count. No identifier of the row inserted, no notices (`notices` false).

### Transactions

- Statements: `BEGIN [TRANSACTION]`, `COMMIT` / `END`, `ROLLBACK` / `ABORT`.
- State: `is_autocommit()` of the library always answers true. The state is read after each request by `txid_current()` twice: the same identifier inside an explicit transaction, two outside (decision 17).
- An error inside a transaction aborts it (DuckDB 2.0): every next statement fails until its `ROLLBACK`, and the state stays open. A conflict of writes between two editors aborts the second transaction at once ("Conflict on update!"), shown as DuckDB answers it (decision 48).

### Cancellation

The canceller calls the `InterruptHandle` of `duckdb-neo`, from any thread: the statement stops at its next step, and the connection stays usable; an interruption once the connection is closed does nothing. Ending the session marks it ended too, as for SQLite.

### Progress

`crates/connectors/src/duckdb/progress.rs`: the share of the rows DuckDB processed out of those it announced (`QueryProgressTracker`), one tracker per connection, the parallel ones included, read by the server while a query runs (`docs/SQL-COMPARISON.md`, section 7). DuckDB names no stages, and does not estimate every plan: a recursive CTE stays at 0 %.

### Errors

An error of the library is an answer of the engine (`FailureCause::Engine`, `crates/connectors/src/duckdb/failure.rs`): its code from the C interface (`DuckDBError`, `DatabaseCatalog`), its name from the start of its message (`Catalog Error`). The interface writes "DuckDB a répondu (Catalog Error)". An error of the C interface itself (a handle misused) is the driver's.

### Catalog

`crates/connectors/src/duckdb/catalog.rs`, read on the thread of the connection by the functions of the library:

- two levels of namespaces, the catalogs then their schemas (`duckdb_schemas()`): the main database first, then the databases attached, in their order; the catalogs `system` and `temp`, the schemas `information_schema` and `pg_catalog`, are of the system;
- tables, views (`duckdb_tables()`, `duckdb_views()`), sequences (`duckdb_sequences()`), macros and table macros (`duckdb_functions()`), types (`duckdb_types()`): `ObjectKind::Sequence`, `Macro`, `TableMacro`, `Type`;
- the rows of a table, the estimate DuckDB keeps (`estimated_size`); the comments of `COMMENT ON`;
- columns (`duckdb_columns()`), keys (`duckdb_constraints()`), indexes (`duckdb_indexes()`) and triggers (`duckdb_triggers()`, 2.0), in the neutral forms of MySQL: the primary key is an index named `PRIMARY`, a unique constraint an index of its name, a column filled by a sequence (`DEFAULT nextval(...)`) is `auto_increment`.

The files of the allowed folders are listed in the navigator under **Fichiers**, read by `FROM '<path>'` and described by `DESCRIBE` (`crates/connectors/src/duckdb/folder_files.rs`, decisions 49 to 52).

### Dialect

- **Lexical rules** (`crates/dialects/src/lib.rs`, `docs/SQL-COMPARISON.md`, section 7): block comments nest; `--` opens a comment without a space after it, `#` opens none; strings in dollars, tagged or not (`$$it's$$`, `$tag$...$tag$`); the backslash escapes in an `E''` string only; a quote is doubled; names in double quotes or backticks, `[a]` being a list.
- **Keywords**: `crates/dialects/keywords/duckdb.yaml`, the 502 keywords of `duckdb_keywords()` and the names of `duckdb_types()`, checked against the library by the test `keywords_are_those_of_the_library`.
- **Parser**: the `DuckDbDialect` of `sqlparser`, with the statements Prisme parses itself (`crates/dialects/src/duckdb/statements.rs`: variables, `RESET` with a scope, `PIVOT` and `UNPIVOT`, `SUMMARIZE`, `COMMENT ON`, `CREATE TRIGGER`, `DROP MACRO`, `ALTER SEQUENCE`, `ATTACH` with its options, `CONNECT`, `INSTALL`, `COPY FROM DATABASE`, `EXPORT` / `IMPORT DATABASE`, `CHECKPOINT`, `VACUUM`, `PRAGMA` with several arguments) and its tokens (`duckdb/tokens.rs`). A statement left unparsed is refused.
- **Default limit** (`crates/dialects/src/limit.rs`): added to `FROM t` (`FROM` first), `VALUES`, `PIVOT` and `UNPIVOT`, a `USING SAMPLE` or `TABLESAMPLE` kept; `LIMIT 10%` is a limit written; `DESCRIBE`, `SHOW`, `SUMMARIZE`, `CALL`, `PRAGMA`, `EXPLAIN`, `EXECUTE` take none (`capped`).

### Writes, pragmas and functions

The classification (`crates/dialects/src/classify.rs`) gives each statement its switches, as for MySQL (`docs/ROADMAP-V1.md`, section 2.4). DuckDB brings its rules through two methods of `DialectRules` (`crates/dialects/src/rules.rs`), whose defaults are the rules shared by the dialects: `need` (`crates/dialects/src/duckdb/classify.rs`), what a statement needs when DuckDB differs from the shared rules, and `function_kinds`, the switches of the functions a statement calls. What DuckDB adds:

- switches of its own: **Écriture de fichiers**, **Extensions**, **Secrets enregistrés**, **Réglages de sécurité**; `USE`, `ATTACH`, `DETACH`, `CONNECT` under **ATTACH / DETACH**, `CHECKPOINT`, `VACUUM`, `ANALYZE` under **Maintenance**. `CALL` has its switch for every engine;
- pragmas (`crates/dialects/src/duckdb/pragmas.rs`): `PRAGMA name = value` sets the setting `name`, as `SET`; `PRAGMA name` and `PRAGMA name(arguments)` call a pragma function, whose role a closed list gives (the 38 of the library, measured by `duckdb-measures pragmas`, and three of the extensions); a pragma out of the list is refused;
- settings of security (same module): a closed list of the settings that open the files, the extensions, the secrets or the network. Their `SET`, `RESET`, `PRAGMA name = value`, and `RESET ALL`, need **Réglages de sécurité**; every other setting is free. Almost every setting of DuckDB is global to its instance, hence to the editors of a connection;
- functions (`crates/dialects/src/duckdb/functions.rs`): each function that does more than compute a value has a role, read wherever it is called, in a `FROM`, an expression or a `CALL`. `checkpoint`, `force_checkpoint`: **Maintenance**; the functions of the journal and of the profiling: **Réglages de sécurité**; the functions of extensions that write outside DuckDB or run a text on another engine (`postgres_execute`, `postgres_query`, `mysql_execute`, `mysql_query`, the maintenance of `ducklake` and the changes of a catalog of `iceberg`), and those that change the parser (`add_grammar_extension`): **Extensions**; `query('...')`: its text is classified in turn, refused when computed; `json_execute_serialized_sql` and `arrow_scan`: refused.
- functions free by decision, listed with the role `Free` (`docs/ROADMAP-DUCKDB.md`, decisions 32 and 33): `nextval` and `setval`, which change a sequence; the functions of the external resources of 2.0 (`register_external_resource_type`, `create_external_resource`, `destroy_external_resource`, `register_external_resource`, `deregister_external_resource`). To put them under a switch, change their role in `duckdb/functions.rs` and map it in `Functions::called` (`duckdb/classify.rs`), then update the tests `reads` and `asks_the_switches_of_duckdb`. An external resource runs the callbacks of its type (table functions or macros, named when the type is registered) on an internal connection of DuckDB: those calls escape the classification, whatever the function they name. The statements of the resources (`CREATE EXTERNAL RESOURCE`...) are not parsed, hence refused; parsing them is the way to classify them.

Queries run when a connection opens (`init_sql`): checked as for every engine (`session_setting_refusal`): `SET GLOBAL` and `RESET GLOBAL` are refused, any other `SET` is accepted, whatever the scope DuckDB gives the setting. Most settings of DuckDB are global to the instance (`threads`, `memory_limit`), and the instance is shared by the editors of a connection: a `SET threads = 1` among these queries changes it for all of them, each time a session opens (`docs/ROADMAP-DUCKDB.md`, decision 46).

The functions of the extensions are not in the executable: their list comes from the documentation of DuckDB (<https://duckdb.org/docs/2.0/core_extensions/overview>), and a function missing from it is read as a computation. With each new version of DuckDB, before its release: read again the pages of the extensions `postgres`, `mysql`, `sqlite`, `ducklake`, `iceberg`, `full_text_search`, `vss` and `httpfs` for new functions or pragmas that write, run `duckdb-measures pragmas` for those of the library, and update the lists, `docs/SQL-COMPARISON.md` (section 7) and the README.

### Interface

What the interface knows of DuckDB (`web/src/api/flavors.ts`, `FLAVORS.duckdb`), besides its capabilities:

- **Editor**: operators `*+-/%<>!=&|^~@`, parameters `$` and `?`; no `_charset` cast nor unquoted bit literal.
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`): rows in `VALUES (...)` without `ROW`, typed temporal literals (`DATE '...'`), a type `JSON`, bytes in `X'...'`, lists, structures and maps written as their text cast back to their type (`castsNested`).
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX new_index_name ON "c"."s"."t" (...)`, the index unqualified, in the schema of its table; `DROP INDEX "c"."s"."i"`, never for `PRIMARY`. DuckDB neither renames nor rebuilds an index.
- **Badge**: black on yellow (`--badge-duckdb`, `--badge-duckdb-bg`, `web/src/assets/main.css`).
- **Connections manager**: the form of the sources held in files, shared with SQLite (`ConnectionFormFiles.vue`), with the name of the main catalog shown, the allowed folders and their switch; the **Vérification** step database by database.
- **Navigator**: catalogs then schemas, **Utiliser ce schéma**, the folders of the sequences, macros and types, and **Fichiers** for the files of the allowed folders.

## PostgreSQL engine

PostgreSQL is the second engine reached over the network, after MySQL and MariaDB, in the family `server`. Its connector is `crates/connectors/src/postgresql/`, over Prisme's own client of its protocol (`wire.rs`, on the crate `postgres-protocol`, TLS by `rustls` in `tls.rs`); its dialect is the `Dialect::Postgresql` of `crates/dialects`. Each behaviour of the server that a rule below relies on is measured by `bench/postgresql` or `bench/sql` and recorded in `docs/SQL-COMPARISON.md`, sections 3.19 and 8; the decisions are in `docs/ROADMAP-POSTGRESQL.md`, decision 3 for the choice of a client of its own over `tokio-postgres`.

### Version

From 12.0 (`docs/ROADMAP-POSTGRESQL.md`, decision 1), tested on the development servers `postgresql-oldest` (12.0) and `postgresql-latest` (see "Development servers"). One flavor, `postgresql`; a hosted PostgreSQL is a PostgreSQL, the products derived from it are not supported. The catalog branches on the major version for the columns a later version adds (15, 18) and for `reltuples` before 14; the progress reads the views a version has (`pg_stat_progress_analyze` from 13, `_copy` from 14).

### Opening a session

`crates/connectors/src/postgresql/driver.rs`, `wire.rs`:

1. A connection, within `CONNECT_TIMEOUT`, on the database of the namespace, else that of the account: TLS as its mode asks (`crate::tls`), then the authentication the server asks (`trust`, password in clear, md5, SCRAM bound to the TLS channel when the server offers it), with `application_name = Prisme` and `client_encoding = UTF8`. Each refusal has its `ConnectFailure`, which says what to check (`failure.rs`).
2. Its statements, in order: those of **À la connexion**, the schema of the namespace (`SET search_path TO "s", public`), the time zone of the user (`SET TimeZone`, unless the timestamps are asked in UTC), then `SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY` for a read-only session.
3. The identity of the server (`server_version`, `version()`), the digits of its currency (`money`), and all of `pg_type`, which names the types of the columns (`values::TYPES_QUERY`).

### Sessions and connections

- **One connection per session**, bound to its database: the namespace has two levels, the database then the schema (`NamespaceLevel::Database`, `Schema`). The schema changes in place (`switch_namespace`, `SET search_path`); a `SET search_path` written in SQL changes the namespace of the editor too. The database does not: **Utiliser cette base** opens the session again on it (`Capabilities::reopened_levels`), refused while a transaction is open.
- **Connections beside it**, opened on their first need, each through `ServerTarget::bare` (without the initialisation statements nor the read-only mode), and given up after a failure (`server::SideConnection`): the lookups of the types and relations a result names that the session does not know yet (`statement.rs`, `Lookup`), as the connection of the session is busy sending the rows; the readings of the progress; the cancel requests and the end of the process.
- The statements have no name: a session works through PgBouncer in transaction mode, whatever its `max_prepared_statements`, though its `SET`s and temporary tables then stay on a process other clients get (decision 43).

### Values and types

`crates/connectors/src/postgresql/values.rs`. Every value is asked as text (`Bind`), and written as PostgreSQL writes it (`docs/ROADMAP-V1.md`, section 2.11), but for the families Prisme writes the same for every engine: `bytea` in hexadecimal (`columns::hex`), a floating-point number in plain decimal (`number_text`), `money` in plain decimal (decision 32), and bytes that are not UTF-8 in hexadecimal (`columns::text_or_hex`). Booleans stay `t` and `f`, the geometries of PostGIS their hexadecimal EWKB.

- **Type of a column**: its OID, named by the types of the database and its modifier written as `format_type` writes it (`varchar(20)`, `numeric(10,2)`); its family from its category (`typcategory`), its OID and its name: arrays in `List`, composites in `Struct`, ranges and multiranges in `Range`, `inet`, `cidr` and `macaddr` in `Network`, `hstore` in `Map`, the text types of the extensions in `Text`, a domain in the family of its base type ([TYPE-FAMILIES.md](TYPE-FAMILIES.md)). The types of an extension are known by their name and schema, their OIDs changing from one database to the next.
- **Origin of a column**: `table_oid` and `column_id` of `RowDescription`, resolved into its schema, table and column (`RELATIONS_QUERY`); the relations read are forgotten after a statement whose tag is `ALTER`, `DROP`, `COMMIT` or `ROLLBACK`.
- **Reading**: each statement in one round trip (`Parse`, `Bind`, `Describe`, `Execute`, `Sync`); its columns, then its rows as they come from the socket, then its tag and the transaction state. A statement without rows is read to its end by `execute`. A reading given up (`discard`) cancels the statement, then drains its messages.

### Outcome of a write

`crates/connectors/src/postgresql/outcome.rs`: the tag of `CommandComplete` gives the count of rows (`INSERT 0 5`, `UPDATE 3`, `MERGE 2`, `COPY 10`). No identifier of the row inserted (`RETURNING` gives it). The notices (`NOTICE`, `WARNING`, `RAISE NOTICE`) come with the statement and are read by `Session::notices`.

### Transactions

- Statements: `BEGIN` / `START TRANSACTION`, `COMMIT` / `END`, `ROLLBACK` / `ABORT`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`. Prepared transactions (`PREPARE TRANSACTION`) are refused, as the XA transactions of MySQL.
- State: from each `ReadyForQuery` (`I`, `T`, `E`), without a statement. `E` is a failed transaction (`TransactionState::Failed`): every statement is refused until its `ROLLBACK`, shown by the red badge **Transaction en échec** (decision 51).
- The DDL is transactional. A read-only session refuses `CREATE TEMPORARY TABLE` and `nextval()` too; the classification refuses what would lift the mode (`BEGIN READ WRITE`, `SET default_transaction_read_only`, `set_config(...)`, decision 23).

### Cancellation

`session.rs`, `PostgresqlCanceller`: `interrupt` sends a cancel request through a connection of its own, with the key of the session (`BackendKeyData`): the statement fails with 57014, the session goes on. `terminate` runs `pg_terminate_backend(pid)` from another connection, which ends the process of the session whether a statement runs or not.

### Progress

`crates/connectors/src/postgresql/progress.rs`, through a second connection of the account, opened at the first reading and kept out of the history of the queries: the line of `pg_stat_activity` of the process of the session, joined to the view `pg_stat_progress_*` that has it (`CREATE INDEX`, `VACUUM`, `CLUSTER` and `VACUUM FULL`, `ANALYZE`, `COPY`). The stage is the phase of the view, else what the statement waits for (`Lock: relation`, `IO: DataFileRead`); the share is that of the phase, from the counters of its work, none for a phase that counts nothing. No view tells the share of a read (`docs/SQL-COMPARISON.md`, section 3.19, decision 24).

### Errors

An answer of the server is an answer of the engine (`FailureCause::Engine`, `failure.rs`): its SQLSTATE code, named by `sqlstate.rs` (generated from `errcodes.txt`), its message, and `EngineAnswer` with its `position`, `detail` and `hint`. The interface writes "PostgreSQL a répondu (23505 unique_violation)", then the line of the statement with its caret, `DETAIL:` and `HINT:`, as `psql` does (decision 52); the editor underlines the word at the position (decision 49).

### Catalog

`crates/connectors/src/postgresql/catalog.rs`, read in `pg_catalog`, one query per level and part, valid from 12 (decisions 18, 19, 39, 40 and 50):

- the server (the empty namespace): its databases (`pg_database`, without the templates and those that refuse connections), roles and tablespaces;
- a database: its schemas, extensions and event triggers; a database other than the session's is read through a connection of the catalog opened on it;
- a schema: tables (partitioned, foreign; a partition under its partitioned table), views (materialized), functions, aggregates, window functions, procedures, sequences and types (by sort, `ObjectSubkind`), the objects of an extension marked by its name (`ObjectInfo::extension`); rows estimated by `reltuples`;
- a table: its columns (identity, generated, collation, default), keys and indexes (method, predicate, `INCLUDE`, expressions, `NULLS NOT DISTINCT`), `CHECK` and `EXCLUDE` constraints, foreign keys with their deferral, triggers, rules, row security and its policies, the key of a partitioned table and the bound of a partition. A `NOT NULL` constraint of 18 is the nullability of its column.

The schemas of the system: `pg_catalog`, `information_schema`, `pg_toast`, `pg_temp_*`. The extensions: `pg_extension` (created, `Loaded`) and `pg_available_extensions` (`Installed`, `extensions.rs`).

### Dialect

- **Lexical rules**: block comments nest; strings in dollars (`$tag$...$tag$`), `E''` (the backslash escapes there, and in every string when `standard_conforming_strings` is off), `U&''`, `B''`, `X''`; `::` casts; names in double quotes.
- **Keywords**: `crates/dialects/keywords/postgresql.yaml`, tested against `pg_get_keywords()` of the servers (`tests/fixtures/postgresql/`).
- **Parser**: the `PostgreSqlDialect` of `sqlparser`, with the statements Prisme parses itself (`crates/dialects/src/postgresql/statements.rs`: `TABLE`, `DO`, `MOVE`, `CLUSTER`, `REINDEX`, `CHECKPOINT`, `VACUUM (...)`, `CREATE EVENT TRIGGER`, `CREATE PUBLICATION`, `CREATE STATISTICS`, `ALTER SYSTEM`...) and the syntax it misses inside a statement, rewritten on the tokens (`postgresql/tokens.rs`); every command of `tests/fixtures/postgresql/commands.sql` is parsed. A statement left unparsed is refused, a command of `psql` (`\d`) by a message that names it.
- **Default limit**: `LIMIT ALL` and `FETCH FIRST` are written limits; `TABLE t` and `VALUES` get one; `SHOW`, `EXPLAIN` and `FETCH` are read with a capped reading.

### Writes

The classification (`crates/dialects/src/postgresql/classify.rs`) puts each command under the switches of its nearest kind (decision 22): `TRUNCATE` under **TRUNCATE TABLE**; `REFRESH MATERIALIZED VIEW`, `VACUUM`, `ANALYZE`, `CLUSTER`, `REINDEX`, `CHECKPOINT` under **Maintenance**; `DO` under **CALL**; `CREATE` and `DROP EXTENSION` under **Extensions**; `COPY ... FROM` under **INSERT**, `COPY ... TO 'file'` under **Écriture de fichiers**, `COPY ... TO STDOUT` refused and `COPY ... FROM STDIN` refused by the connector (`CopyFail`); `MERGE` by its actions; sequences, types, domains and the other objects of a schema as tables, aggregates and operators as functions; roles and rights, triggers, foreign servers, replication, tablespaces under their switches, `ALTER SYSTEM` under **GLOBAL**. `LISTEN`, `NOTIFY`, `LOCK`, `DISCARD`, `PREPARE`, `DECLARE CURSOR` are free. Each statement under a switch has its entry in `crates/dialects/write_kinds.yaml`.

### Interface

What the interface knows of PostgreSQL (`web/src/api/flavors.ts`, `FLAVORS.postgresql`), besides its capabilities:

- **Editor**: operators `+-*/<>=~!@#%^&|`?`, parameters `$1`.
- **CTE and `IN` clause of a result** (`web/src/components/result/cte.ts`): rows in `VALUES (...)`, each value cast from its text to the type of its column (`'12.50'::numeric(10,2)`), bytes from their hexadecimal text (`'\x616263'::bytea`, decision 47).
- **Operations on an index** (`web/src/components/navigator/indexOperations.ts`): `CREATE [UNIQUE] INDEX new_index_name ON "s"."t" (...)`, then, but for the primary key, `REINDEX INDEX`, `ALTER INDEX ... RENAME TO` and `DROP INDEX`, named by their schema; an object of another database first makes it the current one (decision 53).
- **Badge**: sky blue (`--badge-postgresql`, `--badge-postgresql-bg`, `web/src/assets/main.css`).
- **Connections manager**: the form of the servers (`ConnectionFormServer.vue`), with the **URL de connexion** (`postgresql://`, its `sslmode`, decision 48) and TLS.
- **Navigator**: databases then schemas, **Utiliser cette base** and **Utiliser ce schéma**, the folders of the server (roles, tablespaces) and of a database (extensions, event triggers) after their children.

## ClickHouse engine

ClickHouse is the third engine reached over the network, in the family `server`. Its connector is `crates/connectors/src/clickhouse/`, over its HTTP interface (`http.rs`, on `reqwest`); its dialect is the `Dialect::Clickhouse` of `crates/dialects`. Its behaviours are measured in `docs/SQL-COMPARISON.md`, section 9; the decisions are in `docs/ROADMAP-CLICKHOUSE.md`. The interface does not offer it yet (step 5).

- **Version**: from 25.3 (decision 17), one flavor. No query of the connector depends on the version; only the count of an `INSERT` does (26.3).
- **Session** (`link.rs`, `session.rs`): a `session_id` drawn at random, asked by every request with `session_check=1`, so that a lost session is told and never created again without its temporary tables. A request every quarter of its delay keeps it; `close_session=1` ends it. A session opens on its database, then runs its initialisation statements, its time zone (`session_timezone`) and `SET readonly = 2` when it is read-only. An account in `readonly=1` gets no setting.
- **Rows** (`statement.rs`): `TabSeparatedWithNamesAndTypes`, read line by line as it arrives. The line `__exception__`, or the empty line before it, holds the lines that follow until the end of the body, which tells a failure from a row of that text. The totals and the extremes are ordinary rows.
- **Values** (`values.rs`): the text of the server, its escapes undone; floating-point numbers in plain decimal, states of aggregates in hexadecimal, a `String` too when it is not UTF-8.
- **Stop**: `KILL QUERY` by a request beside the session. A result left is received while its statement is stopped (decision 28).
- **Outcome** (`outcome.rs`): the header `X-ClickHouse-Summary`; `prisme_dialects::clickhouse::mutation` tells the statements that go on after their answer. What a statement reads is not told (decision 30).
- **Progress** (`progress.rs`): the share read, from `system.processes`, by the identifier of the statement; nothing for an account that may not read it.
- **Catalog** (`catalog.rs`): the database `system`; the engine, the TTL and the constraints of a table are read in the text of its definition (`server_text.rs`).

## Connections in the internal database

A connection is split by family of settings (migration `0037_connections_by_family.sql`): what every engine shares in `connections`, the settings of its family in a table of their own, keyed by the connection. The engines, their flavors and the protocols of the locations are reference tables, which a new engine, flavor or protocol joins by an `INSERT` of its migration, without rebuilding `connections`.

| Table | Content |
|---|---|
| `setting_families` | Families of settings: `server`, `files`. Each one names the table of the settings of its connections. |
| `engines` | Engines of the sources, one row per connector (`Engine`): `mysql`, `sqlite`, `duckdb` (migration `0052_engine_duckdb.sql`), each with its family. |
| `flavors` | Flavors an engine detects on connection (`Flavor`): `mysql` and `mariadb` of the engine `mysql`, `sqlite`, `duckdb`. |
| `schemes` | Protocols of the locations Prisme serves (`Scheme`): `file`, `http`, `https`, `memory`. |
| `connections` | Name, engine, SQL run at connection (`init_sql`), session kept (`session_timeout_minutes`), system namespaces shown (`show_system_schemas`), date of creation. |
| `connection_servers` | Family `server` (MySQL, MariaDB): host, port, account, password encrypted (AES-256-GCM, `password_secret`), database, TLS mode (`tls_mode`, `prefer` by default) and certificates of authority (`tls_authority`, PEM text, empty for the built-in roots). Only the password is encrypted, so that the connections are listed without decrypting anything. |
| `connection_files` | Family `files` (SQLite, DuckDB): one row per database, the main one at position 0, then the databases attached, in their order of attachment; alias (its name in the sessions, unique in the connection; the rules of the engine, `FilesRules`, are checked by the server), protocol, location (empty for `memory`). |
| `connection_file_options` | Family `files`: the options of the whole connection, one row per connection (migration `0043_connection_file_options.sql`): statistics refreshed when a session opens (`optimize`), statements restricted to the allowed folders (`allowed_folders_only`, DuckDB, and the CSV files and the `ATTACH` of SQLite, migration `0053_connection_allowed_folders.sql`). A connection without a row has the defaults: no refresh, the allowed folders only. |
| `connection_allowed_folders` | Family `files`: the folders the statements of DuckDB reach besides the files of the databases, absolute paths, in the order of the user (migration `0053_connection_allowed_folders.sql`). |
| `connection_probes` | Last successful connection of each connection: flavor, version, date. A connection never connected has no row. |
| `write_kinds` | Kinds of write that a switch allows (`WriteKind`), `attach` and `maintenance` of SQLite included (migration `0040_write_kinds_sqlite.sql`), `call` for every engine (`0050_write_kinds_call.sql`), those of DuckDB: `file_write`, `extensions`, `persistent_secrets`, `security_settings` (`0051_write_kinds_duckdb.sql`), and `create_schema`, `alter_schema`, `drop_schema`, which replaced its `schemas` (`0055_write_kinds_schemas.sql`, a user who allowed it keeps the three); `user_allowed_writes` holds those a user allows. |

The API sends the settings tagged by their family (`"family": "server"`, `"family": "files"`, see "Testing the API by hand"); `crates/server/src/connections/` reads and writes them (`storage.rs`), and repeats the lengths of the `CHECK`s in its validation (`validate.rs`).

## Comments of the objects

Each element of the catalog (`NamespaceInfo`, `ObjectInfo`, `ColumnInfo`, `IndexInfo`, `TriggerInfo`, in `crates/connectors/src/catalog.rs`) carries the comment its source keeps for it, an empty string when it has none or when the engine has no comment for that kind of object. Where each engine keeps them is measured in `docs/SQL-COMPARISON.md`, section 3.18. The navigator hides them by default; the button **Afficher les commentaires** of its title shows them after the label and the note of each line, in the room left, cut by an ellipsis (`navigator.comments` of the display of the editor, see "Saved display").

- **MySQL and MariaDB** (`crates/connectors/src/mysql/catalog.rs`): the columns `*_COMMENT` of `information_schema`, for the tables, columns, indexes, procedures, functions and events, and the databases in MariaDB (`SCHEMA_COMMENT`, which MySQL does not have: the reader knows the flavor of its server). A view has no comment: `TABLE_COMMENT` reads `VIEW` there, which the reader drops. A trigger has none.
- **SQLite** (`crates/connectors/src/sqlite/catalog.rs`): no `COMMENT` clause; the comments are read in the text of the `CREATE` statements that `sqlite_schema` keeps, by `crates/dialects/src/sqlite/comments.rs`, with the tokenizer of `sqlparser`. A schema has none.

What is read in the text of a SQLite `CREATE`, `--` or `/* */` comments alike, on one line or several:

| Element | Comments read |
|---|---|
| Table, view, index, trigger | Right after the name of the object (schema included, `main.t`), up to its next word or symbol |
| Table, too | After its opening parenthesis, on the same line |
| Column | Inside its definition, after it on the same line (its comma included), and on the lines just before it |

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

Several comments of one element are joined by a space; a comment loses its `--` or `/* */`, the `*` that start the lines of a block, and its blanks and line breaks become one space each. A comment beside a constraint of the table (`PRIMARY KEY (a, b)`) belongs to no column; one written before `CREATE`, or after the closing parenthesis of a table, is not kept by SQLite.

## Adding an engine

An engine fills the contracts that MySQL, SQLite and DuckDB fill: the server asks its driver to the registry, and the components read its capabilities. SQLite and DuckDB are the models of an engine held in files and whose library blocks, MySQL that of a server reached over the network (PostgreSQL, ClickHouse). Its plan is decided with the maintainer first: contracts, procedures, design canvas. Each step below, and each item of a step, becomes a box of the engine's plan (`docs/ROADMAP-<engine>.md`), ticked as it is done.

Measures, first:

1. Each behaviour of the engine that a rule of Prisme will rely on is measured (`bench/sql/cases.mjs` for a behaviour compared between engines, a benchmark of its own for its library, as `bench/sqlite`) or quoted from a source, then recorded in `docs/SQL-COMPARISON.md` (rule 11 of `CLAUDE.md`).
   - **Oldest supported version** of a server engine: the oldest major version its vendor still supports on the day the work on the connector starts, from its first general availability release (`x.0`). Older versions are supported too when their cost, measured on the containers `prisme-probe-<engine>-<version>` (section "Containers of the version research"), is only branches on the version in a few queries of the catalog: no second path for the protocol, the values or the dialect, and no feature withdrawn. The oldest version kept runs the contract suite on its development server `<engine>-oldest`; an older server still works, with a warning (`Flavor::oldest_supported`). An engine built into Prisme has no minimum: its version is the one Prisme ships.

Connector (`crates/connectors`):

2. `Engine` (`src/api.rs`): its variant, its key, its place in `Engine::ALL`. `Flavor` (`src/flavor.rs`): the flavors it detects, their key, their engine (`Flavor::engine`), their dialect (`Flavor::dialect`), their oldest supported version (`Flavor::oldest_supported`).
3. A module `src/<engine>/` (with `src/<engine>.rs`, its module comment and its declarations), one concern per file:
   - files named as in every connector: `driver.rs` (what the engine is, its capabilities, how it opens), `session.rs` (a connection as a session uses it), `statement.rs` (running a statement, reading its rows), `values.rs` (the cells and the types of the columns), `outcome.rs` (what a statement wrote), `catalog.rs`, `failure.rs` (the errors of its driver);
   - as the engine needs them: `progress.rs` for an engine that tells how far a statement has gone, `databases.rs` and `folder_files.rs` (the files of the allowed folders) for an engine held in files, `extensions.rs` (its extensions; for SQLite, the refusal of an engine without any), and a file of its own for what only it does (`statistics.rs` of SQLite);
   - its public API is its driver alone, reached through the registry (`drivers::of`, its `DRIVER` staying private to the crate; `Driver::capabilities` gives its capabilities); the modules shared by the engines (`blocking`, `files`, `number_text`) are private to the crate, the rest of Prisme reaches it through the contracts of `src/api.rs`, and the tests of its own functions are a module of the connector (`src/mysql/tests.rs`);
   - `Driver`: `probe`, `open`, `file_reading` (the statements that read a file of the allowed folders, which the navigator appends to its editor), `capabilities()`, and `DialectOptions` read from the source; a server engine names Prisme on each connection (`server::CLIENT_NAME`), so that the sessions of the server show it: the attribute `program_name` of MySQL and MariaDB (lost over TLS, `docs/upstream/mysql-async-connect-attributes-over-tls.md`), the `application_name` of PostgreSQL;
   - `Session`, `Rows`, `CatalogReader` and `Canceller` (`interrupt` and `terminate`), behind boxed futures;
   - `ProgressReader` (how far a running statement has gone, `ExecutionProgress`), or `NoProgress` for an engine that tells nothing of it;
   - `Attachments` (the databases attached to a session, with `Capabilities::attachments`), or `NoAttachments` for an engine that attaches none;
   - `FileReader` (the columns of a file of the allowed folders, and the extension its engine lacks to read it), or `NoFiles` for an engine that reads no file;
   - `ExtensionReader` (the extensions the engine knows, `ExtensionInfo`, with `Capabilities::extensions`), or `NoExtensions` for an engine without any;
   - errors: an operation the engine does not have answers `ConnectorError::Unsupported`; the errors of its library convert into `ConnectorError` (`From`), without an error type of its own;
   - a server engine implements the contract of its family (`src/server.rs`), the pendant of `FileEngine`: `ServerEngine` (its identity, its capabilities, the namespace of its settings, the opening of a connection, the identity of the server and what its sessions read beside it, `prepare`, then the session over the connection); its driver is that of the family, written once over that trait (`ServerDriver`, `src/server/driver.rs`), which closes the connection on a failure of the opening. It takes the settings of its connections from `ServerTarget::of` (the namespace asked, the initialisation statements, the read-only mode, applied by the engine its own way), opens them within `CONNECT_TIMEOUT` (`within_timeout`), tells the failures of the network in their neutral form (`network_failure`, `timeout`), and compares its version to the oldest one supported through its flavor (`Flavor::is_supported`, `Flavor::oldest_warning`); the connections a connector opens beside a session (the readings of the progress, the lookups, the stop of a statement) are `SideConnection`s (`src/server/side.rs`), over the `SideLink` of its connection: its opening without the settings of the session, its rows as text, its end; its protocol, the opening of its connections and the reading of its rows stay its own;
   - a library that blocks runs on the threads of `src/blocking.rs`, which also reads its results in a stream (`Guarded::execute`, `BlockingRows`) and interrupts them (`Interrupt`, `BlockingCanceller`);
   - an engine held in files implements the contracts of its family (`src/files.rs`), one per concern and without default behaviour, so that the compiler names each one it forgets: `FileEngine` (its identity, its capabilities, the opening of its main database, the reading of a file), and, on its connection, `BlockingSession` (statements, interruption, progress, transaction state, namespace), `FileDatabases` (state, attaching, listing, detaching and copying its databases), `BlockingCatalog`, `BlockingFiles` (the files of the allowed folders, whose formats its `FilesRules` give: `file_formats`, `database_extensions`) and `BlockingExtensions`; its driver, its session and its catalog reader are those of the family, written once over that trait (`FilesDriver`, `FilesSession`, `src/files/session.rs`), with the local form of its databases and the test without its main database.
4. The values in the neutral forms: `ColumnMeta` and its `TypeFamily` (a new family only as a new variant: the saved tabs keep theirs), the text of a cell decided by the family of its column, never by its value (`src/columns.rs`: bytes always in hexadecimal, `hex`; bits in binary digits at the width of their type, `bits`; checked by `writes_bytes_and_bits_alike` of the contract suite), numbers in plain decimal (`src/number_text.rs`), `StatementOutcome`, the errors of its driver through `DriverError` (`src/failure.rs`: their `FailureCause`, an answer of the engine in an `EngineAnswer` with its position in the statement, its detail and its hint when the engine gives them, an interruption, a file that is not a database), which the trace of the statements (`src/sql_log.rs`) and `ConnectFailure::opening` read for every driver, the catalog in `Namespace`, `NamespaceLevel`, `ObjectKind` and `ObjectSubkind`, at the depths of `Capabilities::object_depths` (the server being 0), an object under its parent (`ObjectInfo::parent`) and marked by the extension that created it (`ObjectInfo::extension`).
5. Its line in the registry `drivers::of` (`src/drivers.rs`). A library long to build goes behind a Cargo feature, on by default, as `duckdb` (`docs/ROADMAP-DUCKDB.md`, decision 4): the engine, its capabilities and its flavors exist without it, its sessions answer `Unsupported`.
6. Its `Fixture` in the contract suite (`tests/integration/contract/<engine>.rs`) and its line of `contract_tests!` (`tests/integration/contract.rs`); a server engine also gets its development servers (`compose.yaml`, `src/test_servers.rs`, section "Development servers"). `cargo test` adds its column to the matrix of the capabilities ([CAPABILITIES.md](CAPABILITIES.md)), committed with it; the ignored test `type_families::` gets its section of the inventory of the types ([TYPE-FAMILIES.md](TYPE-FAMILIES.md)).

Dialect (`crates/dialects`, `crates/splitter`):

7. `Dialect`: its variant, its place in `Dialect::ALL`, and its folder `src/<dialect>/` with its module `src/<dialect>.rs`, which holds its `DialectSpec`, data: `LexicalRules` (comments, `#` and `//` included, nested or not, quotes, strings in dollars, `E` strings, escapes, `DELIMITER`, bodies: those of the triggers of SQLite, `BEGIN ... END;` as `sqlite3_complete` reads them, and the blocks `BEGIN ATOMIC ... END` of the functions and procedures of PostgreSQL, as psql reads them), keyword file, `LIMIT` after `VALUES`, schema of the temporary tables, names whose case counts (`case_sensitive`: the beautifier then changes the keywords alone), clauses that `sqlparser` takes for aliases (`never_aliases`); and its `DialectRules` (`src/rules.rs`), what it does its own way: `sqlparser` dialect, statements Prisme parses itself, tokens rewritten, needs of its statements, the default methods being the shared rules; its `default_options`, the `DialectOptions` of a session that changed none. The splitter and the editor read its lexical rules, without code of their own. A session reads its texts as a `SessionDialect`, its dialect with the `DialectOptions` read on the source: under `ANSI_QUOTES`, double quotes delimit names, and under `NO_BACKSLASH_ESCAPES` the backslash escapes nothing, without it the backslash escapes in every string, even in a dialect whose default has no escape (PostgreSQL under `standard_conforming_strings = off`), in the parser (`src/mysql/parser.rs`), in the splitter and in the editor's highlighting, for the classification, the default limit and the syntax errors of the editor.
8. Its keyword file (`keywords/<dialect>.yaml`), with a test against the list of the engine when it gives one (`sqlite_keywords_are_those_of_the_library`; `keywords_are_those_of_the_library` of `crates/connectors/src/duckdb/library.rs`, beside the tests of its other lists).
9. Its rules in the default limit (`src/limit.rs`), the classification (`src/classify.rs`: its writes, its session settings, `ends_transaction`) and the verbs (`src/verb.rs`), each with its tests. A kind of write of its own is a variant of `WriteKind`. Each statement it puts under a switch has its entry in `write_kinds.yaml` (its query, its dialects, its switches), checked against the classification by `catalog_matches_the_classification` (`src/write_kinds.rs`): the switches its connector declares (`Capabilities::write_kinds`) and the tooltips of the settings are drawn from it.
10. The parsing of its statements, with those `sqlparser` misses, in its `DialectRules::parse_statement`; a statement of its own is a variant of `Parsed` (`src/parse.rs`).

Internal database (`crates/server/migrations/`):

11. A migration that inserts its rows into `engines` and `flavors`, and its kinds of write into `write_kinds`. A new family of settings gets its row in `setting_families`, its table `connection_<family>` (each column with its comment, its length and its `CHECK`), its variant of `Settings` (`crates/connectors/src/api.rs`) and its reading and writing in `crates/server/src/connections/` (`model.rs`, `validate.rs`, `storage.rs`, `targets.rs`).

Interface (`web/`), where the compiler names each missing entry (`Record<Flavor, …>`, `Record<Engine, …>`):

12. `FLAVORS` (`src/api/flavors.ts`): name, driver, tokens of the editor, syntax of the CTE; `FALLBACK_DIALECTS` (`src/components/editor/SqlEditor.vue`), `CTE_HINTS` (`src/components/result/ResultView.vue`), the operations on an index (`src/components/navigator/indexOperations.ts`).
13. `ENGINE_FAMILIES` (`src/components/connections/connectionForm.ts`) and `ENGINE_TYPES` (`src/components/connections/sourceTypes.ts`): its family of settings and its kind of source, ready to create; a new family gets its form (`ConnectionForm<Family>.vue`) and its check.
14. Its badge: two colors of the theme (`--badge-<flavor>`, `--badge-<flavor>-bg`, `src/assets/main.css`) and its rule in `ConnectionFlavorBadge.vue`, which `ConnectionFlavorBadge.spec.ts` checks for each flavor of `FLAVORS`; seen on screen in both modes.
15. Its kinds of write in `WRITE_KIND_STATEMENTS`, `WRITE_KIND_GROUPS` and, when needed, `WRITE_KIND_REMARKS` (`src/api/writeKinds.ts`): what the statements of a switch do not tell of it, its scope or its limits; the statements themselves come from `crates/dialects/write_kinds.yaml` (`GET /api/write-kinds`).
16. A component tests a capability, never a flavor: a behaviour of the engine missing from `Capabilities` becomes a field of it.

Documentation:

17. A section of this guide on the specifics of the engine, as "SQLite engine" and "DuckDB engine"; `docs/ROADMAP-V1.md` (sections 2.4, 2.5, 2.10, 3.2 for its crate), `README.md` (connections, navigator, writes, transactions), `docs/SQL-COMPARISON.md`.

## Adding a protocol

A protocol is a way to reach a database held in files (`crates/connectors/src/location.rs`): `file`, `http`, `https` and `memory` today.

1. `Scheme`: its variant, its key, its place in `Scheme::ALL`; its key leaves `KNOWN_SCHEMES` (the protocols known but not served, refused by a message that names them), and `Location::parse` reads its address.
2. A provider (`src/location/<protocol>.rs`) that implements `LocationProvider`: its capabilities (writable, creatable, read where it is), the state of a location (`probe`: exists, size, date, version tag, read-only), the creation of an empty database when it can (`create`), and the local form an engine opens (`materialize`): a path, a copy in the cache of the data folder, revalidated as the web copies are, or a database in memory.
3. Its line in the registry `locations::of`.
4. A migration that inserts it into `schemes`. A protocol that needs secrets (`s3`, `sftp`) gets a table of them per location, encrypted as the passwords (`crates/server/src/secrets.rs`), never in clear nor in the logs.
5. Tests of the provider, on a local server of the tests when the protocol is remote (`axum` serves the web files of the tests of `prisme-connectors`: `ETag`, redirects, missing file).
6. Interface: its pill shows as it is (`ConnectionSchemeBadge.vue`), read from the typing by `schemeOf` (`src/components/connections/connectionForm.ts`); **Nouveau fichier** stays reserved to a creatable protocol.
7. Documentation: the table of the locations of "SQLite engine", `README.md`, `docs/DEPENDENCIES.md` (for a crate).

## Testing the API by hand

Start Prisme on a throwaway data folder, to delete to start from scratch:

```
cargo run -- --data-dir ./tmp
```

Then, in a second PowerShell terminal:

```powershell
$api = "http://127.0.0.1:10000/api"

# Is the server up?
Invoke-RestMethod "$api/health"

# Save a connection: the common settings, then those of its family ("server": host, port, account)
$connection = @{
    name = "local"; engine = "mysql"
    settings = @{
        family = "server"; host = "127.0.0.1"; port = 3322
        username = "root"; password = ""; database_name = ""
    }
} | ConvertTo-Json
Invoke-RestMethod "$api/connections" -Method Post -ContentType "application/json" -Body $connection

# Save a source held in files ("files": the main database first, then those attached to it;
# a location is an absolute path, a URL or ":memory:", "create" makes an empty database, in a file that must not exist)
$files = @{
    name = "local files"; engine = "sqlite"
    settings = @{
        family = "files"
        databases = @(
            @{ schema = "main"; location = "D:\data\main.db"; create = $true },
            @{ schema = "scratch"; location = ":memory:" }
        )
    }
} | ConvertTo-Json -Depth 4
Invoke-RestMethod "$api/connections" -Method Post -ContentType "application/json" -Body $files

# List the connections (the password never appears)
Invoke-RestMethod "$api/connections"

# Connect: returns the flavor (mysql, mariadb, sqlite or duckdb) and the version
Invoke-RestMethod "$api/connections/1/probe" -Method Post

# Settings: read, then change (row limit 1000, 2000, 5000, 10000 or 50000; retentions 1 to 3650 days; indentation 1 to 8 spaces; largest text of an editor 1 to 50 MB; longest GROUP_CONCAT 100 to 1048576 bytes; delay of the Pivoteur 200 to 60000 milliseconds)
Invoke-RestMethod "$api/settings"
Invoke-RestMethod "$api/settings" -Method Put -ContentType "application/json" -Body '{"row_limit": 5000, "read_only_session": false, "allowed_writes": ["insert", "update"], "qualified_names": ["drop_table", "truncate_table"], "history_retention_days": 30, "debug_retention_days": 30, "closed_editors_retention_days": 1, "indent_size": 4, "editor_save_ms": 1000, "editor_max_megabytes": 10, "concat_max_bytes": 1000, "pivot_refresh_ms": 1000, "remote_connect_timeout_seconds": 10, "remote_download_timeout_minutes": 5, "remote_max_mebibytes": 1024, "remote_cache_days": 30, "time_zone": "", "zoned_text": "session"}'
```

On error (status 4xx or 5xx), PowerShell raises an exception, and the JSON body holds Prisme's message in English and its detail: `{"error": "...", "detail": {"code": "...", ...}}`. The interface writes its own message from the detail (`web/src/api/messages.ts`); the texts written outside Prisme (the target server's answer, the driver's message) stay in their own fields, quoted as they are.

| Route | Role | Errors |
|---|---|---|
| `GET /api/health` | Answers `ok`. | — |
| `GET /api/version` | Version of the executable: `{"version": "0.2.0"}`. The interface shows it next to the name. | — |
| `GET /api/engines` | Engines of Prisme, each with its flavors and its capabilities (`EngineInfo`): the field of the SQL run at connection states the settings of the session its engine allows (`session_settings`, the pragmas of the connection for SQLite). | — |
| `GET /api/write-kinds` | Statements under each switch of the writes (`WriteKindStatement`), from `crates/dialects/write_kinds.yaml`: the switches each one needs and the flavors that have it. The tooltip of each switch in the settings lists them, with the engines it concerns. | — |
| `GET /api/connections` | Lists the connections, without passwords: `engine`, `capabilities` (those of the driver of the engine, known without connecting), `settings` tagged by their family (`"family": "server"`, `"family": "files"` with the `databases`, each a `schema` and a `location` `{scheme, address}`), and `probe`, the last successful connection (`flavor`, `version`, `connected_at`), `null` if none. | — |
| `POST /api/connections` | Saves a connection (`name`, `engine`, `settings` of the family of the engine, `init_sql`...), returns `{"id": ...}` (201). A database held in files with `"create": true` is created first by the driver of its engine, and removed again if the connection is not saved. | 400 invalid input, settings of another family, database refused (`main_database_first`, `too_many_databases`, `duplicate_alias`, `reserved_alias`, `location`: location not understood, file that exists already...), 409 name already taken |
| `POST /api/connections/url` | Fields of a connection URL pasted into the form (`{"url": "postgresql://app@db.example/shop?sslmode=require"}`, `crates/server/src/connection_urls.rs`): `ConnectionUrlFields`, the engine of its scheme (`postgresql://`, `mysql://`, `mariadb://`, `clickhouse://`, `ServerRules::url_schemes`), its host, its port or that of the engine for its TLS mode, its account, its password and its database decoded, its TLS mode (`sslmode` of PostgreSQL, `ssl-mode` of MySQL, `secure` or `s` of ClickHouse), and in `ignored` the names of the parameters the settings cannot hold, without their value. Nothing is saved. | 400 text that is no URL (`unreadable_connection_url`), scheme of no engine of servers (`unknown_url_scheme`) |
| `POST /api/connections/{id}/copies` | Saves a copy of the connection with the settings received, returns `{"id": ...}` (201). An empty password takes that of the copied connection. | 400 invalid input, 404 unknown connection or of another engine, 409 name already taken |
| `POST /api/connections/{id}/imports` | Imports a remote database of the connection into a local file (`{"alias": "web", "path": "D:\data\v.db"}`): downloads it within the limits of the preferences, through the cache of the copies, into the file, which must not exist yet, then makes that file its location; returns the connection changed (`ConnectionSummary`). Its sessions close. | 400 database not remote (`not_remote`), location refused (`location`: relative path, file that exists already, file too large, unreachable), 404 connection or alias unknown |
| `PUT /api/connections/{id}` | Changes the connection (204). An empty password keeps the saved one; the engine of a saved connection does not change. | 400 invalid input, 404 unknown connection or of another engine, 409 name already taken |
| `DELETE /api/connections/{id}` | Deletes the connection, with its settings and its last connection (204). | 404 unknown connection |
| `POST /api/connections/{id}/probe` | Connects, returns the identity of the source (`SourceInfo`: flavor, version, modes of the session, capabilities; for a source held in files, the state of each database in `databases`, the main one included, even when it cannot be opened). | 404 unknown connection, 502 server unreachable or access denied, 504 no answer within 10 s |
| `GET /api/connections/{id}/namespaces` | Namespaces of the source alone, without their objects, on a connection opened for the time of the read (`NamespaceList`, `crates/server/src/navigator.rs`): `{"source": {...}, "namespaces": [{"namespace": ["shop"], "system": false, "comment": ""}]}`, the identity of the source as for `probe`, remembered on the connection. Read by the menu "Nouveau ▸ Éditeur" to open an editor on one of them. `?database=` reads another database of the server than that of the settings, as the catalog does (`GET /api/connections/{id}/catalog?database=`): PostgreSQL binds the database to its connection. | 404 unknown connection; 502 / 504 as for `probe` |
| `GET /api/connections/{id}/files` | Root of the files of the navigator (`?editor=` as the catalog, `crates/server/src/navigator/folder_files.rs`): `{"folders": ["D:\data"], "missing_extensions": [{"format": "excel", "extension": "excel"}]}`, the allowed folders of the connection, `null` with the switch **Dossiers autorisés** off or for an engine of servers, and the extensions its engine lacks to read some formats, read by a session. | 404 unknown connection, 502 / 504 source unreachable |
| `GET /api/connections/{id}/files/folder?path=` | Entries of an allowed folder, without opening a session: its subfolders (`{"kind": "folder", "name", "path"}`), then the files its engine reads (`{"kind": "file", "name", "path", "size", "format"}`, `format` by the extension: `parquet`, `csv`, `json`, `excel`, `database`), each group by name. A link is listed neither as a folder nor as a file. | 400 path outside the allowed folders (or switch off), folder unreadable; 404 unknown connection |
| `GET /api/connections/{id}/files/columns?path=` | Columns of a file of an allowed folder (`ColumnInfo`), read by its engine: `DESCRIBE` on DuckDB, the header of the CSV file on SQLite, all `TEXT`. | 400 path outside the allowed folders, file the engine does not read as a table (a database); 502 file unreadable |
| `GET /api/connections/{id}/extensions` | Extensions of the engine of the connection (`ExtensionsList`): whether its statements are restricted to its allowed folders, then every extension (`ExtensionInfo`), those installed first: each with its state (`loaded`, `installed`, `available`), whether it is built in, its version and its description; on DuckDB, `duckdb_extensions()`, or the list a restricted instance kept before its restriction. `?editor=` as the catalog. | 404 engine without extensions |
| `GET /api/settings` | Settings: `{"row_limit": 1000, "row_limit_choices": [...], "read_only_session": true, "allowed_writes": [], "qualified_names": ["drop_table", "drop_index", "drop_view", "drop_function", "drop_procedure", "drop_event", "truncate_table"], "history_retention_days": 30, "debug_retention_days": 30, "closed_editors_retention_days": 1, "indent_size": 4, "editor_save_ms": 1000, "editor_max_megabytes": 10, "concat_max_bytes": 1000, "pivot_refresh_ms": 1000, "remote_connect_timeout_seconds": 10, "remote_download_timeout_minutes": 5, "remote_max_mebibytes": 1024, "remote_cache_days": 30, "time_zone": "", "zoned_text": "session"}`. `time_zone`: the time zone of the sessions of DuckDB, an IANA name, empty for that of the system; `zoned_text`: a timestamp with time zone written in that time zone (`session`) or in UTC (`utc`). `qualified_names`: the kinds of statement that must name the database of their object (`drop_table`, `truncate_table`...), all by default. `allowed_writes`: the kinds of write allowed (`insert`, `create_table`...), in the order of `WriteKind::ALL`. | — |
| `PUT /api/settings` | Changes the default limit, the read-only sessions, the allowed writes, the retention of the console (1 to 3,650 days), the indentation of the SQL editor (1 to 8 spaces), the largest text of an editor that is saved (`editor_max_megabytes`, 1 to 50 MB), the longest text of a `GROUP_CONCAT` of the Pivoteur (100 to 1,048,576 bytes) the shortest delay between two computations of the Pivoteur during the reception of the rows (200 to 60,000 milliseconds), and the reading of the remote databases (`http`, `https`): wait for the connection to the web server (1 to 300 seconds), for a whole download (1 to 1,440 minutes), largest file downloaded (1 to 102,400 MiB), days after which a copy no session opened leaves the cache (1 to 3,650); returns the updated settings. | 400 limit not among the choices, retention, indentation, longest text, delay or preference of the remote databases out of bounds; 422 unknown kind of write |
| `GET /api/profile` | Profile: `{"email": "...", "first_name": "", "last_name": ""}`. | — |
| `PUT /api/profile` | Changes the names (trimmed, 100 characters at most), returns the profile. | 400 name too long |
| `GET /api/console/history` | Page of the history of the queries, in chronological order: `?before=` (id of the oldest query already read), `?limit=` (500 by default, 2,000 at most), `?action=` (an action kept, the key repeated for several: `?action=run&action=run_all`; all when absent), `?editor=` (the queries of an editor, `editor_id`: those of its session, of its object navigator and of its exports; 0 for those sent outside an editor, a connection test; all when absent). | 400 unknown action |
| `DELETE /api/console/history` | Clears the history of the user, that of an editor with `?editor=` (204). | — |
| `GET /api/console/debug` | Page of the debug log (lines of the server's log, notifications of the interface): `?before=` and `?limit=` as for the history, `?level=` and `?source=` (a level or a source kept, the key repeated for several: `?level=error&level=warn&source=interface`; all when absent), `?editor=` as for the history (the lines written under the session of an editor). | 400 unknown level or source |
| `DELETE /api/console/debug` | Clears the debug log, the lines of an editor with `?editor=` (204). | — |
| `POST /api/console/notifications` | Adds a notification of the interface to the debug log: `{"level": "info", "message": "...", "editor_id": 3}`, `editor_id` the editor on screen, whose console shows it (optional) (204). | 400 invalid level |
| `GET /api/console/stream` | Server-sent events: `history` with each new query, `debug` with each new line of the debug log, `history-cleared` / `debug-cleared` when a list is cleared (`{"editor_id": 3}`, `null` when all of it), `lagged` when events were dropped for a slow client. | — |
| `POST /api/exports` | Starts the export of a full result to a CSV file for Excel in French: `{"connection_id": 1, "namespace": ["shop"], "sql": "SELECT ...", "columns": [2, 0, 1], "name": "ventes 20261029-101500.csv", "expected_rows": 1000, "editor_id": 3}`, `editor_id` the editor whose console receives the queries of the export (optional). The query is run as it is written, without the limit of Prisme, on a connection of its own, read-only. `columns`: index of each exported column in the result, in the displayed order (empty: all, in order); `namespace` (the path of the namespace to open on, from the outermost level to the innermost one) and `expected_rows` are optional. Returns the export (202), whose rows are written to `<data-dir>/exports/<id>-<instant in ms>.csv`. | 400 name empty or over 200 characters, query not a read, several queries, query not parsed; 404 unknown connection; 502 / 504 as for `probe` |
| `GET /api/exports` | Exports of the user, the most recent first, with their state (`running`, `ready`, `failed`, `cancelled`, `interrupted` by a stop of Prisme), their rows and bytes written (for an ended export, the size of its file), how far the query of a running export has gone as its engine tells it (`engine_progress`, as the `progress` messages of a session, `null` otherwise) and `file_missing` when their file left the folder; `orphans` (number and size of the files of Prisme in the folder that no export references). | — |
| `GET /api/exports/stream` | Server-sent events: `export` with `{"type": "changed", "export": {...}}` when an export starts, progresses (every half second at most, its rows or the share told by its engine) or ends, `{"type": "removed", "id": 1}` when it is removed; `lagged` when events were dropped for a slow client. | — |
| `GET /api/exports/{id}/file` | File of the export, with its length and the name to save it under (`Content-Disposition`). | 404 unknown export, 410 file gone from the folder |
| `POST /api/exports/{id}/cancel` | Stops a running export: its connection is closed on the server (`KILL CONNECTION`), which stops its query; its partial file stays (204). Nothing changes for an ended export. | 404 unknown export |
| `DELETE /api/exports/{id}` | Removes the export and deletes its file, complete or partial, after stopping it if it runs (204). A file already gone does not prevent removal. | 404 unknown export, 409 file not deleted (opened in another program) |
| `DELETE /api/exports/orphans` | Deletes the files of Prisme in the exports folder that no export references (204). The other files of the folder stay. | 409 file not deleted |

### Running queries over WebSocket

Queries go through a WebSocket, one session per saved connection: `ws://127.0.0.1:10000/api/connections/{id}/query`. The simplest way to try it is `wscat`, through Node.js:

```
npx wscat -c ws://127.0.0.1:10000/api/connections/1/query
```

A message of the client holds 64 MB at most (`query_session::MESSAGE_MAX_BYTES`), frames included: a browser sends a message in a single frame, and `tungstenite` limits a frame to 16,777,216 bytes by default, which closed the session (code 1006) on the run of a text of more than 16.8 MB (measured 2026-12-11). Above 64 MB, the server closes the session; the page refuses such a run request before sending it ("Texte trop volumineux pour être exécuté"). The largest text of an editor that is saved (`editor_max_megabytes`, 50 MB at most) stays below, with room for its escaping in JSON.

**Size of the text of an editor.** `PUT /api/editors/{id}` refuses a text larger than the setting of the user (`editor_max_megabytes`, 10 MB by default, counted in bytes of UTF-8, a megabyte being 10^6 bytes) with `editor_text_too_large` (400), which tells the size received and the limit. The route takes a body up to twice the largest setting plus 1 MB (`UPDATE_BODY_MAX_BYTES`, 101 MB), as the JSON escapes double a text of quotes; the default limit of axum (2,097,152 bytes of body) refused a text of about 1.9 MB (measured 2026-12-11). A refused save shows in the state of the synchronisation, its cause under it, and as an error toast, which the debug log of the console keeps, once per series of failures with the same cause. A save made as the page is hidden or closed (`keepalive`) goes as an ordinary request above 65,536 bytes, which browsers refuse to keep alive (`KEEPALIVE_MAX_BYTES`).

Prisme answers `{"type":"ready",...}` once connected to the target server. Then each line typed is a JSON message:

- `run` runs `sql`, one or more queries. With `cursor` (a position in the text), only the query under the cursor runs. Without it, the queries touched by the passages of `selection` (`start` and `end` positions, `end` excluded) run in parallel; without either, all of them. With `exact` set to `true`, only the selected text runs: of each query the passages touch, the part inside them; without a selection, nothing runs. `row_limit` overrides the default limit for this run. In the session of an editor, `tab` refreshes a saved result tab: `sql` is its query, run alone, and the tab is kept; only a complete result replaces the saved one. A refresh runs only a read that gives one result (`prisme_dialects::refresh`): a write, a setting of the session, a control of the transaction, or a statement that runs others (a compound statement, `EXECUTE IMMEDIATE`, the `EXECUTE` of a statement prepared) is refused (`refresh_refused`). The rule reads the text alone, so the server tells it before the run: each query of `batch` carries its `refresh_refusal` (`write`, `session`, `block`), absent when the refresh is allowed, the tab of a further result taking that of its statement; a saved tab (`GET /api/editors/{id}/results`) carries it too, its text read in the dialect of the flavor last detected on the connection of the editor.
- `cancel` stops every running query; `cancel_query` stops one, given its number in the batch.

```
{"type": "run", "sql": "SELECT * FROM information_schema.COLUMNS", "cursor": 0}
{"type": "run", "sql": "SELECT * FROM information_schema.COLUMNS", "cursor": 0, "row_limit": 2000}
{"type": "run", "sql": "SELECT 1; SELECT 2"}
{"type": "run", "sql": "SELECT 1; SELECT 2; SELECT 3", "selection": [{"start": 11, "end": 18}]}
{"type": "run", "sql": "SELECT 1 FROM DUAL WHERE 1 = 0", "selection": [{"start": 0, "end": 18}], "exact": true}
{"type": "cancel"}
{"type": "cancel_query", "query": 1}
{"type": "backup", "alias": "main", "location": "D:\\data\\copy.db"}
```

`backup` copies a database of the session (a database in memory, from the navigator) into a new file, which must not exist: `backed_up` tells the copy, a session `error` its failure. A read-only session copies too: the copy writes no database of the session.

`attach` (`{"type": "attach", "alias": "other", "location": "D:\\data\\other.db"}`, the location an absolute path, a URL or `:memory:`) and `detach` (`{"type": "detach", "alias": "other"}`) attach a database to the session and detach it, from the navigator: no switch applies, unlike an `ATTACH` written in SQL. With `"save": true`, `attach` also adds the database after those of the connection ("Dans la connexion"), without closing the session; a database the connection cannot take (alias already there, as its engine compares them, too many databases) is refused and detached again from the session. `databases` answers them, a session `error` tells a database refused (alias taken by the engine, `FilesRules`; location not understood) or that cannot be opened.

Prisme first announces the queries of the batch (`batch`, each one numbered), then, for each query, messages carrying its number (`query`), in this order:

1. `started`: the query starts (in parallel, it may wait for its turn).
2. `columns`: column names and types, columns right-aligned by the grid (numbers, dates and times), the text actually run, how the limit was handled (`added` if Prisme added `LIMIT N + 1`, `user_limit` if the query had one, `not_applicable` for `SHOW` or `EXPLAIN`, `unparsed` for a query Prisme could not parse and `capped` for one that takes no `LIMIT`, such as a `VALUES` of SQLite: for both, the server stops reading after `N + 1` rows), the maximum row count (`expected_rows`, `null` if unknown), the execution time measured by the server (`execution_us`, in microseconds) and the end of the execution (`executed_at`, in milliseconds since the Unix epoch).
3. `rows`: the rows, each cell as text or `null`, in batches that follow their arrival (`RowBatches`, `crates/server/src/query_session/execution.rs`). A batch leaves as soon as the target server pauses (the next row has not arrived yet), once it weighs 1 MB, or once its first row has waited 20 ms (first batch of the result) or 100 ms (the next ones). A slow result thus shows as it arrives, a fast one in regular messages, and heavy rows in messages of 1 MB at most; a row heavier than that leaves alone.
4. `done`: row count, `truncated` (rows beyond the limit were dropped), the verb of the statement (`verb`: `insert`, `update`, `delete`, `schema`..., from its AST, `crates/dialects/src/verb.rs`), what its engine reported (`outcome`: the neutral form of `crates/connectors/src/outcome.rs`, filled by the connector, each field absent when the engine does not report it), duration.

From its start to the end of its rows, a query of an engine that tells how far it has gone (`execution_progress`: DuckDB, its share; MySQL, its stage; MariaDB, its stage and the share of some statements, read through a second connection of the account, `crates/connectors/src/mysql/progress.rs`; PostgreSQL, the phase and the share of the phase of the commands that have a view of their progress, else what the statement waits for, `crates/connectors/src/postgresql/progress.rs`) gets `progress` messages among these ones: `progress` holds the share done (`fraction`, from 0 to 1) and the stage named by the engine (`stage`), each `null` when the engine does not tell it. The server reads it every 500 ms (`PROGRESS_INTERVAL`, `crates/server/src/progress.rs`, the rhythm of the exports too) and sends it only when it changes; a reading without a share keeps the last share told at the same stage, as an engine may tell it only part of the time (MariaDB) and a progress bar does not go back; a share of another stage tells nothing of this one (PostgreSQL). A `progress` that arrives after the end of its query is late, and tells nothing more.

A statement that gives several results (`CALL` of a procedure, compound statement of MariaDB, `BEGIN NOT ATOMIC ... END`) sends the messages of its first result under its number; after its `done`, each further result becomes a query of the batch of its own, announced by `next_result` (`statement`: the number of the statement; `query`: its own number, after those of the batch; `tab` and `ordinal`: its tab, created by the recorder after the tabs open, as in `batch`), followed by its `started`, `columns`, `rows` and `done`. The query of a statement that fails after its first results gets its own result, with the `error`. Stopping one of these results stops the statement. A result truncated by the limit ends the reading of the statement.

On failure or cancellation, an `error` message replaces the rest of that query, and the session goes on. `batch_done` ends the batch. In parallel, messages of different queries interleave.

An `ATTACH` written in SQL names its file within the restrictions of "SQLite databases in memory"; a path alone on a main database in memory gets `attach_path_in_memory`, with the URI to write. A session of a source held in files tells its databases in `databases` right after `ready`, and again after a batch that attached or detached one (`ATTACH`, `DETACH` of SQLite) and changed them, before `batch_done`: the databases of the session's connection, the main one first, each with its `alias` and its `location` (`null` for a database private to the connection, as an `ATTACH ':memory:'`). The page then reads the catalog of the navigator again (not after the first one, which follows the opening), and the navigator shows where each database lies. The parallel queries, the navigator and the exports of the editor open their connections on these databases; a database private to the connection runs the batches in sequence on it.

The session of an editor (`ws://127.0.0.1:10000/api/editors/{id}/session`) outlives its WebSocket, and saves its results in chunks of rows. A WebSocket that reattaches to it receives `ready`, `databases` for a source held in files, then `resume`: the last batch where it stands, each query with the number of rows it received so far (`resumed_rows`). These rows follow in `resumed_rows` messages, a saved chunk each, then the next messages of the batch.

On opening, the page reads the list of the saved tabs (`GET /api/editors/{id}/results`) and shows them at once, then opens the WebSocket without waiting for their rows. These are read in the background, a chunk at a time (`GET /api/results/{id}/chunks/{position}`), the tab shown first, and go through the same grouping as the messages of the WebSocket (`saved_rows`, `web/src/api/querySession.ts`): an ended query counts as running until its last row (`awaitedRows`), as after `resume`, so that the grid and the Pivoteur follow them. A tab taken back by `resume` is no longer read from its chunks: its rows come by `resumed_rows`.

Reads always pass: `SELECT`, `SHOW`, `DESCRIBE`, `EXPLAIN`, `USE`, and the pragmas of SQLite that read. A write passes when the settings of the user allow each of its switches, and the session is not read-only (`docs/ROADMAP-V1.md`, section 2.4); otherwise, like a query Prisme cannot analyse, it gets an `error` that names the switches missing, and does not run.

### Database servers

The development servers serve here too (see "Development servers"): the connection above goes to the latest MariaDB LTS, port `3322`; the latest MySQL LTS answers on port `3312`, also as `root` without a password.

To look at the internal database, open `./tmp/prisme.db` with any SQLite client (DBeaver, DB Browser for SQLite, `sqlite3`). The `password_secret` column of `connection_servers` only holds encrypted bytes.

## SQL keywords

Syntax highlighting and the beautifier share the keywords of each dialect, one file per dialect, edited directly: `crates/dialects/keywords/mysql.yaml`, `mariadb.yaml`, `sqlite.yaml`, `duckdb.yaml`, `clickhouse.yaml` (the words of `system.keywords` from ClickHouse 25.3 to 26.12) and `postgresql.yaml` (the keywords of `pg_get_keywords()` from PostgreSQL 12 to 19, with the version that adds or drops each, and the types of `pg_catalog`; a test checks it, version by version, against the lists of the servers kept in `tests/fixtures/postgresql/keywords.tsv`, as another checks `sqlite.yaml` against the library). They list reserved words, non-reserved keywords, types and values, with, when needed, the version a word appeared in (`since`). The editor only highlights the words of the server's version. The beautifier rules are described in section 2.9 of [ROADMAP-V1.md](ROADMAP-V1.md). A non-reserved word added there (`COMMENT`) goes to capitals in the word-by-word reading of the beautifier, unless it is also the name of a table or a column of the catalog.

## Continuous integration and releases

GitHub Actions (`.github/workflows/ci.yaml`) checks every push to `master` and every pull request, in a few minutes once its cache holds the build of DuckDB (a change of `Cargo.lock` builds it again):

- interface: formatting, lint, types and tests;
- backend: formatting, `clippy` with and without the feature `duckdb` (`--no-default-features`), and all tests, those on the development servers included, started by Docker Compose on the runner.

A change that only touches documentation (`*.md`, `docs/`, `.claude/`, `LICENSE`) runs nothing, nor does the push of a version: its preparation commit carries `[skip ci]`, as the release runs the same checks on that commit. The Windows, Linux and macOS executables are only built for a release, or when the workflow is run by hand ("Actions" tab, "CI", "Run workflow"): they are then downloadable from the run's artifacts (GitHub sign-in required, kept 90 days).

A version is published through a GitHub release, whose changelog is written by hand (full process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"). The versions in `Cargo.toml` and `web/package.json` must already match the tag, and the target commit must be on GitHub:

```
git tag --annotate v0.1.0 --message "Prisme v0.1.0" origin/master
git push origin v0.1.0
gh release create v0.1.0 --verify-tag --title v0.1.0 --notes-file changelog.md
```

The published release runs the CI on that commit. It checks the versions, then attaches `prisme-v0.1.0-windows-x86_64.exe`, `prisme-v0.1.0-linux-x86_64` and `prisme-v0.1.0-macos-universal` to the release, about ten minutes after publication. Past changelogs are in [CHANGELOG.md](CHANGELOG.md).

## Held-back dependencies

Before each release, the dependencies go to their latest version, major versions included (process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"). A dependency whose upgrade breaks the checks and cannot be fixed simply goes back to its previous version, and is listed here, so that the next release does not try the same version again: it is only tried again once a newer version is out, or once the cause is gone.

| Dependency | Version kept | Version tried | Cause | Date |
|---|---|---|---|---|
| `typescript` | 6.0 | 7.1.2 | TypeScript 7, rewritten in Go, no longer provides the JavaScript API of the compiler. `vue-tsc` crashes on start (`ERR_PACKAGE_PATH_NOT_EXPORTED: ./lib/tsc`), its support comes with Vue Language Tools v4 ([language-tools #5381](https://github.com/vuejs/language-tools/issues/5381)). `typescript-eslint` requires TypeScript `>=4.8.4 <6.1.0` ([typescript-eslint #12518](https://github.com/typescript-eslint/typescript-eslint/issues/12518)). First tried with 7.0.2 on 2026-10-20; 7.1.2 tried again on 2026-12-18, with the same failures. On 2026-12-22, `vue-tsc` 3.4.4, its latest version, is still of the v3 line, and `typescript-eslint` 8.77.0, its latest version, still requires `<6.1.0`. | 2026-12-22 |
| `rusqlite` | 0.43.0 | 0.44.0 | `rusqlite_migration` 2.9.0, its latest version, requires `rusqlite` `^0.43.0`: the two versions of `rusqlite` would take two `libsqlite3-sys` (0.40 and 0.41), which both link the native library `sqlite3`, and Cargo refuses two packages linking the same library. To try again once `rusqlite_migration` accepts 0.44: 2.9.0 is still its latest version on 2026-12-18. | 2026-12-13 |

The versions fixed on purpose, for another reason than a failed upgrade, are in `docs/DEPENDENCIES.md`, section "Pinned versions".

## Known advisories

Security advisories reported by `npm audit` that no update can fix, as no patched version exists, or none fits the packages that require it. Before each release, they are checked again (process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"): an entry is removed once a patched version is installed; an advisory missing from this table is new, and is reported before the release.

An entry gives the package and its version, the advisory, the path of the dependency, the exposure of Prisme and the date.

| Package | Advisory | Path | Exposure | Date |
|---|---|---|---|---|
| `minimatch` 10.2.6 | [GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249) (moderate): denial of service through the amplification of glob parts. Patched in 11.0.1, a major version that its dependents do not accept. [GHSA-c859-jr93-m5j4](https://github.com/advisories/GHSA-c859-jr93-m5j4) (moderate, 2026-12-06): the output of `minimatch.escape()` matches more or less than the literal text. Patched in 11.0.8. | `editorconfig` 3.0.2 and `glob` 13.0.7, through `js-beautify` 2.0.3 and `@vue/test-utils` 2.6.0, their latest versions. Both require `^10`. `editorconfig` 4.0.3 takes the patched `~11.0.10`, but `js-beautify` 2.0.3 requires `editorconfig` `^3.0.2`. `eslint` 10.16.0 and `@eslint/config-array` 0.23.7 have taken the patched 11.0.8 since 2026-11-16, `@typescript-eslint/typescript-estree` 8.74.0 (through `typescript-eslint` and `@vitest/eslint-plugin`) since 2026-11-20. `minimatch` 9.0.9 too, a copy of its own of `@intlify/eslint-plugin-vue-i18n` 4.5.1 (its latest version), through its own `glob` 10.5.0 (2026-12-20). | Development tools only, on the patterns of the repository's own configuration. Nothing reaches the executable: `npm audit --omit=dev` finds no vulnerability. | 2026-11-02 |
| `glob` 13.0.7 and 10.5.0 | [GHSA-qxr8-q827-836c](https://github.com/advisories/GHSA-qxr8-q827-836c) (moderate): the `ignore` patterns lack the limit of brace expansion of the patterns. Patched in 14.0.6, a major version that its dependents do not accept; 13.0.7 is the latest of the 13 line. [GHSA-3g3m-2fjr-6pw4](https://github.com/advisories/GHSA-3g3m-2fjr-6pw4) (moderate, 2026-12-22), on 10.5.0 only: an aborted search goes on reading the file system. Patched in 13.0.7. | `js-beautify` 2.0.3, through `@vue/test-utils` 2.6.0, their latest versions; `js-beautify` requires `^13.0.6`. `glob` 10.5.0, a copy of its own of `@intlify/eslint-plugin-vue-i18n` 4.5.1 (its latest version), which requires `^10.3.3` (2026-12-20). | Development tools only: `js-beautify` formats the HTML that `wrapper.html()` returns in the page tests. Nothing reaches the executable: `npm audit --omit=dev` finds no vulnerability. | 2026-12-06 |
| `parse5` 7.3.0 | [GHSA-wp8c-jm64-5g84](https://github.com/advisories/GHSA-wp8c-jm64-5g84) (high): denial of service through the incorrect pairing of low surrogates. Patched in 8.1.1, a major version that its dependent does not accept. | `@intlify/eslint-plugin-vue-i18n` 4.5.1 (its latest version), which requires `^7.1.2`. The other copies of `parse5`, through `jsdom`, are 8.1.1. | Development tools only: the lint of the repository's own files. Nothing reaches the executable: `npm audit --omit=dev` finds no vulnerability. | 2026-12-22 |

## Workarounds

Code of Prisme that makes up for a bug or a missing capability of a dependency. In the code, each one carries a comment that starts with "Workaround" and refers to this section. Before each release, after the update of the dependencies, each entry is checked again against the updated version of its dependency (for a bug, the reproduction of its ticket draft): once the dependency fixes the bug or offers the capability, the workaround is removed from the code, with its entry and its draft, under all the checks (process in [CLAUDE.md](../CLAUDE.md), section "Publishing a version"). The drafts of the upstream tickets are in `docs/upstream/`.

The APIs that only take pixels are workarounds too, listed apart, with their theme variables: see "Lengths in pixels".

| Dependency | Nature | Limitation | Workaround | Removable when | Upstream | Date |
|---|---|---|---|---|---|---|
| `sqlparser` 0.64.0 | Bug | `ALTER TABLE t DROP INDEX IF EXISTS i` (MariaDB) is read as the index `IF`, then fails on `EXISTS`; `DROP KEY i` fails too. | `crates/dialects/src/parse.rs`: after the failure, `mysql/statements.rs` parses the `ALTER TABLE` itself. | `sqlparser` parses `IF EXISTS` and `DROP KEY` there. | Ticket drafted, not posted yet: [sqlparser-alter-table-drop-index-if-exists.md](upstream/sqlparser-alter-table-drop-index-if-exists.md). | 2026-10-25 |
| `sqlparser` 0.64.0 | Bug | `SET GLOBAL TRANSACTION ...` and `SET SESSION TRANSACTION ...` give the tree of `SET TRANSACTION ...`: the scope is dropped, so a setting of the whole server would read as one of the session. | `crates/dialects/src/parse.rs`: before `sqlparser`, `mysql/statements.rs` parses `SET [GLOBAL | SESSION | LOCAL] TRANSACTION` itself, with its scope; `classify.rs` forbids the global one. | `sqlparser` carries the scope of `SET TRANSACTION`. | Ticket drafted, not posted yet: [sqlparser-set-transaction-scope.md](upstream/sqlparser-set-transaction-scope.md). | 2026-10-25 |
| `sqlparser` 0.64.0 | Missing capability | The compound time units of MySQL and MariaDB (`YEAR_MONTH`, `DAY_HOUR`...) in `EXTRACT` and `INTERVAL`. | `crates/dialects/src/mysql/parser.rs`: a dialect that wraps `MySqlDialect` and parses them; the methods it delegates are those of 0.64, hence the pin (`docs/DEPENDENCIES.md`, section "Pinned versions"). | `sqlparser` parses the compound units: the dialect and the pin go away. | [sqlparser #2693](https://github.com/apache/datafusion-sqlparser-rs/issues/2693), open; the fix proposed by [sqlparser PR #2700](https://github.com/apache/datafusion-sqlparser-rs/pull/2700) was closed without a merge on 2026-11-01, under the AI policy of the project. | 2026-10-25 |
| `sqlparser` 0.64.0 | Missing capability | The MySQL and MariaDB syntax of stored routines (`CREATE PROCEDURE`, `CREATE FUNCTION`), of events (`CREATE`, `ALTER`, `DROP EVENT`), of triggers (`CREATE TRIGGER`), of accounts, privileges and servers (`CREATE USER u IDENTIFIED BY ...`, `ALTER USER`, `RENAME USER`, `SET PASSWORD`, `SET DEFAULT ROLE`, `GRANT ... TO 'u'@'%'`, `ALTER SERVER`, `DROP SERVER`, MariaDB's `CREATE OR REPLACE SERVER`), `LOAD DATA` and `LOAD XML`, `SET PERSIST`, `SET PERSIST_ONLY`, `RESET PERSIST`, a query with `INTO OUTFILE`, `INTO DUMPFILE`, or an `INTO` after its `FROM`, of the operations of `ALTER TABLE` on an existing index (`ALTER INDEX i VISIBLE`, `IGNORED`, `RENAME KEY`), the table options of `ALTER TABLE` other than `AUTO_INCREMENT` (`COMMENT = '...'`, `ENGINE = InnoDB`, `CONVERT TO CHARACTER SET`; MariaDB's `WITH SYSTEM VERSIONING` and options of its storage engines), `START TRANSACTION WITH CONSISTENT SNAPSHOT`, and the `[NO] RELEASE` of `COMMIT` and `ROLLBACK`. | `crates/dialects/src/mysql/statements.rs` parses them with the primitives of `sqlparser`, into Prisme's own nodes (the statements on accounts, privileges, servers and persisted settings only recognised by their first words; a query with an `INTO` parsed again without it, in a parser of its own tokens), the table options in `mysql/table_options.rs`, one list per engine (`docs/SQL-COMPARISON.md`, section 3.17); `temporary.rs` then only knows the table of such an `ALTER TABLE`. | `sqlparser` gives them nodes of its tree. | None | 2026-10-25 |
| `sqlparser` 0.64.0 | Missing capability | In its MySQL dialect, forms of the commands of MySQL and MariaDB (`tests/fixtures/mysql/commands.sql`, `tests/fixtures/mariadb/commands.sql`): the commands of the server (`KILL` forms, `SHUTDOWN`, `RESTART`, `CLONE`, `ALTER INSTANCE`, `BACKUP STAGE`, the replication, `PURGE BINARY LOGS`, `BINLOG`, plugins and components, resource groups, tablespaces, `HANDLER`, `HELP`, `CACHE INDEX`, `LOAD INDEX`, the maintenance of tables), MariaDB's sequences, packages, compound statements, `ANALYZE statement`, `SET STATEMENT ... FOR`, `EXECUTE IMMEDIATE`, `DELETE HISTORY`, `FOR PORTION OF`, `PREPARE ... FROM 'text'`, the operations of `ALTER TABLE` on partitions and periods, the views and indexes with their options; it reads `SET PASSWORD = 'x'` as a variable and `RESET PERSIST` as a parameter. | `crates/dialects/src/mysql/commands.rs` recognises the commands by their first words, `mysql/compound.rs` parses the statements that hold others and each of them, `mysql/statements.rs` the objects and the operations of `ALTER TABLE` (`docs/SQL-COMPARISON.md`, section 3.23). | `sqlparser` gives them nodes of its tree. | None | 2026-12-15 |
| `sqlparser` 0.64.0 | Missing capability | In its MySQL dialect, inside a statement: `TABLE t` in a query, `LOCK IN SHARE MODE`, MariaDB's `WAIT n`, `ROWS EXAMINED`, `FOR SYSTEM_TIME`, `PROCEDURE ANALYSE()`, `NEXT VALUE FOR`, `COLUMN_GET(... AS type)`, `SET @a := 1`, the tables of an `UPDATE` separated by commas, `LOW_PRIORITY` and `QUICK` of `DELETE` and `UPDATE`, `EXPLAIN EXTENDED`, `RENAME TABLE IF EXISTS`, and in a `CREATE TABLE` its partitions, its `IGNORE` / `REPLACE` before its query, MariaDB's system versioning, periods and `PERSISTENT` columns. | `crates/dialects/src/mysql/tokens.rs` rewrites the tokens (`rewriting.rs`) into a syntax `sqlparser` reads, for the classification, the default limit and the syntax errors only: the query runs as written. | `sqlparser` parses them. | None | 2026-12-15 |
| `sqlparser` 0.64.0 | Missing capability | In its SQLite dialect: `PRAGMA` whose value is a name or a keyword (`journal_mode = WAL`, `foreign_keys = ON`) or whose argument is a name (`table_info(t)`), `DETACH`, `VACUUM ... INTO` and `REINDEX`; `REPLACE INTO`, parsed for MySQL only; `CREATE VIRTUAL TABLE` whose module arguments are not names only (`csv(filename = 'v.csv')`, `fts5(a, tokenize = 'porter')`). | `crates/dialects/src/sqlite/statements.rs` parses them before `sqlparser`, with its primitives, into Prisme's own nodes (`parse.rs`); `REPLACE` through `Parser::parse_insert`, as `INSERT OR REPLACE`; `CREATE VIRTUAL TABLE` into the node of `sqlparser`, its arguments skipped. | `sqlparser` parses them. | None | 2026-11-22 |
| `sqlparser` 0.64.0 | Missing capability | In its DuckDB dialect, the statements `SET VARIABLE`, `RESET GLOBAL` (with a scope), `PIVOT` and `UNPIVOT` as statements, `SUMMARIZE`, `COMMENT ON`, `CREATE TRIGGER`, `DROP MACRO`, `ALTER SEQUENCE`, `ATTACH` with options other than `READ_ONLY` and `TYPE` or with `OR REPLACE`, `CONNECT`, `INSTALL ... FROM`, `FORCE INSTALL`, `UPDATE EXTENSIONS`, `COPY FROM DATABASE`, `EXPORT DATABASE`, `IMPORT DATABASE`, `CHECKPOINT`, `VACUUM ANALYZE` (measured on DuckDB 2.0.1, `docs/SQL-COMPARISON.md`, section 7). | `crates/dialects/src/duckdb/statements.rs` parses them before `sqlparser`, with its primitives, into Prisme's own nodes (`parse.rs`). | `sqlparser` parses them. | None | 2026-12-02 |
| `sqlparser` 0.64.0 | Missing capability | In its DuckDB dialect, inside a query: `ASOF JOIN` with `ON`, `POSITIONAL JOIN` after an alias, `**`, `USING SAMPLE`, `TABLESAMPLE 50%` and `TABLESAMPLE reservoir(...)`, `LIMIT 10%`, `#1`, the operator `GLOB`, the list comprehensions (`[x FOR x IN l]`), `AT (VERSION => ...)`. | `crates/dialects/src/duckdb/tokens.rs` rewrites the tokens of the text into a form `sqlparser` parses, with the same reads and writes, before they are parsed (`DialectRules::rewrite_tokens`); the query runs as written. | `sqlparser` parses this syntax. | None | 2026-12-02 |
| `sqlparser` 0.64.0 | Missing capability | In its PostgreSQL dialect, 196 of the 576 forms of the commands of PostgreSQL 19 (`tests/fixtures/postgresql/commands.sql`): most `ALTER`, the `CREATE` and `DROP` of the kinds it does not know, `COMMENT ON` a routine or an object of a table, `SECURITY LABEL`, `GRANT` on some objects, clauses of `CREATE TABLE`, `CREATE INDEX` and `CREATE FUNCTION`; and `DO`, `MOVE`, `FETCH` without `FROM`, `CLUSTER`, `REINDEX`, `REPACK`, `CHECKPOINT`, `VACUUM` and `ANALYZE` with options, `PREPARE TRANSACTION`, `COMMIT` / `ROLLBACK PREPARED`, `IMPORT FOREIGN SCHEMA`, `SET CONSTRAINTS`, `WAIT FOR`, `SET SCHEMA`, `SET XML OPTION`, `RESET TIME ZONE` (measured on PostgreSQL 12 to 19, `docs/SQL-COMPARISON.md`, section 8). | `crates/dialects/src/postgresql/statements.rs` parses every `CREATE`, `ALTER`, `COMMENT ON`, `SECURITY LABEL`, `GRANT` and `REVOKE`, the `DROP` of the kinds that no other part reads, and these statements, before `sqlparser`, into Prisme's own nodes (`parse.rs`): the action, the kind of the object from a table of their words, the names of the temporary objects and of a table renamed, the query of a `CREATE TABLE ... AS`. | `sqlparser` parses them. | None | 2026-12-15 |
| `sqlparser` 0.64.0 | Missing capability | In its PostgreSQL dialect: `TABLE t`, `LIMIT ALL` kept as a limit, `GROUP BY DISTINCT`, `FOR NO KEY UPDATE`, `FOR KEY SHARE`, `BETWEEN SYMMETRIC`, `COLLATION FOR (x)`, `WHERE CURRENT OF c`, `EXCLUDE` of a window frame, `ROWS FROM (...)`, `SEARCH ... FIRST BY` of a recursive `WITH`, `AT LOCAL`, `xmlelement(NAME a, ...)`; `REFRESH MATERIALIZED VIEW ... WITH NO DATA`, `DROP INDEX CONCURRENTLY`, `DROP DATABASE ... WITH (FORCE)`, the `WHERE` of `COPY ... FROM`, `DEFERRABLE` among the modes of a transaction. | `crates/dialects/src/postgresql/tokens.rs` rewrites the tokens of the text into a form `sqlparser` parses, with the same reads and writes, before they are parsed (`DialectRules::rewrite_tokens`); the query runs as written. | `sqlparser` parses this syntax. | None | 2026-12-15 |
| `sqlparser` 0.64.0 | Missing capability | In its ClickHouse dialect: 64 of the 155 statements first measured, queries included (`a ? b : c`, `WITH 1 AS x`, `* APPLY(f)`, `LIMIT n BY ... LIMIT m`...; `docs/SQL-COMPARISON.md`, section 9), and the comments `//`. | `crates/dialects/src/clickhouse/` reads every statement itself, on the tokens of `sqlparser`; `dash_comments` (`crates/splitter`) gives it the comments `//` as `--`. | `sqlparser` parses every statement of `tests/fixtures/clickhouse/commands.sql`. | A name in double quotes or backticks that holds an escaped quote (`"a\"b"`) is refused, as not understood. | 2026-12-22 |
| `sqlparser` 0.64.0 | Bug | In its ClickHouse dialect, a clause read as an alias without `AS`: `FROM t FINAL`, `FROM a ANY LEFT JOIN b`, `FROM a PASTE JOIN b`, `INTO OUTFILE`, `FORMAT` before `SETTINGS`. | `DialectSpec::never_aliases`: the beautifier writes no `AS` before these words, nor after them (`src/alias.rs`). | `sqlparser` reads them as clauses. | None | 2026-12-22 |
| `sqlparser` 0.64.0 | Missing capability | `ParserError` is a text: the position of the error is only written at its end, in English (` at Line: 1, Column: 29`). | `crates/dialects/src/syntax.rs` (`with_location`) reads it from the text; a change of the wording gives line 0, without error. | `ParserError` carries its position. | None | 2026-10-25 |
| `sqlparser` 0.64.0 | Missing capability | No MariaDB dialect. `sqlparser` reads a syntax specific to one database in that database's dialect and in `GenericDialect` (rule of its README), and accepts queries the database rejects: `MySqlDialect` serves MySQL and MariaDB, and no ticket asks for a MariaDB dialect. | `crates/dialects/src/lib.rs`: MariaDB is parsed with Prisme's MySQL dialect (`mysql/parser.rs`). Telling MySQL from MariaDB stays with Prisme. | Lasting: no MariaDB dialect is planned. Checked again if one appears. | None | 2026-10-25 |
| `codemirror` 6.0.2 | Missing capability | `basicSetup` takes no options: its fold gutter cannot be left out. | `web/src/components/editor/sqlSetup.ts`: a copy of `basicSetup` without `foldGutter()`, as CodeMirror's documentation advises; the copy follows `basicSetup` when it changes. | `basicSetup` takes options. | None | 2026-10-25 |
| `@codemirror/lang-sql` 6.10.0 | Missing capability | `sql()` always adds the completion of the keywords. | `web/src/components/editor/SqlEditor.vue` (`currentLanguage`) builds the language by hand, with the completion of the catalog's names only. | `sql()` can leave the keywords out. | None | 2026-10-25 |
| `@codemirror/lang-sql` 6.10.0 | Missing capability | `schemaCompletionSource` only quotes the names given as plain strings, not as `Completion` objects (which carry a type and a detail). | `web/src/components/editor/sqlCompletion.ts` (`nameCompletion`) quotes them itself. | `lang-sql` quotes the `Completion` objects too. | None | 2026-10-25 |

## Repository layout

```
crates/
  connectors/      access to target databases (MySQL / MariaDB, PostgreSQL, ClickHouse, SQLite and DuckDB): contracts (api.rs), registry of the drivers, one module per engine
    tests/         integration tests on the development servers; contract/: contract suite of the engines
  dialects/        query analysis: default limit, read / write, beautifier, keywords
  splitter/        splitting a text into queries, per dialect
  store/           rows of a result in columns, for the Worker of the Pivoteur
  pivot/           engine of the Pivoteur: groups, measures, totals, layout of the table
  web-engine/      the engine compiled to WebAssembly, for the Worker of the page
  server/          the prisme executable: configuration, master key, internal database, API
    migrations/    numbered SQL migrations of the internal database
web/               Vue interface
  index.html       page of entry of Vite, where it starts (it loads src/main.ts), built into dist/index.html
  public/          files copied as they are into dist/ (icon of the page)
  src/api/         API calls and query session
    generated/     TypeScript types generated from Rust (do not edit)
  src/components/  interface components, one folder per area (see "Components")
    navigator/     object navigator
    connections/   connections manager: list, settings, creation, deletion
    editor/        editors' tab bar, view of an editor, SQL editor
    library/       library of the editors: window, tree of the folders, list, card, badges
    result/        result tabs, their content, the grid, CSV and CTE
    pivot/         Pivoteur: panel, sections, table, popovers, client of the engine
    console/       console: history, debug log
    explorer/      data explorer
    top-bar/       top bar: exports, synchronisation, settings, profile, account menu
    panel/         header of the panels of the screen and activity bar of an editor's tab
    tab/           tab of a document bar, shared by the editors and the results
    split/         splitters of Prisme
    ui/            base components (buttons, fields, menus, dialogs, tooltips)
  src/stores/      shared state (connections, settings)
  src/utils/       utilities of no area: shared clock, delayed flag, downloads, formats of the volumes, durations and instants, theme lengths, color mode, stored preferences
bench/             benchmarks, outside the workspace
  prisme.mjs       Prisme on the real server, for the benchmarks that measure it
  batches/         batches of rows from the server to the page: fast, slow and heavy results (run.mjs)
  duckdb/          behaviours of the DuckDB embedded in Prisme that its connector relies on, for docs/SQL-COMPARISON.md (cargo run)
  postgresql/      behaviours of PostgreSQL that its connector relies on, for docs/SQL-COMPARISON.md (cargo run)
  parser/          sqlparser compiled to WebAssembly: size of the module, time of a parse (run.mjs)
  pivot/           engine of the Pivoteur: native, WebAssembly, JavaScript (run.mjs)
  reload/          saved results: their save, and their reading again by the page (run.mjs)
  sql/             answers of the SQL engines to the same expressions, for docs/SQL-COMPARISON.md (run.mjs)
  sqlite/          behaviours of the SQLite embedded in Prisme that its connector relies on, for docs/SQL-COMPARISON.md (cargo run)
  store/           reception of a result, and windows of rows asked to a Worker (run.mjs, trace.mjs, profile.mjs)
  streaming/       a table of the Pivoteur kept up to date while the rows of a result arrive (cargo run, run.mjs)
  widths/          default widths of the columns of values of the Pivoteur (cargo run)
docs/              design decisions and notes
  upstream/        drafts of tickets for the dependencies and for Chromium
design/            brief of the interface for Claude Design (README.md)
  capture/         script that retakes the screenshots
  screenshots/     screenshots of the interface, referred to by the brief
servers/           data of the development servers (compose.yaml)
```

## Design documents

- [ROADMAP-V1.md](ROADMAP-V1.md): scope, decisions, detailed Rust stack, development order of the v1.
- [FEDERATED.md](FEDERATED.md): the federated engine, after the v1.
- [QUESTIONS.md](QUESTIONS.md): ideas kept or dropped, open questions.
- [PERFORMANCES.md](PERFORMANCES.md): performance problems met, their cause and fix.
- [SQL-COMPARISON.md](SQL-COMPARISON.md): behaviours of the SQL engines compared, measured or sourced.
- [CAPABILITIES.md](CAPABILITIES.md): capabilities of the engines side by side, generated by `cargo test`.
- [TYPE-FAMILIES.md](TYPE-FAMILIES.md): types of the engines and their families, generated by the ignored test `type_families::`.
- [ROADMAP-UPDATE.md](ROADMAP-UPDATE.md): the update of Prisme from the interface.
- [ROADMAP-PIVOTER.md](ROADMAP-PIVOTER.md), [ROADMAP-SQLITE.md](ROADMAP-SQLITE.md), [ROADMAP-DUCKDB.md](ROADMAP-DUCKDB.md): plans of the Pivoteur (see "Pivoteur"), SQLite and DuckDB, decisions and steps; every new plan of implementation is a `ROADMAP-<SUBJECT>.md`.
- [IDEAS-EXPORTS.md](IDEAS-EXPORTS.md): ideas for copying and exporting results.
- [IDEAS-VIZ.md](IDEAS-VIZ.md): ideas for drawing a database and its relations as a graph.
- [IDEAS-EXPLAIN.md](IDEAS-EXPLAIN.md): ideas for showing the plan of a query, the same for every engine.
- [CHANGELOG.md](CHANGELOG.md): changelogs of the published versions.
- [CLAUDE.md](../CLAUDE.md): working rules of the repository.
