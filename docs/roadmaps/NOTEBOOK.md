# Notebook: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | ✅ Finished | 2026-12-25 | 2026-12-25 | 2026-12-26 | — | not yet |
>
> **Left**: section "Later".

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the first version of the notebook (**Carnet** in the French interface): SQL and text cells, a grid under each result, and cells that reuse the results of the others. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. Each step is worked on a local branch of its own.

The aim, reached at step 8: one notebook crosses a table of MySQL with a table of ClickHouse.

The reasons, the uses and the later parts are in `docs/ideas/NOTEBOOK.md`; the choice of SQLite and DuckDB, in `docs/ideas/INTERNAL-DATABASE.md`.

## Decisions

Validated on 2026-12-25, unless dated otherwise.

Internal database (SQLite):

1. **Documents**: three tables linked by the same `id`.
    - `documents`: what the editors and the notebooks have in common: owner, name, description, folder, rank of the tab, dates (creation, last change, first save, closing). One order of tabs, one set of folders and badges.
    - `editors`: the table of the editors, with what is theirs alone.
    - `notebooks`: the table of the notebooks, with what is theirs alone.
2. **Tables of the notebook**:
    - `notebook_cells`: notebook, rank, kind (SQL, Markdown, HTML), name, text, display (decisions 17 and 38), dates of creation and of the last change of the text;
    - `notebook_sql_cells`: source (a connection or the notebook), connection, `database_name`, `schema_name`. The source has a column of its own, so that a cell without a connection is never taken for a cell of the notebook;
    - `notebook_runs`: text, connection, database and schema used, start, end, outcome, error, rows, volume. The last successful run and the last one attempted are kept;
    - `notebook_run_columns`: rank, name and original type of each column of the result;
    - `notebook_run_reads`: the cells a run read, and the run of each one.
