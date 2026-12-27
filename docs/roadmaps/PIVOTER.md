# Pivoteur: progress

> | Status | Created | Work started | Finished | Last change | Released |
> |---|---|---|---|---|---|
> | 🚧 Under way | 2026-10-31 | 2026-10-31 | — | 2026-12-27 | v0.9.0 (2026-11-02), then step by step until v0.15.0 (2026-11-24); the periods and the classes of the charts in v1.0.0 (2026-12-27) |
>
> **Left**, after the v1 of Prisme (decided on 2026-12-27): filters by an expression, dialect, rest of the three lots.

The course of the work and its outcome are in the [conclusion](#conclusion).

Steps of the work on the Pivoteur, the local pivot table under the result grid. Each step is validated with the maintainer before it starts; its boxes are ticked as the work is done (⬜ to do, ✅ done), and the maintainer validates its result before the next step starts. Specification: "Cahier des charges du Pivoteur de Prisme" (Claude Docs, in French), https://claude.ai/artifact/UvfFRfmTaFLZ1d7kDPkDSD.

## 1. Review of the specification

- ✅ Read the specification and check its references against the code
- ✅ Settled: a dialect of the Pivoteur's own, close to MySQL, MariaDB and the others; the Pivoteur works on the result set as it is; the panel stays under the grid; the federated engine is set aside for now
- ✅ Panel in three columns: fields, stacked zones, pivot table

## 2. Benchmarks: engine (point A1), store of the results

- ✅ Data generator shared by Rust and JavaScript (same pseudo-random generator, fixed seed)
- ✅ Rust benchmark, on one thread and on all cores
- ✅ JavaScript benchmark under Node (V8)
- ✅ Same checksums on both sides
- ✅ One command reproduces it all, from the root of the repository: `node bench/pivot/run.mjs` (see `docs/guides/DEVELOPER.md`, section "Benchmarks")
- ✅ Runs on 10 million rows, both profiles, with memory
- ✅ Results submitted to the maintainer
- ✅ Rust compiled to WebAssembly (`wasm32-unknown-unknown`), run by V8 in the page: no transfer of the pivot, one copy of the cells into the memory of WebAssembly
- ✅ Results with WebAssembly submitted to the maintainer
- ✅ Saved results measured on the real server, 1 and 10 million rows: reception, save, reading again by the page (`node bench/reload/run.mjs`)
- ✅ Engine decided (A1): Rust compiled to WebAssembly, run in a Worker of the page, on the rows the page already holds; a server and a client of Prisme are expected in the long run, the client doing this work
- ✅ Reception of a result broken down: database, server, JSON, page, interface (`node bench/store/run.mjs`, `node bench/store/trace.mjs`)
- ✅ Round trip of the visible rows between the page and a Worker, idle and during the reception
- ✅ Results of the store submitted to the maintainer

## 3. Corrections of the specification

- ✅ Single store of the results (`docs/ideas/QUESTIONS.md`, section 2): the lot 1 builds it in the Worker, fed by a copy of the rows, as the future single store
- ✅ Expression language: the dialect of the Pivoteur, ANSI SQL first, the rest borrowed from MySQL, MariaDB, PostgreSQL, DuckDB, ClickHouse or another engine, with functions of its own; parsed by `sqlparser` with a dialect of Prisme; conversions (`CONCAT`, date literals), invalid data
- ✅ Behaviours of the engines measured on their servers or sourced, in a reference kept up to date: `docs/reference/SQL-COMPARISON.md` (`node bench/sql/run.mjs`)
- ✅ New section on the cases that diverge from one database to another (D1 to D31), each with a recommendation to decide
- ✅ Catalog: ANSI functions, then the others with their origin; `CAST(x AS DATE)`, `CAST(x AS TIMESTAMP)`
- ✅ Conformance: reference file, binary collations without padding on the servers, functions absent from MySQL or MariaDB
- ✅ `sqlparser` compiled to WebAssembly measured: size of the module, time of a parse (`node bench/parser/run.mjs`, `docs/reference/PERFORMANCES.md`, chapter 13)
- ✅ A1 with the benchmark, and the heading of the points to decide
- ✅ Mockup of the panel in three columns, search in the field list (F-10)
- ✅ Minor fixes: "clefs" (C-03), N-03, TypeScript block in English, checks and expected outputs of the acceptance, N-14, sources
- ✅ Cases D1 to D35 decided by the maintainer
- ✅ Decisions applied throughout the specification, typed literals written without a space (`DATE'2026-01-15'`)
- ✅ Dialect refocused: ANSI SQL over the rows of the grid for the lot 1, its extensions in the next lots; each lot types what it uses
- ✅ Cases D1 to D35 reviewed, the behaviour of ANSI SQL first: `||` and `LISTAGG` take texts, a date compares with a date only, `GREATEST` and `LEAST` give NULL on NULL, `UPPER('ß')` gives `SS`, an end of month that does not exist stops the computation; a date without a day in the calendar stops the computation under a precision (A7)
- ✅ Departures from ANSI SQL kept in `CAST`: `VARCHAR` and `CHAR`, its synonym, take no length and give the whole text, `SUBSTRING` or `LEFT` cutting it (D33); a date gives `2026-01-15`, as every engine measured (D36)

## 4. Lots of the specification

### First slice: panel with `COUNT` and `SUM`

- ✅ Crates `store`, `pivot` and `web-engine`, taken from the engine of the benchmark: rows in columns, groups through a hash table, totals by merging the states
- ✅ Dimension: a column of the grid, its value as it is, NULL in a group of its own, its values ranked by the page in the order of the grid (C-11)
- ✅ Measures `COUNT(*)`, `COUNT(col)` and `SUM(col)` on the families `integer`, `decimal` (exact) and `float` (`DOUBLE`); NULL ignored, `SUM` without a value gives NULL, an overflow is an error
- ✅ Worker of the page, fed by a copy of the rows
- ✅ Panel under the grid of `EditorView.vue`, in three columns: fields with their type icon, zones Rows, Columns and Measures, windowed table with its totals
- ✅ A field dropped into the measures gives `SUM` for a number, `COUNT` otherwise; a menu changes the measure
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes
- ✅ Measure `COUNT(DISTINCT col)` on any column: its distinct values as the levels group them, NULL left out; a total counts those of its whole group
- ✅ A measure, a level of the rows and a level of the columns take a name, shown in their zone and in the table (F-12, F-17): the levels in the corner, those of the columns on the row of their headers
- ✅ Checks of these additions: `cargo test`, tests of the interface, screen in light and dark modes
- ✅ Measures `SUM(DISTINCT col)`, `AVG(col)` and `AVG(DISTINCT col)` on numbers, `MIN(col)` and `MAX(col)` on any column: numbers told apart and compared by value, an exact average at the scale of its column + 4, rounded away from zero (D16, D17), texts compared by code points (D7), a total reading the values of its whole group
- ✅ Checks of these measures: `cargo test`, tests of the interface, screen in light and dark modes
- ✅ The editor, the results, the Pivoteur and the console can all be folded at once; folding a panel leaves the others as they are
- ✅ The configuration is saved with its tab: it survives a page reload and a refresh; a new run gives each new tab that of the tab of the same text, else of the same rank; an element follows its column by name, the element of a lost column leaves, `COUNT(*)` stays
- ✅ A column of a primary key dropped into the measures gives `COUNT(*)`, a column of a foreign key `COUNT(col)`: the metadata of the result name the column of a table it reads (`docs/reference/SQL-COMPARISON.md`, section 3.15), and the catalog tells its foreign keys
- ✅ A dragged element frames in blue every zone it passes over; released outside the zones, it leaves its zone, in place of the entries "Retirer", "Monter" and "Descendre" of its menu; the aggregates of a measure read counts, sums, averages, extremes
- ✅ The menu of a level of a `date` or `datetime` column sets its precision: ISO year (`2026`), quarter (`2026-T2`), month (`2026-01`), ISO week (`2026-S53`), date (`2026-01-15`). The engine groups the dates, in the order of time; a date without a day in the calendar keeps its fields, and gives NULL for the ISO year and week; a cell without a date stops the computation. A column that holds no dates any more gives its values as they are
- ✅ Checks of the precision: `cargo test`, tests of the interface, screen in light and dark modes, on a `datetime`, a `date` and a `time` column; the message of a cell without a date is not reachable yet, the connectors of MySQL and MariaDB always writing a date
- ✅ First slice documented: `README.md`, `docs/guides/DEVELOPER.md` (section "Pivoteur") and the specification (requirements, section "Lots", acceptance)
- ✅ The forbidden cursor no longer blinks over the zones while a field is dragged: `dragenter` is accepted as `dragover` is, and the room between two zones belongs to the upper one

### Sort of the table

- ✅ The name of a level, in the corner, sorts its values, ascending or descending, and gives its axis back to its labels when values rank it (C-11)
- ✅ The header of a column ranks the lines by its values, a total included, the label of a line ranks the columns by its own, by their first measure: ascending, descending, none (C-13). The hierarchy stays, a total stays last, a tie keeps the order of the labels, an empty cell ranks like NULL
- ✅ A sort computes no aggregate: the same request lays the table out again, without a blank between two windows
- ✅ The sorts are saved with the tab, and last as long as the levels of the other axis
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes, reload and new run

### Layout of the table

- ✅ Three forms of the lines (C-07): compact, outline (one column per level, a group on its line) and tabular (one column per level, a group on the line of its first member, its subtotal below them)
- ✅ The labels of the groups repeated on demand, in outline and tabular forms: tabular, repeated and without subtotals gives the flat form
- ✅ Grand total per axis and subtotal per level (F-34, F-35, F-39), in a single panel **Disposition** of the header of the Pivoteur; the setting of a level follows it (F-36)
- ✅ A layout computes no aggregate: the same request lays the table out again, and a sort by a subtotal out of sight still ranks
- ✅ The columns of labels stay on the left, unless they take more than half of the visible width: they then scroll with the values
- ✅ Saved with the tab; a configuration saved earlier reads as compact, with every total
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes, sorts and reload
- ⬜ Fold of a group (F-40), copy and CSV in the form of the table (F-41)
- ⬜ The engine computes only the levels shown (F-42), postponed: a layout stays immediate without it

### Widths of the columns

- ✅ Each column of values takes its own width, named by the values of its node and its measure, as the sorts name a column; it lasts as long as the levels of the columns and follows its measure
- ✅ The columns of labels take their width: the single column, or each level, whose width follows it
- ✅ Drag the right edge of a header; a double click fits the column to the texts drawn, a second one gives back its default width
- ✅ The engine gives the position of the widened columns with each table, so that the page places the columns out of sight; a width draws the table again without computing it
- ✅ Saved with the tab
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes and at a real 150%, sorts, filter, totals and reload

### Next slices and lots

- ✅ A date outside of the calendar stops the computation under a precision (A7, D25, D26) when a row taken into account holds it: the table empties, and the message gives the value and the number of its row, as for every error of calculation
- ✅ Filters of lot 1 on the columns of the result (F-19, F-20, F-21, F-44): a source column by the list of its values with a search, a measure at a level chosen in the filter's menu (by default the deepest of the rows). Totals count the groups that remain, unlike `WITH ROLLUP … HAVING` (`agg.having_rollup_total`, `docs/reference/SQL-COMPARISON.md`, section 3.6)
- ✅ A column can be placed several times in a zone and on both axes; a column of the list always adds an element, an element dragged moves (F-19)
- ✅ One panel beside the element sets a filter, at its drop and from its ⋮, with its name at its foot (F-21, F-44): the menu and the inline value of a filter leave, with the nine aggregates, their refusal and the levels kept
- ✅ Twelve conditions on a column (`IN`, `NOT IN`, `=`, `<>`, `<`, `<=`, `>`, `>=`, `BETWEEN`, `NOT BETWEEN`, `IS NULL`, `IS NOT NULL`), the same without the lists on a measure; numbers and dates start on `BETWEEN`, the other columns on the list. Measured: `null.not_in_*`, `null.between_*`, `null.not_between_*`, `agg.group_by_repeated` (`docs/reference/SQL-COMPARISON.md`, sections 3.5 and 3.6)
- ✅ Precision of a column of dates in a filter: the list reads the periods, a level dragged there keeps its precision, a comparison keeps whole periods
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes, reload
- ✅ "Retirer" comes back to the menu of the elements of each zone, beside the release outside the zones; a filter gets the same menu, whose first entry, "Réglages…", opens its settings
- ✅ Precision of the dates of a measure: `COUNT(DISTINCT col)`, `MIN(col)` and `MAX(col)` of a `date` or `datetime` column take a precision in their menu, as a level does; `COUNT(DISTINCT vendue_le (Mois))` counts the months, `MIN(vendue_le (Mois))` gives `2026-01`. A date outside of the calendar stops such a measure when a row taken into account holds it; the other aggregates take none, and a change to one of them drops it
- ✅ A filter on such a measure keeps its precision and compares periods (`MAX(vendue_le (Mois)) >= '2026-03'`); a measure dragged into the filters, and a filter dragged into the measures or onto an axis, keep it
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes and at a real 150%
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification: requirement F-46, after F-43, its lots and its acceptance
- ✅ Precisions of the time of a `datetime` column, after "Date", for the levels, the filters and the measures: "Horodatage (hh)" (`2026-01-15 10:00:00`), "Horodatage (hh:mm)", "Horodatage (hh:mm:ss)", "Horodatage (hh:mm:ss.ms)" (as a `TIMESTAMP(3)`) and "Horodatage (hh:mm:ss.µs)" (as a `TIMESTAMP(6)`); the time is truncated to the unit, as `DATE_TRUNC` does, and a filter compares instants of that form (`TIMESTAMP'2026-01-15 10:00:00'`)
- ✅ A date written without a time, such as `2026-01-15` in a `DATETIME` column of SQLite, falls at midnight at a precision of the time (`2026-01-15 00:00:00`); a time that is not one of the day (`25:00:00`) stops the computation
- ✅ The name of an element gives only the unit of a precision of the time, by its SI symbol: `vue_le (Horodatage (h))`, `(min)`, `(s)`, `(ms)`, `(µs)`; the menus keep the whole form, "Horodatage (hh:mm:ss.µs)"
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes and at a real 150%
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification (F-43, table "Précision")
- ✅ The default width of a column of values fits its longest text, among its values on every line the layout shows, out of sight included, and its header with its sort button, within the bounds of the estimate of the result grid; the columns of labels keep their width
- ✅ The engine reads the lengths of the texts once per table and keeps them with it, so that a layout only combines them; measured: `bench/widths`, `docs/reference/PERFORMANCES.md`, chapter 15
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes and at a real 150%
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification (F-45 and its acceptance)
- ✅ The values of a `datetime` column as they are, as the result grid shows them, are named "Horodatage" and come right after "Date", before its precisions of the time; documented in `README.md` and in the specification (F-43, table "Précision")
- ✅ `GROUP_CONCAT(col)`, brought forward from lot 3 (ticket #34): the text aggregate of the menu, in place of `LISTAGG`, which has no `LIMIT`; on any column, with the precision of its dates; its settings open beside it when it is chosen, and by "Réglages…": `DISTINCT`, keys of the order on any column of the result (`ASC`, `DESC`, `NULL` first in ascending order, as MariaDB), separator (`, ` by default), `LIMIT` and `OFFSET` (after a `LIMIT` only). `NULL` ignored, a group without a value gives `NULL`, a window beyond the values an empty text; a total joins its whole group. Measured: `agg.group_concat_*`, `agg.cut_bytes` (`docs/reference/SQL-COMPARISON.md`, section 3.6)
- ✅ A text longer than a setting of the user (100 to 1,000,000 bytes, 1,000 by default, in **Paramètres**) is cut between whole values and ends with `…(N)`, N the values left out
- ✅ A sort by a `GROUP_CONCAT` compares its texts by code points; it gives no filter for now
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification (lot 3 brought forward): F-47, catalogue, D30, A10, recipe, saved types
- ✅ Share of a total (ticket #35, F-48): `COUNT`, `SUM` and `AVG`, with or without `DISTINCT`, show each value as the percentage of the total of its line or of its column, group **Affichage** of their menu, with 0 (by default) to 6 decimals, group **Décimales**; rounded away from zero, written `12.5 %` (narrow no-break space), a total of 0 or NULL giving NULL (`div.by_zero`, `docs/reference/SQL-COMPARISON.md`, section 3.4); a sort follows the shares, a filter the values; the zones write `SUM(montant) (% ligne)`
- ✅ Checks: `cargo test`, tests of the interface, screen in light mode
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification: F-48, its acceptance
- ✅ Hidden elements (ticket #39, F-49): an element of the rows, the columns, the measures or the filters is hidden and shown again by its eye or by its menu ⋮ (**Masquer**, **Afficher**, group **Élément**); the engine computes as if it were removed, the element keeping its place, its name, its settings, its sorts and its widths; a hidden filter has no effect, and with every measure hidden the table shows as without measures
- ✅ Saved with the tab (`tab_pivot.rs`, generated types): a configuration saved before reads with every element shown
- ✅ Checks: `cargo test`, tests of the interface, screen in light and dark modes, reload
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`
- ✅ Documented in the specification: F-49, its acceptance, A12
- ⬜ Design, before the two steps below: computed columns and filters set by choices (columns, operations, values), with as little code to type as possible (decided on 2026-12-27); what still needs the dialect and its editor follows from it
- ⬜ Filters by an expression (F-19), with the dialect: an expression without an aggregate filters the rows, with one the groups; later, a custom expression in a filter on values (F-21), `LIKE` and relative dates
- ✅ Classes of numbers (binning): a level groups a column of numbers by classes, as a precision groups dates, by their width or by their number, both settings offered; a lowest and a highest bound can be set, and the classes without a row between them are shown at 0 or left out, on choice; the histogram of the charts reads them too (section 7)
- ⬜ Lot 1, next slices (ANSI SQL): dialect (parsed by `sqlparser`, typing, ANSI catalog), calendar, editor, nested date levels, computed columns, filters, fold, caches, copy, CSV, conformance
- ⬜ Lot 2: complements (detail of a cell, measures in rows)
- ⬜ Lot 3: extensions (overflow syntax and functions of MySQL, MariaDB, PostgreSQL, DuckDB and ClickHouse, functions of Prisme's own, then a "global" Prisme dialect)

## 5. Streaming: the table follows the reception of the rows

Today the Pivoteur waits for the end of the query (F-07), then copies all the rows into its Worker before its first computation. Here, the rows go to the Worker as they arrive, and the table is updated during the reception: the new rows are added to the states of the groups (incremental aggregates), a computation starting as soon as the previous one has ended, at most once per delay, set by the user (1 s by default, window of the settings), then a last one at the end of the query. Work on the local branch `pivot-streaming`, merged into `master` only with the maintainer's agreement.

- ✅ Branch `pivot-streaming`, this section
- ✅ Measures, 1 and 10 million rows, natively and in WebAssembly, with a prototype of incremental aggregates (`bench/streaming`, chapter 17 of `docs/reference/PERFORMANCES.md`): cost of sending the blocks to the Worker on the main thread; cost of adding a slice to the store; full computation, new engine or caches kept, against an incremental update per slice of 100,000 rows, profiles "high" and "low". The effect of the sending on the duration of a real reception is measured with the client (step "Client and Worker")
- ✅ Results submitted to the maintainer: incremental aggregates kept, delay in the window of the settings (2026-11-15)
- ✅ Specification: F-07 (the table is computed on the rows received and follows the reception, at the set delay, from 0.2 to 60 s, 1 s by default), C-01 (rows kept among the new rows), N-03 (the rows grow during the reception, then never change; the caches grow with them), N-01 / N-02 (target of an update, kept state, full computation of the measures that need all the rows), section "Architecture" and the measures of chapter 17
- ✅ Engine: store and caches that grow (dictionaries, exact numbers rescaled, derived date levels, ranks), kept state of the last computation (finest groups, `COUNT`, `SUM`, `AVG` as sum and count, `MIN` / `MAX`), incremental update; full computation for a new request, a new grid filter, `DISTINCT`, `GROUP_CONCAT` and filters on measures; Rust tests, incremental equal to full
- ⬜ Engine, later: `Engine::grow` takes 0.7 to 1 s per slice at 10 million rows (section 17.6 of `docs/reference/PERFORMANCES.md`); measure where this time goes, then reduce it
- ✅ Client and Worker: `begin` at the columns, then only the new rows at each flush, `update` message, rows kept by the grid filter among the new rows only, ranks sent again when a dictionary grows; tests
- ✅ Setting of the delay: migration, `settings.rs`, generated types, window of the settings; tests of the server and of the interface
- ✅ Panel: adaptive pace, partial table shown in the status bar, values of a filter read on the rows received, scroll position kept; tests, screen in light and dark modes on 1 million rows
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md`, module comments, `docs/ideas/QUESTIONS.md`
- ✅ The table no longer blinks at each update: the answer of a computation carries the window of the area drawn, and the table and its values are drawn at once
- ✅ The status bar no longer blinks at each update: "Calcul…" shows only once a computation has lasted 500 ms (`delayedFlag`)

## 6. Settings of an element in its menu ⋮

The settings of a `GROUP_CONCAT` and of a filter opened in a panel beside the element, once its menu had closed (`PivotConcatPopover.vue`, `PivotFilterPopover.vue`, since replaced by the `Pivot*Submenu.vue`). Every setting of an element now lives in its menu ⋮: a list of exclusive choices stays a group of radio choices, a yes / no setting is a checkbox, and a setting to type is a line that shows its current value and opens a submenu. A choice that brings new settings keeps the menu open. Mockup: https://claude.ai/artifact/6H1Pcu61piLXcxQdha4nsf. Work done on the local branch `pivot-settings-in-menu`, merged into `master`.

- ✅ Branch `pivot-settings-in-menu`, this section
- ✅ Trial: fields (`UiInput`, `UiSelect`, `PivotFilterValues.vue`) in a Reka UI submenu, against its typeahead, the focus taken by the pointer over the choices, Escape and Tab; results submitted to the maintainer before going further. Typing, the pointer over the choices, a list, the values of a filter, a checkbox that keeps the menu open and a menu opened by the code work as they are; in a field, ← closes the submenu, Home and ↓ go to the choices, Escape closes the whole menu and Reka UI keeps Tab: the submenu keeps the keys of its fields, Escape closes it alone, Tab and Shift+Tab go round its fields, and what is typed applies when the pointer closes it (2026-11-20)
- ✅ Menu of the interface (`menuItem.ts`, `UiMenuEntries.vue`, `UiDropdownMenu.vue`): current value on the right of a choice, checkbox, choice that keeps the menu open, groups of radio choices in a submenu, submenu with free content, menu opened by the code; tests
- ✅ Measures: group **Concaténation** of a `GROUP_CONCAT`, after **Agrégat**, or after **Précision** for a column of dates: **Valeurs distinctes (DISTINCT)** as a checkbox, **Ordre (ORDER BY)** (keys: column, `ASC` / `DESC`, removal, addition), **Séparateur (SEPARATOR)** (Virgule `', '`, Point-virgule `'; '`, Barre `' | '`, Retour à la ligne (CRLF) `'\r\n'`, Retour à la ligne (LF) `'\n'`, Tabulation `'\t'`, then a free field), **Limite (LIMIT / OFFSET)**; choosing `GROUP_CONCAT` keeps the menu open; tests
- ✅ Share of a total: **Décimales** becomes a line of the group **Affichage**, which opens its radio choices; choosing a share keeps the menu open, the line appearing at once; tests
- ✅ Filters: group **Condition** as radio choices; lines **Agrégat** and **Niveau** of a filter on a measure (group **Filtre**), group **Précision** of a column of dates, and the value, the bounds or the list of the values, each opening its submenu; the drop of a filter opens its menu, the submenu of its value open and its first field ready to type; "Réglages…" and both panels leave; tests
- ✅ A text typed applies at Enter or on leaving its field, a refused value showing why and changing nothing; Escape closes the submenu and forgets what is being typed
- ✅ Checks: tests of the interface, screen in light and dark modes and at a real 150%, keyboard alone and pointer
- ✅ Documented: `README.md`, `docs/guides/DEVELOPER.md` (components of the Pivoteur, lengths in pixels, tests), module comments
- ✅ Documented in the specification: F-21, F-44, F-47, F-48

## 7. Computations for the charts

The charts are drawn by Abscisse (`docs/ideas/CHART-LIBRARY.md`). Settled points are marked **[decided]**, the others are proposals.

Two uses **[decided]**:

- **The SQL gives an aggregate**: the chart draws its rows as they are.
- **The SQL gives raw rows**: the chart groups them and computes, as the Pivoteur does, to see them at once.

The engine of the Pivoteur (`crates/pivot`) computes for both, and the library only draws **[decided]**. It already groups by the values of a column or by a precision of its dates, with `COUNT`, `SUM`, `AVG`, `MIN` and `MAX`. The settings of a chart gain an aggregate, "None" for the first use. A histogram asks one thing it lacks, classes of numbers: they are added to the Pivoteur itself **[decided]** (section 4), where the editors profit from them too. The figures of a chart and of a pivot table are then the same.

The bounds of the classes are settings: a lowest and a highest value, and the classes without a row shown at 0 or left out **[decided]**. The rows out of the bounds are counted and told, never dropped in silence **[decided]**.

What the engine lacks for the kinds of charts:

| Computation | Kinds | State |
|---|---|---|
| Share of the total of a line or of a column | stacked in % | done (ticket #35) |
| Classes of numbers | histogram | done (2026-12-27) |
| Median, quartiles, extent of the whiskers, outliers | box plot | to add, as measures (below) |
| Density | violin plot | to add with the violin plot |
| Periods without a row | lines, bars | done (2026-12-27) |

### Steps

Done with the steps 7 and 9 of `docs/roadmaps/ABSCISSE.md` **[decided]** (2026-12-26); the pivot tables profit from them too.

- ✅ Values without an aggregate, for a result already computed by the SQL: a setting of the chart, whose provider reads the rows of the result; the engine has nothing to compute
- ✅ Periods without a row, with their value
- ✅ New periods: century, decade, half-year
- ✅ Free slices of dates, a number and a unit, from a fixed origin (decision 10 of Abscisse)
- ✅ Parts of a date, all years together: quarter, month, week, day of the month, day of the week, hour, minute, second
- ✅ First and last dates of the data, given with the answer: `MIN` and `MAX` of the column of dates, read on the grand total of the same table
- ✅ Classes of numbers (section 4)

### Time series

Going from the day to the week, then to the month, belongs to the Pivoteur (proposal), and the axis of time to the library.

- The Pivoteur has thirteen periods, from the century to the microsecond, ISO weeks included, free slices and eight parts of a date (`crates/pivot/src/dates/`), set in the menu of a level.
- A change of period starts again from the rows. A week can straddle two months, so months do not come from weeks; an average of averages is wrong when the groups differ in size.
- Among the libraries, [Vega-Lite](https://vega.github.io/vega-lite/docs/timeunit.html) groups by period (`timeUnit`), and [Plotly](https://plotly.com/javascript/reference/histogram/#histogram-xbins-size) does in its histograms (`"M1"` for a month). A period computed there could differ from that of the pivot table beside it.
- The periods without a row. A line that joins January to March hides that February is empty. Each side takes its part **[decided]**. In the Pivoteur, a setting of the level, **Périodes sans valeur**, adds them with a value to choose: nothing (NULL) or a number; by default 0 for `COUNT` and `SUM`, NULL for `AVG`, `MIN` and `MAX`, as an average of 0 reads as a real figure. In the chart, a setting chooses the drawing: line cut, down to 0, joined to the next point, or joined by a dashed line. The engine tells the chart which periods it added, so that this choice works whatever value the table shows. A text such as "Fermé" is set aside **[decided]**: it would say the same of every missing period, whatever its cause, and put words in a column of numbers.
- Left to the library: the position of a date on the axis in proportion to time, and labels that thin out with the width (years, months, days).

### Box plot

The whiskers stop at the last value within 1.5 times the distance between the quartiles, the rule of [Vega-Lite](https://vega.github.io/vega-lite/docs/boxplot.html) by default; the values beyond are the outliers, drawn as points.

All are measures of the Pivoteur **[decided]**, one column each, as `SUM` and `AVG` are. On the amounts of the board:

| Pays | Q1 | Médiane | Q3 | Moustache basse | Moustache haute | Extrêmes min | Extrêmes max |
|---|---|---|---|---|---|---|---|
| France | 67 | 82 | 99.25 | 20 | 147 | | |
| Belgique | 60 | 108 | 146 | 30 | 174 | | |
| Allemagne | 90.75 | 115 | 143.25 | 15 | 201 | 10 | |

- Median and quartiles are one computation, `PERCENTILE_CONT` of the SQL standard, at 0.5, 0.25 and 0.75; the menu names these three, and takes any other share.
- The outliers make two measures, those below the box and those above. Each is a list, shown as a `GROUP_CONCAT` is: values separated by a comma, cut at the longest text with the number left out. The chart receives them as numbers, and draws the furthest ones, telling how many it leaves out.
- None of them adds up: a total reads its rows again, as `COUNT(DISTINCT)` does (`crates/pivot/src/measures.rs`).

## Conclusion

Written on 2026-12-26; the dates come from the history of Git.

| Date | Event |
|---|---|
| 2026-10-31 | Roadmap created; work started the same day, with the benchmarks of the engine; engine in Rust, compiled to WebAssembly, chosen |
| 2026-11-01 | Plan refocused on a first slice with `COUNT` and `SUM`, and on ANSI SQL for the dialect |
| 2026-11-02 | First slice merged, released in v0.9.0 |
| 2026-11-03 | Sorts, filters, layout, widths, precisions of the time (v0.10.0) |
| 2026-11-05 | `GROUP_CONCAT` (v0.11.0) |
| 2026-11-10 | Shares of a total (v0.12.0) |
| 2026-11-15 | Streaming planned and measured |
| 2026-11-16 | Streaming merged (v0.13.0) |
| 2026-11-20 | Hidden elements, settings in the menus (v0.15.0) |
| 2026-12-25 | Classes of numbers planned, for the histograms |
| 2026-12-26 | Computations for the charts planned (section 7) |
| 2026-12-27 | Centuries, decades, half-years, free slices, parts of a date, periods without a row, then classes of numbers |

**Left**: the open boxes above: filters by an expression, the dialect and the rest of the three lots, the fold of a group, and the cost of taking in rows at 10 million rows. The conclusion is written once they are done, or moved elsewhere.