3. **Third normal form.** What is computed is not saved: the present dependencies, the state "out of date", the date of the data. The display alone (widths, sort, filter) is in JSON, as for the editors.
4. **Default database and schema**: two columns, empty when the engine lacks the level, as no engine of Prisme has more than two. The editors leave their JSON for the same columns.
5. **Foreign keys**: `ON UPDATE CASCADE` on all of them. On deletion:
    - `CASCADE` for what does not exist without its parent: user, document, cell, run;
    - refused for a connection in use, by a message that names the documents, and for a folder that is not empty. A closed draft uses its connection until its purge, and refuses it too (2026-12-26);
    - `SET NULL` for the connection of a past run, which does not hold back a deletion.

    The refusal is written `NO ACTION`, checked at the end of the statement, where `RESTRICT` acts at once ([SQLite](https://www.sqlite.org/foreignkeys.html#fk_actions)): deleting a user then deletes their connections and their notebooks together.
6. **Numbers never reused**: `AUTOINCREMENT` on the documents and the runs ([SQLite](https://www.sqlite.org/autoinc.html)), so that a new notebook cannot inherit the results of a deleted one.
7. **Schema documented**: `DATABASE-SCHEMA.md`, in the reference documents, describes every table and every column of SQLite and DuckDB, with a diagram. `cargo test` fails when it differs from the real databases, and a rule of `CLAUDE.md` asks for its update with each migration.

Results (DuckDB):

8. **One database per notebook**, each in its own file: `<name of the notebook> (§<id>).duckdb`, for example `Ventes 2026 (§42).duckdb`, in the folder `notebooks` of the data of Prisme. The name comes first to be read and sorted; the `id` alone finds the file. A notebook renamed has its file renamed when it closes. Two files with the same `id` are an error that names them.
9. **Name of a notebook**: a character that Windows forbids (`\ / : * ? " < > |`) is refused as it is typed, and by the server, with a message that names it. The names of the editors stay free, as they have no file.
10. **One table per cell**, under its name (`clients`), in the schema `results`: it holds the rows of the last successful run. The tables of the user are in `main`, which Prisme never cleans.
11. **Table `result_tables`** (`run_id`, `table_name`): the run each table comes from. It changes in the same transaction as the tables, and no cell can write in it.
12. **A run** fills `clients (partial)`, while the other cells read the previous `clients`:
    - success: it replaces `clients`, in one transaction;
    - error: it is deleted, `clients` stays, and the error goes to `notebook_runs`;
    - stop by the user: it stays shown, marked as incomplete, until the next run.

    Measured on DuckDB 2.0.1, a process killed 60 times: `docs/ideas/INTERNAL-DATABASE.md`, section 5.
13. **Name of a cell**: unique in its notebook, case ignored, and never ended by ` (partial)`; refused as it is typed, and by the server. By default `cellule_<id>`, for any kind of cell: a word of `[a-z_]` in the language of the interface (`cell_`, `celda_`, `zelle_`, `cella_`), then the `id` of the cell. The name is set at the creation: a change of language does not rename it, as the SQL of the other cells uses it.
14. **Cleaning**, as the cascades of SQLite do not reach DuckDB:
    - with a deletion, SQLite first, so that a cut leaves at worst a useless file: `DELETE /api/notebooks/{id}` for the notebook and its file, `DELETE /api/notebooks/{id}/cells/{cell_id}` for a cell and its table, `DELETE /api/notebooks/{id}/cells/{cell_id}/result` for the result alone;
    - at the start of Prisme, the files named after this form whose notebook no longer exists. A file that cannot be deleted is logged, and tried again at the next start;
    - at the opening of a notebook, by comparing `result_tables` with `notebook_runs`: tables without a run deleted, `(partial)` tables of a cut deleted, replacement or renaming cut short finished.

Cells:

15. **Queries of a SQL cell**: any number, of which one at most returns rows. A second one is refused before the run; the user splits the cell.
16. **Text cells**: Markdown or HTML, one language per cell. Scripts never run. The styles stay inside the cell: its HTML is in a [shadow tree](https://developer.mozilla.org/en-US/docs/Web/API/Web_components/Using_shadow_DOM), whose rules do not reach the page, in a block with `contain: layout` and its own scroll, which holds the elements in `position: fixed` as well. Measured on the mockup (2026-12-25) with a style that targets every element and covers the screen: nothing changes outside the cell. HTML written in Markdown is cleaned as that of an HTML cell, without its styles (decision 44).
17. **Three displays of a text cell**: code; code on the left and preview on the right, which follows the typing; rendering alone. Its three icons stay in the header of the cell, whatever the display. Its button **Exécuter**, or Ctrl+Enter, shows the rendering alone.
18. **Deleting a cell**, of any kind, asks for a confirmation. So does renaming a cell that others read. Both name the cells that read it.
19. **Drafts**: the mechanism of the editors, purge after the closing included.

Running and results:

20. **Limits and switches**: no row limit added; the switches of the writes apply as in the editors.
21. **Failed run**: the previous result stays shown, with its date and the error. A notebook opens again without running anything.
22. **Grid**: that of the editors, whose only limit is the memory of the page. Folding a grid frees its rows, and the other cells still read the result; unfolding it reads them again without running the query. A folded grid loads nothing at the opening.
23. **Memory of a result**: an estimate beside the volume received, from which it is deduced, in the editors and in the notebook, with a total for the notebook.
24. **Data explorer**: one per notebook. It shows the selection of the last grid used, and names its cell.
25. **Reuse**: a cell whose source is the notebook reads the others by their names. It cannot change their results: `DELETE FROM clients` is refused, after the analysis of the SQL.
26. **Out of date**: a cell says why: a cell it reads ran again, its text changed, its connection, its database or its schema changed. A cycle is refused.
27. **Tout exécuter** follows the dependencies, asks for a confirmation when a cell writes in a database, and shows the text cells as rendered.
28. **Layout: a document in one column**, chosen among the three mockups (2026-12-25). It takes the whole width by default, and a percentage narrows it on very wide screens, chosen for each notebook and saved with its display (decision 3). Each cell is a framed block on a tinted background, so that its limits are clear; the active one has a coloured frame.
29. **List of the cells in a side panel**, opened from the activity bar, as on the mockup: before the name of a SQL cell, the dot of its state; under it, its number of rows, or its state when there is more to say (never run, running, failed, out of date, stopped); at the end of the row, the type of its database, for a cell that reads the notebook, that of the engine of its results, as in the list of its sources: the server tells it (`FLAVOR` of `notebooks/files.rs`, `GET /api/engines`), the page names none. A text cell has the icon and the name of its language. On the left, the links; a click goes to the cell, and dragging its row moves it (2026-12-26). It is resized as the object navigator, with the same default and smallest widths.
30. **An insertion line between the cells**, before the first and after the last: hovering or focusing it offers **SQL**, **Markdown** and **HTML**, and one click inserts the cell there, ready for typing. The same lines receive a cell that is moved. [Databricks](https://docs.databricks.com/notebooks/new-cell-ui-orientation.html) and [CoCalc](https://doc.cocalc.com/jupyter-enhancements.html) insert in the same place, by hovering between two cells.
31. **Spine of a cell**: a strip on its left, over its whole height, by which it is moved. Its colour gives the state (running, failed, out of date, stopped), also written in the header, with the tints of the banners (`tones.ts`), no other. To be confirmed in use.
32. **Progress of a run**: a bar under the header of the cell, above its SQL, and a bar in the tab of the notebook, as for the editors, for the whole run.
33. **Gutters**: the line numbers of the SQL and the row numbers of the grid have the same font, size and width, from `--gutter-font-size` and `--gutter-digits` (4 digits at least), as in the editor. The largest result of the notebook widens them all together, so that they stay aligned from one cell to the next.
34. **Titles changed in place**, by a double click or by a pencil shown on hover: that of the notebook, in its header and in its tab, and that of each cell. A name left empty gives back the default one.
35. **Buttons of a SQL cell**: one **Exécuter**, in the primary colour as on the text cells, whose menu holds the other runs, **Arrêter** in its place during a run. The run with the dependencies takes its place in this menu, after the first version.
36. **Height of a grid**: 8 rows by default (decision 39), fewer for a shorter result, with its own scroll. It is changed by the whole bottom border of the cell, with the grip of the splitters and their blue band on hover (`SplitHandle.vue`), and saved with the display of the cell (decision 3). There, it leaves the horizontal scrollbar of the grid free.
37. **Height of the SQL**: 4 lines at least, then that of its text up to 10 lines (decision 39); beyond, it scrolls. The line under it, with the look of that of the grid (decision 36), sets another height; the horizontal scrollbar of the SQL keeps a lane of its own above the zone where the pointer grabs that line. The height is saved with the display of the cell; a double click on either line gives back the automatic height. The code of a text cell has the height of its lines.
38. **Three displays of a SQL cell**, by the same icons in the same place as those of a text cell (decision 17): SQL alone, SQL and result, result alone. SQL alone folds the grid (decision 22), and a line gives the number of its rows. An error shows in the three, and running a cell does not change its display.
39. **Preferences, section Carnets**: largest automatic height of the SQL (10 lines, from 4 to 50), height of the results (8 rows, from 3 to 50), width of a new notebook (100 %, from 50 to 100). They apply where nothing was set by hand.

Migrations (2026-12-26):

40. **Two series of migrations**, each with its folder, its numbers and its list in the code: `crates/server/migrations/internal/` for `prisme.db` (SQLite), which also holds the tables of the notebooks, and `crates/server/migrations/notebooks/` for the files of the notebooks (DuckDB). The tables of results follow the queries and have no migration.
    - **Version of a file**: kept in the file itself, in the table `prisme.schema_version`, of one row, created with the file and changed in the same transaction as the migration. No cell can write in the schema `prisme`. `prisme.db` keeps no copy of it, as a file restored from a backup would make it wrong.
    - **Every notebook is migrated at the start of Prisme**, open or not, so that all the files have the same version. They are migrated one by one, in the background; a notebook opened before its turn goes first.
    - A file that fails keeps its former version whole. The failure names the notebook, the others go on, and the next start tries again.
    - The version is checked at the opening too, for a file copied into the folder while Prisme runs. A file newer than Prisme is refused; a file without a version is reported and left as it is.
    - After an update of Prisme, the files are migrated only once the new version has started well: the former version, put back with its copy of `prisme.db`, could not open them otherwise.

Without the Cargo feature `duckdb`, the notebook is not offered.

Folded cells (2026-12-26):

41. **A cell folds into its header**, by the chevron before its name, which unfolds it too, as does a click anywhere in the header of a folded cell but on a control, and **Tout replier** / **Tout déplier** in the header of the notebook does it for all. The header keeps its height: grip, chevron, name, state, progress and **Exécuter** stay in place; the connection of the cell too, name then badge of its engine, without the frame of its list. The number of rows comes in, as does the icon of a text cell. Folded cells that follow one another touch, in one frame; a cell is inserted between two of them on their border. The folding is saved with the display of the cell, apart from what it shows (decision 38), and frees the rows as a folded grid does (decision 22). Its height glides, in the time of the panels, and at once with reduced motion asked. Running a folded SQL cell leaves it folded; running a folded text cell unfolds it on its rendering.
42. **The links of one cell are lit in the list of the cells**, what it reads and what reads it: those of the cell under the pointer, else those of the active one. They are drawn above the others, which are lighter.
43. **Links side by side in the list of the cells**: each link has its own level, the shortest nearest to the list, and the gap between two levels is always the same. The room of every level is kept, so that the list does not move; beyond the last level, the links share it. The number of levels (10, from 1 to 20) and the gap (3 pixels, from 2 to 8) are preferences (decision 39).
44. **Markdown is that of GitHub** ([basic syntax](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax), read on 2026-12-26): alerts, task lists, footnotes, emojis by their name, anchors of the headings, text struck through by one or two tildes, samples of the colors, comments, and the HTML it allows (`<sub>`, `<details>`, `<picture>`). The titles of the alerts are in the language of the interface, and their background has the tint of the banners. What belongs to the site of GitHub is left as text: mentions, references of tickets, links relative to a repository. The styles written in a Markdown cell are removed; an HTML cell keeps its own.
45. **`[!` offers the five alerts in a Markdown cell**, with their title in the language of the interface. The one chosen writes its whole marker, `> ` included, then a quoted line for the text. Nothing is offered where GitHub reads no alert: after a text, inside a quote already started, in code.

## 1. Mockups

Three proposals, truly different, in one artifact, with the theme and the components of Prisme, light and dark: a document in one column, the code and its result side by side, a list of the cells with one of them in full; the page now shows the layout chosen, reworked with the skill `frontend-design` (<https://claude.ai/artifact/V3dAZ852fs9uoUdZsaCicb>, private, 2026-12-25).

- ✅ The same notebook in each: SQL, text and notebook cells, their buttons, their states (running, failed, out of date), a grid open and one folded, the data explorer open
- ✅ Proposal chosen, with the buttons of a cell and the height of the grids (decisions 28 to 39)

## 2. Common base

- ✅ `documents`, and migration of the editors, their folders and their badges (decision 1), in a commit of its own
- ✅ `database_name` and `schema_name` of the editors (decision 4)
- ✅ Migrations of `prisme.db` in a folder of their own (decision 40)
- ✅ Deletion of a connection in use refused, folders guarded by the database (decision 5)
- ✅ Document of the schema, its test, and the rule in `CLAUDE.md` (decision 7)

## 3. Shared parts

Nothing changes for the editor. One commit per extraction, and only what the notebook uses.

- ✅ `EditorView.vue`: `useRunControls` (run, stop), `useSqlContext` (dialect, completion, errors), `SessionNotices.vue` (banners of the session)
- ✅ `ResultView.vue`: `useResultExports` (CSV, CTE, `IN`), saving of the display left to the user of the component, full export from an editor or a cell
- ✅ `ResultGrid.vue`: data explorer attached to the document
- ✅ Server: one execution, two destinations of the rows behind one trait, the result tab in SQLite or the cell in DuckDB

## 4. Empty notebook

- ✅ Table `notebooks` and its API
- ✅ **Nouveau > Carnet**, tab, library, automatic save
- ✅ Drafts and their purge (decision 19)
- ✅ Names refused (decision 9)

## 5. Cells

- ✅ `notebook_cells` and `notebook_sql_cells` (decision 2)
- ✅ Add, name, move, delete; names refused (decision 13)
- ✅ SQL cell: editor, source, one query at most that returns rows (decision 15)
- ✅ Text cells: rendering of Markdown, HTML kept apart from the page (decision 16)
- ✅ Three displays of a text cell and of a SQL cell (decisions 17 and 38)
- ✅ Section Carnets of the preferences (decision 39)

## 6. Store of the results

- ✅ Interface of storage, which the editors can take later: `Destination` of the recorder (`crates/server/src/recorder/destination.rs`), that the notebook implements over its file
- ✅ File of a notebook: creation with its first result, renaming, deletion (decision 8)
- ✅ Conversion of the types to DuckDB without loss, engine by engine: MySQL and MariaDB, PostgreSQL, ClickHouse, SQLite, DuckDB (`crates/connectors/src/duckdb/results/conversion.rs`). The connectors hand texts: each value is converted, then written again as text and compared, in the statement that stores it. A column with one value that would change (`0000-00-00`, `838:59:59`) goes back to `VARCHAR`. A `numeric` without scale takes that of its values. The lists, maps and structures of the engines other than DuckDB stay texts, as do the enumerations, the network addresses, the ranges and the geometries
- ✅ Version of a file, and migration of every notebook at the start (decision 40)
- ✅ `result_tables` and the replacement of a result (decisions 11 and 12)
- ✅ Cleaning (decision 14): one comparison of the tables with the runs, after each change and at each opening. A closed draft purged leaves its file until the next start
- ✅ Process killed during a run and a replacement, measured (`docs/reference/PERFORMANCES.md`, section 27)

## 7. Running and grids

- ✅ `notebook_runs` and `notebook_run_columns`
- ✅ One session per connection, run, stop, progress, switches of the writes
- ✅ Grid under the cell, failed run, results at the opening (decisions 21 and 22)
- ✅ Folded grid
- ✅ Memory of a result, in the editors too (decision 23)
- ✅ Data explorer (decision 24)
- ✅ Five cells of 1 million rows measured, at the reception and at the opening; if the page does not hold them, only the grids on screen are loaded

## 8. Reuse

- ✅ Cell whose source is the notebook, results read by their names
- ✅ Writing in the result of another cell refused (decision 25)
- ✅ A table of MySQL crossed with a table of ClickHouse

## 9. Dependencies

- ✅ `notebook_run_reads`, database and schema chosen, names read from the SQL, cycle refused
- ✅ State "out of date" and its reason (decision 26)
- ✅ Dependencies shown both ways; confirmation of a deletion and of a renaming (decision 18)

## 10. Run all

- ✅ **Tout exécuter** (decision 27)

## 11. Finish

The texts come in the five languages with each step.

- ✅ Keyboard, light and dark modes, whole notebook checked on screen
- ✅ `docs/guides/DEVELOPER.md`, `README.md`, `docs/reference/PERFORMANCES.md`, `docs/reference/DEPENDENCIES.md`

## Later

- Parameters `$name`, locked cell, reset, PDF, Pivoteur in a cell (`docs/ideas/NOTEBOOK.md`).
- Results of the editors in DuckDB; rows read on demand from the server.
- Deleting a connection in use: another connection chosen in its place. Deleting a folder: its content moved elsewhere.
- Chart cell, with Abscisse, whose roadmap follows this one. Before it is written, `docs/ideas/CHARTS.md` is closed and receives a status, everything on the library goes to `docs/ideas/CHART-LIBRARY.md`, and what belongs to the Pivoteur to `docs/roadmaps/PIVOTER.md`.

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-12-24 | First ideas gathered (`docs/ideas/NOTEBOOK.md`) |
| 2026-12-25 | Roadmap created, once its plan was validated; work started the same evening, with the mockups; layout and look of the cells chosen (decisions 28 to 39) |
| 2026-12-26 | Steps 2 to 11 done; decision 40 added for the migrations |
| 2026-12-26 | Tried in use, and changed after the remarks: folded cells, links, Markdown of GitHub, alerts, list of the cells, resizing by the border of a cell (decisions 29, 36, 37 and 41 to 45) |
| 2026-12-26 | Finished: no remark left |
| Not released yet | After v0.22.0 |

**Delivered**: the eleven steps, every box ticked. The aim is reached: one notebook crosses a table of MySQL with a table of ClickHouse (step 8).

**Changed on the way**:

- The line under a grid covered its horizontal scrollbar, and moving it aside left a blank: the bottom border of the cell now sets the height (decision 36).
- A folded cell unfolds by a click anywhere in its header, and folds by its chevron alone (decision 41).
- The engine of the results was named by the page: the server now tells it (decision 29), so that another one can take its place without a change of the interface.

**Left**: the section "Later" above. The colour of the spine of a cell (decision 31) stays to be confirmed in use. The charts follow in a roadmap of their own.
